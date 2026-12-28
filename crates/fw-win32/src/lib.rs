pub mod clipboard;
pub mod error;
pub mod hook;
pub mod recycle;
pub mod shell;
pub mod single_instance;
pub mod startup;

pub use clipboard::{copy_image_to_clipboard, copy_text_to_clipboard};

pub use error::Win32Error;
pub use hook::{
    clamp_hold_threshold_ms, set_hold_threshold_ms, start_mouse_hook, HookConfig, MouseWheelEvent,
    MAX_HOLD_THRESHOLD_MS, MIN_HOLD_THRESHOLD_MS,
};
pub use recycle::move_to_recycle_bin;
pub use shell::{get_selected_explorer_files, ExplorerContext};
pub use single_instance::{acquire_single_instance, SingleInstanceGuard, SingleInstanceOutcome};
pub use startup::{is_launch_at_startup_enabled, set_launch_at_startup};
