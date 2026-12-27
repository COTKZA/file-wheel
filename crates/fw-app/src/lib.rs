pub mod commands;
pub mod state;
pub mod tray;

use fw_win32::HookConfig;

/// Entry point for the File Wheel desktop application.
pub fn run() {
    let config = HookConfig::default();
    let _state = state::AppState::new();
    println!(
        "File Wheel workspace initialized (hold threshold: {}ms)",
        config.hold_threshold_ms
    );
}
