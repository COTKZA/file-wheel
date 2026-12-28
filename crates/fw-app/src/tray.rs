use tauri::{
    image::Image,
    menu::{CheckMenuItem, IconMenuItem, Menu, PredefinedMenuItem, Submenu},
    tray::TrayIconBuilder,
    AppHandle, Manager, Runtime, Theme,
};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

use crate::state::{AppState, ThemeMode};

const MENU_TOGGLE_PAUSE: &str = "toggle_pause";
const MENU_SETTINGS: &str = "open_settings";
const MENU_THEME_SUBMENU: &str = "theme_menu";
const MENU_THEME_SYSTEM: &str = "theme_system";
const MENU_THEME_DARK: &str = "theme_dark";
const MENU_THEME_LIGHT: &str = "theme_light";
const MENU_CHECK_UPDATES: &str = "check_updates";
const MENU_QUIT: &str = "quit";

struct TrayIconSet {
    pause: &'static [u8],
    resume: &'static [u8],
    settings: &'static [u8],
    theme: &'static [u8],
    update: &'static [u8],
    quit: &'static [u8],
}

const DARK_ICONS: TrayIconSet = TrayIconSet {
    pause: include_bytes!("../icons/tray/dark/pause.png"),
    resume: include_bytes!("../icons/tray/dark/resume.png"),
    settings: include_bytes!("../icons/tray/dark/settings.png"),
    theme: include_bytes!("../icons/tray/dark/theme.png"),
    update: include_bytes!("../icons/tray/dark/update.png"),
    quit: include_bytes!("../icons/tray/dark/quit.png"),
};

const LIGHT_ICONS: TrayIconSet = TrayIconSet {
    pause: include_bytes!("../icons/tray/light/pause.png"),
    resume: include_bytes!("../icons/tray/light/resume.png"),
    settings: include_bytes!("../icons/tray/light/settings.png"),
    theme: include_bytes!("../icons/tray/light/theme.png"),
    update: include_bytes!("../icons/tray/light/update.png"),
    quit: include_bytes!("../icons/tray/light/quit.png"),
};

/// Cloned handles to System Tray menu items whose icons or checkmarks adapt to theme changes.
pub struct TrayMenuHandles<R: Runtime> {
    toggle_pause: IconMenuItem<R>,
    settings: IconMenuItem<R>,
    theme_submenu: Submenu<R>,
    theme_system: CheckMenuItem<R>,
    theme_dark: CheckMenuItem<R>,
    theme_light: CheckMenuItem<R>,
    check_updates: IconMenuItem<R>,
    quit: IconMenuItem<R>,
}

impl<R: Runtime> Clone for TrayMenuHandles<R> {
    fn clone(&self) -> Self {
        Self {
            toggle_pause: self.toggle_pause.clone(),
            settings: self.settings.clone(),
            theme_submenu: self.theme_submenu.clone(),
            theme_system: self.theme_system.clone(),
            theme_dark: self.theme_dark.clone(),
            theme_light: self.theme_light.clone(),
            check_updates: self.check_updates.clone(),
            quit: self.quit.clone(),
        }
    }
}

/// Actions exposed in the Windows System Tray menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    TogglePause,
    OpenSettings,
    ThemeSystem,
    ThemeDark,
    ThemeLight,
    CheckForUpdates,
    Quit,
}

impl TrayAction {
    pub fn from_menu_id(id: &str) -> Option<Self> {
        match id {
            MENU_TOGGLE_PAUSE => Some(Self::TogglePause),
            MENU_SETTINGS => Some(Self::OpenSettings),
            MENU_THEME_SYSTEM => Some(Self::ThemeSystem),
            MENU_THEME_DARK => Some(Self::ThemeDark),
            MENU_THEME_LIGHT => Some(Self::ThemeLight),
            MENU_CHECK_UPDATES => Some(Self::CheckForUpdates),
            MENU_QUIT => Some(Self::Quit),
            _ => None,
        }
    }
}

/// Resolve whether System Tray menu icons should use the dark variant.
pub fn resolve_tray_is_dark(mode: ThemeMode, os_theme: Option<Theme>) -> bool {
    match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => !matches!(os_theme, Some(Theme::Light)),
    }
}

fn detect_os_theme<R: Runtime>(app: &AppHandle<R>) -> Option<Theme> {
    app.get_webview_window("wheel")
        .and_then(|w| w.theme().ok())
        .or_else(|| app.get_webview_window("toast").and_then(|w| w.theme().ok()))
}

fn load_menu_icon(bytes: &[u8]) -> Option<Image<'static>> {
    Image::from_bytes(bytes).ok()
}

fn icons_for_theme(is_dark: bool) -> &'static TrayIconSet {
    if is_dark {
        &DARK_ICONS
    } else {
        &LIGHT_ICONS
    }
}

fn apply_tray_icons<R: Runtime>(handles: &TrayMenuHandles<R>, paused: bool, is_dark: bool) {
    let icons = icons_for_theme(is_dark);
    let toggle_bytes = if paused { icons.resume } else { icons.pause };
    let _ = handles.toggle_pause.set_icon(load_menu_icon(toggle_bytes));
    let _ = handles.settings.set_icon(load_menu_icon(icons.settings));
    let _ = handles.theme_submenu.set_icon(load_menu_icon(icons.theme));
    let _ = handles.check_updates.set_icon(load_menu_icon(icons.update));
    let _ = handles.quit.set_icon(load_menu_icon(icons.quit));
}

/// Sync System Tray theme checkmarks and icons when the theme mode changes from Settings or Tray.
pub fn sync_tray_for_theme_change<R: Runtime>(app: &AppHandle<R>, mode: ThemeMode) {
    let paused = app
        .try_state::<std::sync::Mutex<AppState>>()
        .and_then(|s| s.lock().ok().map(|g| g.paused))
        .unwrap_or(false);

    if let Some(handles) = app.try_state::<TrayMenuHandles<R>>() {
        let _ = handles.theme_system.set_checked(mode == ThemeMode::System);
        let _ = handles.theme_dark.set_checked(mode == ThemeMode::Dark);
        let _ = handles.theme_light.set_checked(mode == ThemeMode::Light);
        let is_dark = resolve_tray_is_dark(mode, detect_os_theme(app));
        apply_tray_icons(handles.inner(), paused, is_dark);
    }
}

/// Sync System Tray menu icons when Windows changes Light/Dark mode while `ThemeMode::System` is active.
pub fn sync_tray_icons_for_os_theme<R: Runtime>(app: &AppHandle<R>, os_theme: Theme) {
    let snapshot = app
        .try_state::<std::sync::Mutex<AppState>>()
        .and_then(|s| s.lock().ok().map(|g| (g.settings.theme, g.paused)));

    let Some((ThemeMode::System, paused)) = snapshot else {
        return;
    };

    if let Some(handles) = app.try_state::<TrayMenuHandles<R>>() {
        let is_dark = resolve_tray_is_dark(ThemeMode::System, Some(os_theme));
        apply_tray_icons(handles.inner(), paused, is_dark);
    }
}

/// Build and register the Windows System Tray icon and right-click context menu.
pub fn setup_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let (initial_theme, initial_paused) = app
        .try_state::<std::sync::Mutex<AppState>>()
        .and_then(|s| s.lock().ok().map(|g| (g.settings.theme, g.paused)))
        .unwrap_or((ThemeMode::System, false));

    let initial_is_dark = resolve_tray_is_dark(initial_theme, detect_os_theme(app));
    let initial_icons = icons_for_theme(initial_is_dark);

    let (toggle_label, toggle_bytes) = if initial_paused {
        ("Resume", initial_icons.resume)
    } else {
        ("Pause", initial_icons.pause)
    };

    let toggle_pause = IconMenuItem::with_id(
        app,
        MENU_TOGGLE_PAUSE,
        toggle_label,
        true,
        load_menu_icon(toggle_bytes),
        None::<&str>,
    )?;

    let settings_item = IconMenuItem::with_id(
        app,
        MENU_SETTINGS,
        "Settings",
        true,
        load_menu_icon(initial_icons.settings),
        None::<&str>,
    )?;

    let theme_system = CheckMenuItem::with_id(
        app,
        MENU_THEME_SYSTEM,
        "System",
        true,
        initial_theme == ThemeMode::System,
        None::<&str>,
    )?;
    let theme_dark = CheckMenuItem::with_id(
        app,
        MENU_THEME_DARK,
        "Dark",
        true,
        initial_theme == ThemeMode::Dark,
        None::<&str>,
    )?;
    let theme_light = CheckMenuItem::with_id(
        app,
        MENU_THEME_LIGHT,
        "Light",
        true,
        initial_theme == ThemeMode::Light,
        None::<&str>,
    )?;
    let theme_submenu = Submenu::with_id_and_items(
        app,
        MENU_THEME_SUBMENU,
        "Theme",
        true,
        &[&theme_system, &theme_dark, &theme_light],
    )?;
    let _ = theme_submenu.set_icon(load_menu_icon(initial_icons.theme));

    let check_updates = IconMenuItem::with_id(
        app,
        MENU_CHECK_UPDATES,
        "Check for Updates",
        true,
        load_menu_icon(initial_icons.update),
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = IconMenuItem::with_id(
        app,
        MENU_QUIT,
        "Quit",
        true,
        load_menu_icon(initial_icons.quit),
        None::<&str>,
    )?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_pause,
            &settings_item,
            &theme_submenu,
            &check_updates,
            &separator,
            &quit,
        ],
    )?;

    let menu_handles = TrayMenuHandles {
        toggle_pause: toggle_pause.clone(),
        settings: settings_item.clone(),
        theme_submenu: theme_submenu.clone(),
        theme_system: theme_system.clone(),
        theme_dark: theme_dark.clone(),
        theme_light: theme_light.clone(),
        check_updates: check_updates.clone(),
        quit: quit.clone(),
    };
    app.manage(menu_handles.clone());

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
                    let next = app
                        .try_state::<std::sync::Mutex<AppState>>()
                        .and_then(|state| {
                            state.lock().ok().map(|mut guard| {
                                guard.paused = !guard.paused;
                                (guard.paused, guard.settings.theme)
                            })
                        });

                    if let Some((paused, theme_mode)) = next {
                        let is_dark = resolve_tray_is_dark(theme_mode, detect_os_theme(app));
                        let icons = icons_for_theme(is_dark);
                        let (label, icon_bytes) = if paused {
                            ("Resume", icons.resume)
                        } else {
                            ("Pause", icons.pause)
                        };
                        let _ = menu_handles.toggle_pause.set_text(label);
                        let _ = menu_handles
                            .toggle_pause
                            .set_icon(load_menu_icon(icon_bytes));
                    }
                }
                TrayAction::OpenSettings => {
                    crate::open_settings_window(app);
                }
                TrayAction::ThemeSystem | TrayAction::ThemeDark | TrayAction::ThemeLight => {
                    let mode = match action {
                        TrayAction::ThemeDark => ThemeMode::Dark,
                        TrayAction::ThemeLight => ThemeMode::Light,
                        _ => ThemeMode::System,
                    };

                    if let Some(state) = app.try_state::<std::sync::Mutex<AppState>>() {
                        if let Ok(mut guard) = state.lock() {
                            guard.settings.theme = mode;
                        }
                    }

                    crate::save_theme_mode(app, mode);
                    sync_tray_for_theme_change(app, mode);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_tray_is_dark_handles_all_modes() {
        assert!(resolve_tray_is_dark(ThemeMode::Dark, Some(Theme::Light)));
        assert!(!resolve_tray_is_dark(ThemeMode::Light, Some(Theme::Dark)));
        assert!(resolve_tray_is_dark(ThemeMode::System, Some(Theme::Dark)));
        assert!(!resolve_tray_is_dark(ThemeMode::System, Some(Theme::Light)));
        assert!(resolve_tray_is_dark(ThemeMode::System, None));
    }

    #[test]
    fn all_embedded_tray_icons_decode_as_32x32() {
        let sets = [("dark", &DARK_ICONS), ("light", &LIGHT_ICONS)];
        for (variant, set) in sets {
            let entries = [
                ("pause", set.pause),
                ("resume", set.resume),
                ("settings", set.settings),
                ("theme", set.theme),
                ("update", set.update),
                ("quit", set.quit),
            ];
            for (name, bytes) in entries {
                let img = Image::from_bytes(bytes)
                    .unwrap_or_else(|err| panic!("failed to decode {name}-{variant}: {err}"));
                assert_eq!(img.width(), 32, "{name}-{variant} width");
                assert_eq!(img.height(), 32, "{name}-{variant} height");
            }
        }
    }
}
