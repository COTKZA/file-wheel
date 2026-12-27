pub mod commands;
pub mod state;
pub mod tray;

use std::sync::Mutex;

use fw_win32::HookConfig;

/// Entry point for the File Wheel desktop application.
pub fn run() {
    let config = HookConfig::default();
    let app_state = state::AppState::new();

    println!(
        "File Wheel initializing (hold threshold: {}ms)",
        config.hold_threshold_ms
    );

    tauri::Builder::default()
        .manage(Mutex::new(app_state))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            tray::setup_tray(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running File Wheel");
}
