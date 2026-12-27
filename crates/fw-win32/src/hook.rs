use crate::Win32Error;

/// Configuration for right-click hold detection.
#[derive(Debug, Clone, Copy)]
pub struct HookConfig {
    /// Duration in milliseconds that right-click must be held before opening the wheel.
    pub hold_threshold_ms: u64,
}

impl Default for HookConfig {
    fn default() -> Self {
        Self {
            hold_threshold_ms: 250,
        }
    }
}

/// High-level events emitted by the Win32 mouse hook (`WH_MOUSE_LL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseWheelEvent {
    Opened { x: i32, y: i32 },
    Moved { x: i32, y: i32 },
    Released { x: i32, y: i32 },
    Cancelled,
}

/// Start listening for right-click hold gestures on Windows.
pub fn start_mouse_hook<F>(_config: HookConfig, _on_event: F) -> Result<(), Win32Error>
where
    F: Fn(MouseWheelEvent) + Send + 'static,
{
    Err(Win32Error::NotImplemented("WH_MOUSE_LL mouse hook"))
}
