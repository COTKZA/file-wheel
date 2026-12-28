use crate::Win32Error;

#[cfg(windows)]
const MUTEX_NAME: &str = r"Local\com.cotkza.filewheel.single_instance.mutex";
#[cfg(windows)]
const ACTIVATE_EVENT_NAME: &str = r"Local\com.cotkza.filewheel.single_instance.activate";

/// Outcome returned when checking whether another File Wheel instance is already running.
#[derive(Debug)]
pub enum SingleInstanceOutcome {
    /// This process owns the single-instance lock for its lifetime.
    Primary(SingleInstanceGuard),
    /// Another instance is already running and has been signaled to activate.
    AlreadyRunning,
}

#[cfg(windows)]
mod platform {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
        INFINITE,
    };

    use super::SingleInstanceOutcome;
    use crate::Win32Error;

    fn to_wide_nul(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    /// RAII guard holding the session-scoped single-instance Win32 mutex and activation event.
    #[derive(Debug)]
    pub struct SingleInstanceGuard {
        mutex_raw: isize,
        event_raw: isize,
        shutdown: Arc<AtomicBool>,
        listener: Option<JoinHandle<()>>,
    }

    // Win32 kernel handles (mutex/event) are safe to close and signal across threads.
    unsafe impl Send for SingleInstanceGuard {}
    unsafe impl Sync for SingleInstanceGuard {}

    impl SingleInstanceGuard {
        /// Spawn a lightweight thread waiting on the named activation event (0% idle CPU).
        ///
        /// When a second instance starts, `on_activate` is invoked so the primary instance
        /// can bring up its Settings window.
        pub fn spawn_activation_listener<F>(&mut self, on_activate: F)
        where
            F: Fn() + Send + 'static,
        {
            if self.listener.is_some() || self.event_raw == 0 {
                return;
            }
            let event_raw = self.event_raw;
            let shutdown = Arc::clone(&self.shutdown);
            let handle = thread::spawn(move || loop {
                let wait = unsafe { WaitForSingleObject(HANDLE(event_raw as *mut _), INFINITE) };
                if shutdown.load(Ordering::Acquire) {
                    break;
                }
                if wait == WAIT_OBJECT_0 {
                    on_activate();
                } else {
                    break;
                }
            });
            self.listener = Some(handle);
        }
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            self.shutdown.store(true, Ordering::Release);
            if self.event_raw != 0 {
                unsafe {
                    let _ = SetEvent(HANDLE(self.event_raw as *mut _));
                }
            }
            if let Some(listener) = self.listener.take() {
                let _ = listener.join();
            }
            if self.event_raw != 0 {
                unsafe {
                    let _ = CloseHandle(HANDLE(self.event_raw as *mut _));
                }
                self.event_raw = 0;
            }
            if self.mutex_raw != 0 {
                unsafe {
                    let _ = CloseHandle(HANDLE(self.mutex_raw as *mut _));
                }
                self.mutex_raw = 0;
            }
        }
    }

    pub fn acquire_named_single_instance(
        mutex_name: &str,
        event_name: &str,
    ) -> Result<SingleInstanceOutcome, Win32Error> {
        let wide_mutex = to_wide_nul(mutex_name);
        let wide_event = to_wide_nul(event_name);

        let mutex = unsafe { CreateMutexW(None, false, PCWSTR(wide_mutex.as_ptr())) }.map_err(
            |err| Win32Error::SingleInstanceFailed(format!("CreateMutexW failed: {err}")),
        )?;
        let already_exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;

        if already_exists {
            unsafe {
                let _ = CloseHandle(mutex);
                if let Ok(event) =
                    OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(wide_event.as_ptr()))
                {
                    let _ = SetEvent(event);
                    let _ = CloseHandle(event);
                }
            }
            return Ok(SingleInstanceOutcome::AlreadyRunning);
        }

        let event = unsafe { CreateEventW(None, false, false, PCWSTR(wide_event.as_ptr())) }
            .map_err(|err| {
                unsafe {
                    let _ = CloseHandle(mutex);
                }
                Win32Error::SingleInstanceFailed(format!("CreateEventW failed: {err}"))
            })?;

        Ok(SingleInstanceOutcome::Primary(SingleInstanceGuard {
            mutex_raw: mutex.0 as isize,
            event_raw: event.0 as isize,
            shutdown: Arc::new(AtomicBool::new(false)),
            listener: None,
        }))
    }
}

#[cfg(not(windows))]
mod platform {
    use super::SingleInstanceOutcome;
    use crate::Win32Error;

    #[derive(Debug)]
    pub struct SingleInstanceGuard;

    impl SingleInstanceGuard {
        pub fn spawn_activation_listener<F>(&mut self, _on_activate: F)
        where
            F: Fn() + Send + 'static,
        {
        }
    }

    pub fn acquire_named_single_instance(
        _mutex_name: &str,
        _event_name: &str,
    ) -> Result<SingleInstanceOutcome, Win32Error> {
        Ok(SingleInstanceOutcome::Primary(SingleInstanceGuard))
    }
}

pub use platform::SingleInstanceGuard;

/// Acquire File Wheel's session-scoped single-instance lock.
///
/// If another instance is already running in this Windows user session, this signals
/// the running instance to open its Settings window and returns [`SingleInstanceOutcome::AlreadyRunning`].
pub fn acquire_single_instance() -> Result<SingleInstanceOutcome, Win32Error> {
    #[cfg(windows)]
    {
        platform::acquire_named_single_instance(MUTEX_NAME, ACTIVATE_EVENT_NAME)
    }
    #[cfg(not(windows))]
    {
        platform::acquire_named_single_instance("", "")
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    #[test]
    fn named_single_instance_signals_primary_and_releases_on_drop() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let pid = std::process::id();
        let mutex_name = format!(r"Local\com.cotkza.filewheel.test.{pid}.{stamp}.mutex");
        let event_name = format!(r"Local\com.cotkza.filewheel.test.{pid}.{stamp}.event");

        let first = platform::acquire_named_single_instance(&mutex_name, &event_name)
            .expect("first acquire should succeed");
        let SingleInstanceOutcome::Primary(mut primary) = first else {
            panic!("expected Primary outcome on first acquire");
        };

        let calls = Arc::new(AtomicUsize::new(0));
        let signal = Arc::new((Mutex::new(false), Condvar::new()));
        let calls_cb = Arc::clone(&calls);
        let signal_cb = Arc::clone(&signal);
        primary.spawn_activation_listener(move || {
            calls_cb.fetch_add(1, Ordering::SeqCst);
            let (lock, cvar) = &*signal_cb;
            if let Ok(mut woken) = lock.lock() {
                *woken = true;
                cvar.notify_all();
            }
        });

        let second = platform::acquire_named_single_instance(&mutex_name, &event_name)
            .expect("second acquire should succeed");
        assert!(matches!(second, SingleInstanceOutcome::AlreadyRunning));

        let (lock, cvar) = &*signal;
        let guard = lock.lock().unwrap();
        let (guard, _) = cvar
            .wait_timeout_while(guard, Duration::from_secs(2), |woken| !*woken)
            .unwrap();
        assert!(*guard, "primary listener should have been signaled");
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        drop(primary);

        let third = platform::acquire_named_single_instance(&mutex_name, &event_name)
            .expect("acquire after drop should succeed");
        assert!(matches!(third, SingleInstanceOutcome::Primary(_)));
    }
}
