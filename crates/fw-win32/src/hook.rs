use crate::Win32Error;

/// Minimum configurable right-click hold threshold in milliseconds.
pub const MIN_HOLD_THRESHOLD_MS: u64 = 150;

/// Maximum configurable right-click hold threshold in milliseconds.
pub const MAX_HOLD_THRESHOLD_MS: u64 = 500;

/// Clamp a right-click hold duration into `[MIN_HOLD_THRESHOLD_MS, MAX_HOLD_THRESHOLD_MS]`.
pub fn clamp_hold_threshold_ms(ms: u64) -> u64 {
    ms.clamp(MIN_HOLD_THRESHOLD_MS, MAX_HOLD_THRESHOLD_MS)
}

/// Configuration for right-click hold detection.
#[derive(Debug, Clone, Copy)]
pub struct HookConfig {
    /// Duration in milliseconds that right-click must be held before opening the wheel.
    pub hold_threshold_ms: u64,
    /// Maximum cursor drift (in pixels) allowed during the hold period before treating it as a normal right-drag.
    pub drag_cancel_distance_px: i32,
}

impl Default for HookConfig {
    fn default() -> Self {
        Self {
            hold_threshold_ms: 250,
            drag_cancel_distance_px: 14,
        }
    }
}

/// High-level events emitted by the Win32 mouse/keyboard hooks (`WH_MOUSE_LL` / `WH_KEYBOARD_LL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseWheelEvent {
    Opened { x: i32, y: i32 },
    Moved { x: i32, y: i32 },
    Released { x: i32, y: i32 },
    Cancelled,
}

#[cfg(windows)]
mod imp {
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Arc, OnceLock};
    use std::thread;
    use std::time::Duration;

    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, PostMessageW, SetWindowsHookExW,
        TranslateMessage, UnhookWindowsHookEx, WindowFromPoint, KBDLLHOOKSTRUCT, MSLLHOOKSTRUCT,
        MSG, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_CANCELMODE, WM_KEYDOWN, WM_MOUSEMOVE, WM_RBUTTONDOWN,
        WM_RBUTTONUP, WM_SYSKEYDOWN,
    };

    use super::{HookConfig, MouseWheelEvent};
    use crate::Win32Error;

    enum RawHookMsg {
        RButtonDown { gen: u64, x: i32, y: i32 },
        Move { x: i32, y: i32 },
        Release { x: i32, y: i32 },
        Cancel,
    }

    static RIGHT_DOWN: AtomicBool = AtomicBool::new(false);
    static WHEEL_ACTIVE: AtomicBool = AtomicBool::new(false);
    static SUPPRESS_NEXT_UP: AtomicBool = AtomicBool::new(false);
    static DRAG_CANCELLED: AtomicBool = AtomicBool::new(false);
    static PRESS_GEN: AtomicU64 = AtomicU64::new(0);
    static PRESS_X: AtomicI32 = AtomicI32::new(0);
    static PRESS_Y: AtomicI32 = AtomicI32::new(0);
    static DRAG_THRESHOLD_PX: AtomicI32 = AtomicI32::new(14);
    static HOLD_THRESHOLD_MS: AtomicU64 = AtomicU64::new(250);
    static HOOK_TX: OnceLock<Sender<RawHookMsg>> = OnceLock::new();

    pub fn set_hold_threshold_ms(ms: u64) {
        HOLD_THRESHOLD_MS.store(super::clamp_hold_threshold_ms(ms), Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn get_hold_threshold_ms() -> u64 {
        HOLD_THRESHOLD_MS.load(Ordering::Relaxed)
    }

    unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam.0 as *const MSLLHOOKSTRUCT);
            let x = info.pt.x;
            let y = info.pt.y;
            let msg = wparam.0 as u32;

            match msg {
                WM_RBUTTONDOWN => {
                    PRESS_X.store(x, Ordering::Relaxed);
                    PRESS_Y.store(y, Ordering::Relaxed);
                    DRAG_CANCELLED.store(false, Ordering::Relaxed);
                    WHEEL_ACTIVE.store(false, Ordering::Release);
                    SUPPRESS_NEXT_UP.store(false, Ordering::Release);
                    RIGHT_DOWN.store(true, Ordering::Release);
                    let gen = PRESS_GEN.fetch_add(1, Ordering::AcqRel).wrapping_add(1);

                    if let Some(tx) = HOOK_TX.get() {
                        let _ = tx.send(RawHookMsg::RButtonDown { gen, x, y });
                    }
                }
                WM_MOUSEMOVE => {
                    if WHEEL_ACTIVE.load(Ordering::Acquire) {
                        if let Some(tx) = HOOK_TX.get() {
                            let _ = tx.send(RawHookMsg::Move { x, y });
                        }
                    } else if RIGHT_DOWN.load(Ordering::Acquire)
                        && !DRAG_CANCELLED.load(Ordering::Relaxed)
                    {
                        let dx = (x - PRESS_X.load(Ordering::Relaxed)).abs();
                        let dy = (y - PRESS_Y.load(Ordering::Relaxed)).abs();
                        let limit = DRAG_THRESHOLD_PX.load(Ordering::Relaxed);
                        if dx > limit || dy > limit {
                            DRAG_CANCELLED.store(true, Ordering::Relaxed);
                        }
                    }
                }
                WM_RBUTTONUP => {
                    RIGHT_DOWN.store(false, Ordering::Release);
                    PRESS_GEN.fetch_add(1, Ordering::AcqRel);

                    let was_active = WHEEL_ACTIVE.swap(false, Ordering::AcqRel);
                    let suppress = SUPPRESS_NEXT_UP.swap(false, Ordering::AcqRel);

                    if was_active {
                        if let Some(tx) = HOOK_TX.get() {
                            let _ = tx.send(RawHookMsg::Release { x, y });
                        }
                        cancel_target_window_mode(
                            PRESS_X.load(Ordering::Relaxed),
                            PRESS_Y.load(Ordering::Relaxed),
                        );
                        return LRESULT(1);
                    }

                    if suppress {
                        cancel_target_window_mode(
                            PRESS_X.load(Ordering::Relaxed),
                            PRESS_Y.load(Ordering::Relaxed),
                        );
                        return LRESULT(1);
                    }
                }
                _ => {}
            }
        }

        CallNextHookEx(None, code, wparam, lparam)
    }

    unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 && WHEEL_ACTIVE.load(Ordering::Acquire) {
            let msg = wparam.0 as u32;
            if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                let info = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
                if info.vkCode == VK_ESCAPE.0 as u32 {
                    WHEEL_ACTIVE.store(false, Ordering::Release);
                    SUPPRESS_NEXT_UP.store(true, Ordering::Release);
                    if let Some(tx) = HOOK_TX.get() {
                        let _ = tx.send(RawHookMsg::Cancel);
                    }
                    return LRESULT(1);
                }
            }
        }

        CallNextHookEx(None, code, wparam, lparam)
    }

    unsafe fn cancel_target_window_mode(x: i32, y: i32) {
        let hwnd = WindowFromPoint(POINT { x, y });
        if !hwnd.0.is_null() {
            let _ = PostMessageW(hwnd, WM_CANCELMODE, WPARAM(0), LPARAM(0));
        }
    }

    pub fn start_mouse_hook<P, F>(
        config: HookConfig,
        should_open: P,
        on_event: F,
    ) -> Result<(), Win32Error>
    where
        P: Fn(i32, i32) -> bool + Send + Sync + 'static,
        F: Fn(MouseWheelEvent) + Send + Sync + 'static,
    {
        DRAG_THRESHOLD_PX.store(config.drag_cancel_distance_px.max(4), Ordering::Relaxed);
        HOLD_THRESHOLD_MS.store(
            super::clamp_hold_threshold_ms(config.hold_threshold_ms),
            Ordering::Relaxed,
        );

        let (tx, rx) = mpsc::channel::<RawHookMsg>();
        if HOOK_TX.set(tx).is_err() {
            return Err(Win32Error::HookInstallFailed(
                "mouse hook is already running".to_string(),
            ));
        }

        let should_open = Arc::new(should_open);
        let on_event = Arc::new(on_event);

        // Event dispatcher thread: executes COM queries and Tauri callbacks safely off the hook thread.
        thread::Builder::new()
            .name("fw-hook-dispatch".to_string())
            .spawn(move || {
                while let Ok(msg) = rx.recv() {
                    match msg {
                        RawHookMsg::RButtonDown { gen, x, y } => {
                            let should_open = Arc::clone(&should_open);
                            let on_event = Arc::clone(&on_event);
                            let hold_ms = HOLD_THRESHOLD_MS.load(Ordering::Relaxed);
                            thread::spawn(move || {
                                let step = Duration::from_millis(15);
                                let total = Duration::from_millis(hold_ms);
                                let mut elapsed = Duration::ZERO;

                                while elapsed < total {
                                    if !RIGHT_DOWN.load(Ordering::Acquire)
                                        || PRESS_GEN.load(Ordering::Acquire) != gen
                                        || DRAG_CANCELLED.load(Ordering::Relaxed)
                                    {
                                        return;
                                    }
                                    let sleep_for = step.min(total - elapsed);
                                    thread::sleep(sleep_for);
                                    elapsed += sleep_for;
                                }

                                if !RIGHT_DOWN.load(Ordering::Acquire)
                                    || PRESS_GEN.load(Ordering::Acquire) != gen
                                    || DRAG_CANCELLED.load(Ordering::Relaxed)
                                {
                                    return;
                                }

                                if should_open(x, y)
                                    && RIGHT_DOWN.load(Ordering::Acquire)
                                    && PRESS_GEN.load(Ordering::Acquire) == gen
                                {
                                    WHEEL_ACTIVE.store(true, Ordering::Release);
                                    on_event(MouseWheelEvent::Opened { x, y });
                                }
                            });
                        }
                        RawHookMsg::Move { x, y } => {
                            on_event(MouseWheelEvent::Moved { x, y });
                        }
                        RawHookMsg::Release { x, y } => {
                            on_event(MouseWheelEvent::Released { x, y });
                        }
                        RawHookMsg::Cancel => {
                            on_event(MouseWheelEvent::Cancelled);
                        }
                    }
                }
            })
            .map_err(|e| Win32Error::HookInstallFailed(e.to_string()))?;

        // Dedicated message-pump thread for WH_MOUSE_LL and WH_KEYBOARD_LL.
        let (init_tx, init_rx) = mpsc::channel::<Result<(), Win32Error>>();
        thread::Builder::new()
            .name("fw-win32-hook".to_string())
            .spawn(move || unsafe {
                let module = match GetModuleHandleW(None) {
                    Ok(h) => HINSTANCE(h.0),
                    Err(e) => {
                        let _ = init_tx.send(Err(Win32Error::HookInstallFailed(e.to_string())));
                        return;
                    }
                };

                let mouse_hook = match SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module, 0) {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = init_tx.send(Err(Win32Error::HookInstallFailed(e.to_string())));
                        return;
                    }
                };

                let kbd_hook =
                    match SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), module, 0) {
                        Ok(h) => h,
                        Err(e) => {
                            let _ = UnhookWindowsHookEx(mouse_hook);
                            let _ = init_tx.send(Err(Win32Error::HookInstallFailed(e.to_string())));
                            return;
                        }
                    };

                let _ = init_tx.send(Ok(()));

                let mut msg = MSG::default();
                while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                let _ = UnhookWindowsHookEx(kbd_hook);
                let _ = UnhookWindowsHookEx(mouse_hook);
            })
            .map_err(|e| Win32Error::HookInstallFailed(e.to_string()))?;

        init_rx
            .recv()
            .map_err(|e| Win32Error::HookInstallFailed(e.to_string()))?
    }
}

/// Update the right-click hold threshold live (clamped to `150..=500` ms).
pub fn set_hold_threshold_ms(ms: u64) {
    #[cfg(windows)]
    imp::set_hold_threshold_ms(ms);
    #[cfg(not(windows))]
    let _ = ms;
}

/// Start listening for right-click hold gestures on Windows.
///
/// `should_open` is invoked after holding right-click for `config.hold_threshold_ms` to verify
/// whether the wheel should activate (e.g., cursor is over supported image files in Explorer/Desktop).
pub fn start_mouse_hook<P, F>(
    config: HookConfig,
    should_open: P,
    on_event: F,
) -> Result<(), Win32Error>
where
    P: Fn(i32, i32) -> bool + Send + Sync + 'static,
    F: Fn(MouseWheelEvent) + Send + Sync + 'static,
{
    #[cfg(windows)]
    {
        imp::start_mouse_hook(config, should_open, on_event)
    }

    #[cfg(not(windows))]
    {
        let _ = (config, should_open, on_event);
        Err(Win32Error::UnsupportedPlatform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_hold_threshold_bounds_range() {
        assert_eq!(clamp_hold_threshold_ms(50), MIN_HOLD_THRESHOLD_MS);
        assert_eq!(clamp_hold_threshold_ms(150), 150);
        assert_eq!(clamp_hold_threshold_ms(250), 250);
        assert_eq!(clamp_hold_threshold_ms(500), 500);
        assert_eq!(clamp_hold_threshold_ms(900), MAX_HOLD_THRESHOLD_MS);

        #[cfg(windows)]
        {
            set_hold_threshold_ms(325);
            assert_eq!(imp::get_hold_threshold_ms(), 325);
            set_hold_threshold_ms(10);
            assert_eq!(imp::get_hold_threshold_ms(), MIN_HOLD_THRESHOLD_MS);
            set_hold_threshold_ms(250);
        }
    }
}
