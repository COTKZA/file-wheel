pub mod commands;
pub mod state;
pub mod tray;

use std::fs;
use std::sync::Mutex;
use std::thread;

use fw_win32::{get_selected_explorer_files, start_mouse_hook, HookConfig, MouseWheelEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Runtime};

use crate::commands::{
    available_category_actions, convert_selected_files, filter_convertible_images,
    format_selection_label, merge_selected_files_zip, merge_selected_images_pdf, ToastPayload,
    WheelAction, WheelCategory, WheelCategoryGroupDto, WheelMovePayload, WheelOpenPayload,
    WheelTargetDto,
};
use crate::state::{
    resolve_two_ring_hover, AppState, ThemeMode, WHEEL_DEADZONE_LOGICAL_PX,
    WHEEL_OUTER_RING_START_PX, WHEEL_WINDOW_LOGICAL_SIZE,
};

const TOAST_WINDOW_LOGICAL_WIDTH: f64 = 360.0;
const TOAST_WINDOW_LOGICAL_HEIGHT: f64 = 110.0;
const THEME_CONFIG_FILE: &str = "theme.txt";

/// Entry point for the File Wheel desktop application.
pub fn run() {
    let app_state = AppState::new();

    tauri::Builder::default()
        .manage(Mutex::new(app_state))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::get_theme,
            commands::set_theme,
            commands::get_settings,
            commands::set_launch_at_startup,
            commands::close_settings,
            commands::drag_settings,
            commands::hide_toast
        ])
        .on_window_event(|window, event| match (window.label(), event) {
            ("wheel", tauri::WindowEvent::ThemeChanged(theme)) => {
                tray::sync_tray_icons_for_os_theme(window.app_handle(), *theme);
            }
            ("settings", tauri::WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                let _ = window.hide();
            }
            _ => {}
        })
        .setup(|app| {
            let handle = app.handle().clone();
            let initial_theme = load_theme_mode(&handle);
            if let Ok(mut guard) = handle.state::<Mutex<AppState>>().lock() {
                guard.theme_mode = initial_theme;
            }

            tray::setup_tray(&handle)?;

            configure_overlay_windows(&handle);
            spawn_mouse_hook_listener(handle);

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running File Wheel");
}

fn load_theme_mode<R: Runtime>(app: &AppHandle<R>) -> ThemeMode {
    let Ok(dir) = app.path().app_config_dir() else {
        return ThemeMode::System;
    };
    let path = dir.join(THEME_CONFIG_FILE);
    fs::read_to_string(path)
        .map(|s| ThemeMode::from_str_lossy(&s))
        .unwrap_or_default()
}

/// Persist the selected theme mode and broadcast it to all WebView windows.
pub fn save_theme_mode<R: Runtime>(app: &AppHandle<R>, mode: ThemeMode) {
    if let Ok(dir) = app.path().app_config_dir() {
        let _ = fs::create_dir_all(&dir);
        let _ = fs::write(dir.join(THEME_CONFIG_FILE), mode.as_str());
    }
    let _ = app.emit("theme:changed", mode.as_str());
}

/// Center, show, and focus the Settings window, refreshing its live Windows Registry state.
pub fn open_settings_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(settings) = app.get_webview_window("settings") {
        let _ = settings.center();
        let _ = settings.unminimize();
        let _ = settings.show();
        let _ = settings.set_focus();
        let _ = settings.emit("settings:refresh", ());
    }
}

fn configure_overlay_windows<R: Runtime>(app: &AppHandle<R>) {
    if let Some(wheel) = app.get_webview_window("wheel") {
        let _ = wheel.set_ignore_cursor_events(true);
        let _ = wheel.hide();
    }

    if let Some(toast) = app.get_webview_window("toast") {
        let _ = toast.set_ignore_cursor_events(true);
        position_toast_window(&toast);
        let _ = toast.hide();
    }

    if let Some(settings) = app.get_webview_window("settings") {
        let _ = settings.hide();
    }
}

fn position_toast_window<R: Runtime>(toast: &tauri::WebviewWindow<R>) {
    let Ok(Some(monitor)) = toast.primary_monitor() else {
        return;
    };

    let scale = monitor.scale_factor();
    let monitor_pos = monitor.position();
    let monitor_size = monitor.size();

    let toast_w = (TOAST_WINDOW_LOGICAL_WIDTH * scale).round() as i32;
    let toast_h = (TOAST_WINDOW_LOGICAL_HEIGHT * scale).round() as i32;
    let margin_right = (20.0 * scale).round() as i32;
    let margin_bottom = (64.0 * scale).round() as i32;

    let x = monitor_pos.x + monitor_size.width as i32 - toast_w - margin_right;
    let y = monitor_pos.y + monitor_size.height as i32 - toast_h - margin_bottom;

    let _ = toast.set_position(PhysicalPosition::new(x, y));
}

fn spawn_mouse_hook_listener<R: Runtime>(app: AppHandle<R>) {
    let check_handle = app.clone();
    let event_handle = app.clone();

    let should_open = move |x: i32, y: i32| -> bool {
        let state = check_handle.state::<Mutex<AppState>>();
        if let Ok(guard) = state.lock() {
            if guard.paused {
                return false;
            }
        }

        let Ok(ctx) = get_selected_explorer_files(x, y) else {
            return false;
        };

        if !ctx.is_explorer_or_desktop || ctx.selected_files.is_empty() {
            return false;
        }

        let all_files = ctx.selected_files;
        let images = filter_convertible_images(&all_files);
        let (convert_actions, merge_actions) = available_category_actions(&all_files, &images);
        if convert_actions.is_empty() && merge_actions.is_empty() {
            return false;
        }

        if let Ok(mut guard) = state.lock() {
            guard.active_files = all_files;
            guard.active_images = images;
            guard.convert_actions = convert_actions;
            guard.merge_actions = merge_actions;
            guard.origin_pos = Some((x, y));
            guard.hover = Default::default();
        }

        true
    };

    let on_event = move |event: MouseWheelEvent| {
        handle_wheel_event(&event_handle, event);
    };

    if let Err(err) = start_mouse_hook(HookConfig::default(), should_open, on_event) {
        eprintln!("File Wheel hook failed to start: {err}");
    }
}

fn handle_wheel_event<R: Runtime>(app: &AppHandle<R>, event: MouseWheelEvent) {
    match event {
        MouseWheelEvent::Opened { x, y } => {
            let payload = {
                let state = app.state::<Mutex<AppState>>();
                let Ok(guard) = state.lock() else {
                    return;
                };

                let mut categories = Vec::new();
                if !guard.convert_actions.is_empty() {
                    categories.push(WheelCategoryGroupDto {
                        id: WheelCategory::Convert.id().to_string(),
                        label: WheelCategory::Convert.label().to_string(),
                        side: "left".to_string(),
                        items: guard
                            .convert_actions
                            .iter()
                            .copied()
                            .map(WheelTargetDto::from)
                            .collect(),
                    });
                }
                if !guard.merge_actions.is_empty() {
                    categories.push(WheelCategoryGroupDto {
                        id: WheelCategory::Merge.id().to_string(),
                        label: WheelCategory::Merge.label().to_string(),
                        side: "right".to_string(),
                        items: guard
                            .merge_actions
                            .iter()
                            .copied()
                            .map(WheelTargetDto::from)
                            .collect(),
                    });
                }

                WheelOpenPayload {
                    categories,
                    file_count: guard.active_files.len(),
                    file_label: format_selection_label(&guard.active_files),
                    deadzone_px: WHEEL_DEADZONE_LOGICAL_PX,
                    outer_ring_start_px: WHEEL_OUTER_RING_START_PX,
                    theme: guard.theme_mode.as_str().to_string(),
                }
            };

            if let Some(wheel) = app.get_webview_window("wheel") {
                let scale = wheel.scale_factor().unwrap_or(1.0);
                let phys_size = (WHEEL_WINDOW_LOGICAL_SIZE * scale).round() as i32;
                let win_x = x - phys_size / 2;
                let win_y = y - phys_size / 2;

                let _ = wheel.set_position(PhysicalPosition::new(win_x, win_y));
                let _ = wheel.set_ignore_cursor_events(true);
                let _ = wheel.emit("wheel:open", payload);
                let _ = wheel.show();
            }
        }
        MouseWheelEvent::Moved { x, y } => {
            let Some(wheel) = app.get_webview_window("wheel") else {
                return;
            };
            let scale = wheel.scale_factor().unwrap_or(1.0);

            let move_payload = {
                let state = app.state::<Mutex<AppState>>();
                let Ok(mut guard) = state.lock() else {
                    return;
                };
                let Some((ox, oy)) = guard.origin_pos else {
                    return;
                };

                let dx = (x - ox) as f64 / scale;
                let dy = (y - oy) as f64 / scale;
                let hover = resolve_two_ring_hover(
                    dx,
                    dy,
                    guard.convert_actions.len(),
                    guard.merge_actions.len(),
                );
                guard.hover = hover;

                WheelMovePayload {
                    dx,
                    dy,
                    active_category: hover.active_category.map(|c| c.id().to_string()),
                    hovered_sub_index: hover.hovered_sub_index,
                    in_deadzone: hover.active_category.is_none(),
                }
            };

            let _ = wheel.emit("wheel:move", move_payload);
        }
        MouseWheelEvent::Cancelled => {
            if let Ok(mut guard) = app.state::<Mutex<AppState>>().lock() {
                guard.clear_session();
            }
            if let Some(wheel) = app.get_webview_window("wheel") {
                let _ = wheel.emit("wheel:close", ());
                let _ = wheel.hide();
            }
        }
        MouseWheelEvent::Released { x, y } => {
            let scale = app
                .get_webview_window("wheel")
                .and_then(|w| w.scale_factor().ok())
                .unwrap_or(1.0);

            if let Some(wheel) = app.get_webview_window("wheel") {
                let _ = wheel.emit("wheel:close", ());
                let _ = wheel.hide();
            }

            let selection = {
                let state = app.state::<Mutex<AppState>>();
                let Ok(mut guard) = state.lock() else {
                    return;
                };

                let all_files = std::mem::take(&mut guard.active_files);
                let images = std::mem::take(&mut guard.active_images);
                let convert_actions = std::mem::take(&mut guard.convert_actions);
                let merge_actions = std::mem::take(&mut guard.merge_actions);
                let origin = guard.origin_pos.take();
                guard.hover = Default::default();

                let chosen_action = origin.and_then(|(ox, oy)| {
                    let dx = (x - ox) as f64 / scale;
                    let dy = (y - oy) as f64 / scale;
                    let hit =
                        resolve_two_ring_hover(dx, dy, convert_actions.len(), merge_actions.len());
                    let cat = hit.active_category?;
                    let sub_idx = hit.hovered_sub_index?;
                    let list = match cat {
                        WheelCategory::Convert => &convert_actions,
                        WheelCategory::Merge => &merge_actions,
                    };
                    list.get(sub_idx).copied()
                });

                chosen_action.map(|act| (all_files, images, act))
            };

            let Some((all_files, images, action)) = selection else {
                return;
            };

            let toast_handle = app.clone();
            thread::spawn(move || {
                let payload = execute_wheel_action(&all_files, &images, action);
                show_toast(&toast_handle, payload);
            });
        }
    }
}

fn execute_wheel_action(
    all_files: &[std::path::PathBuf],
    images: &[std::path::PathBuf],
    action: WheelAction,
) -> ToastPayload {
    match action {
        WheelAction::Convert(target) => {
            let results = convert_selected_files(images, target);
            let mut ok_paths = Vec::new();
            let mut errors = Vec::new();

            for res in results {
                match res {
                    Ok(path) => ok_paths.push(path),
                    Err(err) => errors.push(err.to_string()),
                }
            }

            if errors.is_empty() {
                let detail = if ok_paths.len() == 1 {
                    ok_paths[0]
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Saved successfully")
                        .to_string()
                } else {
                    format!("Saved {} files in the same folder", ok_paths.len())
                };
                ToastPayload {
                    kind: "success".to_string(),
                    title: format!("Converted to {}", target.label()),
                    detail,
                    theme: String::new(),
                }
            } else if !ok_paths.is_empty() {
                ToastPayload {
                    kind: "info".to_string(),
                    title: format!(
                        "Converted {}/{} files to {}",
                        ok_paths.len(),
                        ok_paths.len() + errors.len(),
                        target.label()
                    ),
                    detail: errors[0].clone(),
                    theme: String::new(),
                }
            } else {
                ToastPayload {
                    kind: "error".to_string(),
                    title: format!("Failed to convert to {}", target.label()),
                    detail: errors[0].clone(),
                    theme: String::new(),
                }
            }
        }
        WheelAction::MergePdf => match merge_selected_images_pdf(images) {
            Ok(out_path) => {
                let name = out_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("merged.pdf");
                let page_word = if images.len() == 1 { "page" } else { "pages" };
                ToastPayload {
                    kind: "success".to_string(),
                    title: format!("Merged into PDF ({} {page_word})", images.len()),
                    detail: name.to_string(),
                    theme: String::new(),
                }
            }
            Err(err) => ToastPayload {
                kind: "error".to_string(),
                title: "Failed to merge into PDF".to_string(),
                detail: err.to_string(),
                theme: String::new(),
            },
        },
        WheelAction::MergeZip => match merge_selected_files_zip(all_files) {
            Ok(out_path) => {
                let name = out_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("merged.zip");
                let file_word = if all_files.len() == 1 { "file" } else { "files" };
                ToastPayload {
                    kind: "success".to_string(),
                    title: format!("Created ZIP ({} {file_word})", all_files.len()),
                    detail: name.to_string(),
                    theme: String::new(),
                }
            }
            Err(err) => ToastPayload {
                kind: "error".to_string(),
                title: "Failed to create ZIP".to_string(),
                detail: err.to_string(),
                theme: String::new(),
            },
        },
    }
}

fn show_toast<R: Runtime>(app: &AppHandle<R>, mut payload: ToastPayload) {
    if let Some(state) = app.try_state::<Mutex<AppState>>() {
        if let Ok(guard) = state.lock() {
            payload.theme = guard.theme_mode.as_str().to_string();
        }
    }
    if payload.theme.is_empty() {
        payload.theme = ThemeMode::System.as_str().to_string();
    }

    if let Some(toast) = app.get_webview_window("toast") {
        position_toast_window(&toast);
        let _ = toast.set_ignore_cursor_events(true);
        let _ = toast.show();
        let _ = toast.emit("toast:show", payload);
    }
}
