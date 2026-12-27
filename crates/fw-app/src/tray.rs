use tauri::{
    image::Image,
    menu::{IconMenuItem, Menu, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Manager, Runtime,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

use crate::state::AppState;

const MENU_TOGGLE_PAUSE: &str = "toggle_pause";
const MENU_CHECK_UPDATES: &str = "check_updates";
const MENU_QUIT: &str = "quit";

const ICON_PAUSE_PNG: &[u8] = include_bytes!("../icons/tray-pause.png");
const ICON_RESUME_PNG: &[u8] = include_bytes!("../icons/tray-resume.png");
const ICON_UPDATE_PNG: &[u8] = include_bytes!("../icons/tray-update.png");
const ICON_QUIT_PNG: &[u8] = include_bytes!("../icons/tray-quit.png");

/// Actions exposed in the Windows System Tray menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    TogglePause,
    CheckForUpdates,
    Quit,
}

impl TrayAction {
    pub fn from_menu_id(id: &str) -> Option<Self> {
        match id {
            MENU_TOGGLE_PAUSE => Some(Self::TogglePause),
            MENU_CHECK_UPDATES => Some(Self::CheckForUpdates),
            MENU_QUIT => Some(Self::Quit),
            _ => None,
        }
    }
}

fn load_menu_icon(bytes: &[u8]) -> Option<Image<'static>> {
    Image::from_bytes(bytes).ok()
}

/// Build and register the Windows System Tray icon and right-click context menu.
pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let toggle_pause = IconMenuItem::with_id(
        app,
        MENU_TOGGLE_PAUSE,
        "Pause",
        true,
        load_menu_icon(ICON_PAUSE_PNG),
        None::<&str>,
    )?;
    let check_updates = IconMenuItem::with_id(
        app,
        MENU_CHECK_UPDATES,
        "Check for Updates",
        true,
        load_menu_icon(ICON_UPDATE_PNG),
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = IconMenuItem::with_id(
        app,
        MENU_QUIT,
        "Quit",
        true,
        load_menu_icon(ICON_QUIT_PNG),
        None::<&str>,
    )?;

    let menu = Menu::with_items(app, &[&toggle_pause, &check_updates, &separator, &quit])?;
    let toggle_item_handle = toggle_pause.clone();

    let mut builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("File Wheel")
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            let Some(action) = TrayAction::from_menu_id(event.id.as_ref()) else {
                return;
            };

            match action {
                TrayAction::TogglePause => {
                    if let Some(state) = app.try_state::<std::sync::Mutex<AppState>>() {
                        if let Ok(mut guard) = state.lock() {
                            guard.paused = !guard.paused;
                            let (label, icon_bytes) = if guard.paused {
                                ("Resume", ICON_RESUME_PNG)
                            } else {
                                ("Pause", ICON_PAUSE_PNG)
                            };
                            let _ = toggle_item_handle.set_text(label);
                            let _ = toggle_item_handle.set_icon(load_menu_icon(icon_bytes));
                        }
                    }
                }
                TrayAction::CheckForUpdates => {
                    let handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        check_for_updates(handle).await;
                    });
                }
                TrayAction::Quit => {
                    app.exit(0);
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

/// Check GitHub Releases (`latest.json`) for updates, prompt the user, and install if accepted.
async fn check_for_updates<R: Runtime>(app: AppHandle<R>) {
    let updater = match app.updater() {
        Ok(updater) => updater,
        Err(err) => {
            app.dialog()
                .message(format!("Could not start the updater:\n{err}"))
                .title("File Wheel Update")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
            return;
        }
    };

    match updater.check().await {
        Ok(Some(update)) => {
            let version = update.version.clone();
            let current = update.current_version.clone();
            let handle = app.clone();

            app.dialog()
                .message(format!(
                    "Version v{version} is available (you are on v{current}).\nDownload and install it now?"
                ))
                .title("Update Available — File Wheel")
                .kind(MessageDialogKind::Info)
                .buttons(MessageDialogButtons::OkCancel)
                .show(move |accepted| {
                    if !accepted {
                        return;
                    }

                    let install_handle = handle.clone();
                    tauri::async_runtime::spawn(async move {
                        match update.download_and_install(|_, _| {}, || {}).await {
                            Ok(()) => {
                                install_handle.restart();
                            }
                            Err(err) => {
                                install_handle
                                    .dialog()
                                    .message(format!(
                                        "Failed to download or install the update:\n{err}"
                                    ))
                                    .title("File Wheel Update")
                                    .kind(MessageDialogKind::Error)
                                    .show(|_| {});
                            }
                        }
                    });
                });
        }
        Ok(None) => {
            app.dialog()
                .message(format!(
                    "You are already on the latest version (v{}).",
                    app.package_info().version
                ))
                .title("File Wheel Update")
                .kind(MessageDialogKind::Info)
                .show(|_| {});
        }
        Err(err) => {
            app.dialog()
                .message(format!("Could not check for updates:\n{err}"))
                .title("File Wheel Update")
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    }
}
