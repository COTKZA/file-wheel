pub mod commands;
pub mod state;
pub mod tray;

use std::fs;
use std::sync::Mutex;
use std::thread;

use fw_converter::{
    convert_file_with_options, extract_zip_with_options, resize_file_with_options, ConvertOptions,
    ExtractMode,
};
use fw_win32::{
    acquire_single_instance, get_selected_explorer_files, move_to_recycle_bin, start_mouse_hook,
    HookConfig, MouseWheelEvent, SingleInstanceOutcome,
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Runtime};

use crate::commands::{
    available_category_slots, filter_convertible_images, filter_zip_archives,
    format_selection_label, merge_selected_files_zip, merge_selected_images_pdf, ToastPayload,
    WheelAction, WheelCategoryGroupDto, WheelMovePayload, WheelOpenPayload,
};
use crate::state::{
    clamp_wheel_to_work_area, resolve_radial_hover, AppState, OutputLocation, ThemeMode,
    UserSettings, CLAMPED_RELEASE_MOVE_THRESHOLD_PX, WHEEL_DEADZONE_LOGICAL_PX,
    WHEEL_EDGE_MARGIN_LOGICAL_PX, WHEEL_OUTER_RING_START_PX, WHEEL_WINDOW_LOGICAL_SIZE,
};

const TOAST_WINDOW_LOGICAL_WIDTH: f64 = 360.0;
const TOAST_WINDOW_LOGICAL_HEIGHT: f64 = 110.0;
const SETTINGS_CONFIG_FILE: &str = "settings.json";
const LEGACY_THEME_CONFIG_FILE: &str = "theme.txt";

/// Entry point for the File Wheel desktop application.
pub fn run() {
    let single_instance_guard = match acquire_single_instance() {
        Ok(SingleInstanceOutcome::AlreadyRunning) => return,
        Ok(SingleInstanceOutcome::Primary(guard)) => Some(guard),
        Err(err) => {
            eprintln!("File Wheel single-instance check failed: {err}");
            None
        }
    };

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
            commands::update_settings,
            commands::pick_output_folder,
            commands::open_output_folder,
            commands::set_launch_at_startup,
            commands::reset_settings,
            commands::close_settings,
            commands::drag_settings,
            commands::reveal_in_explorer,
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
        .setup(move |app| {
            let handle = app.handle().clone();
            let initial_settings = load_user_settings(&handle);
            let initial_hold_ms = initial_settings.hold_delay_ms;
            if let Ok(mut guard) = handle.state::<Mutex<AppState>>().lock() {
                guard.settings = initial_settings;
            }

            if let Some(mut guard) = single_instance_guard {
                let activate_handle = handle.clone();
                guard.spawn_activation_listener(move || {
                    open_settings_window(&activate_handle);
                });
                app.manage(guard);
            }

            tray::setup_tray(&handle)?;

            configure_overlay_windows(&handle);
            spawn_mouse_hook_listener(handle, initial_hold_ms);

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running File Wheel");
}

fn load_user_settings<R: Runtime>(app: &AppHandle<R>) -> UserSettings {
    let Ok(dir) = app.path().app_config_dir() else {
        return UserSettings::default();
    };
    let settings_path = dir.join(SETTINGS_CONFIG_FILE);
    if let Ok(raw) = fs::read_to_string(&settings_path) {
        if let Ok(parsed) = serde_json::from_str::<UserSettings>(&raw) {
            return parsed.sanitized();
        }
    }

    // One-time fallback migration from legacy `theme.txt`.
    let legacy_theme_path = dir.join(LEGACY_THEME_CONFIG_FILE);
    let mut defaults = UserSettings::default();
    if let Ok(raw_theme) = fs::read_to_string(legacy_theme_path) {
        defaults.theme = ThemeMode::from_str_lossy(&raw_theme);
    }
    defaults.sanitized()
}

/// Persist user settings to `<app_config_dir>/settings.json`.
pub fn save_user_settings<R: Runtime>(app: &AppHandle<R>, settings: &UserSettings) {
    if let Ok(dir) = app.path().app_config_dir() {
        let _ = fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_string_pretty(settings) {
            let _ = fs::write(dir.join(SETTINGS_CONFIG_FILE), json);
        }
    }
}

/// Persist the selected theme mode inside `settings.json` and broadcast it to all WebView windows.
pub fn save_theme_mode<R: Runtime>(app: &AppHandle<R>, mode: ThemeMode) {
    let snapshot = app
        .try_state::<Mutex<AppState>>()
        .and_then(|s| {
            s.lock().ok().map(|mut guard| {
                guard.settings.theme = mode;
                guard.settings.clone()
            })
        })
        .unwrap_or_else(|| UserSettings {
            theme: mode,
            ..UserSettings::default()
        });
    save_user_settings(app, &snapshot);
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

fn spawn_mouse_hook_listener<R: Runtime>(app: AppHandle<R>, initial_hold_ms: u64) {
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
        let zips = filter_zip_archives(&all_files);
        let slots = available_category_slots(&all_files, &images, &zips);
        if slots.is_empty() {
            return false;
        }

        if let Ok(mut guard) = state.lock() {
            guard.active_files = all_files;
            guard.active_images = images;
            guard.active_zips = zips;
            guard.category_slots = slots;
            guard.click_pos = Some((x, y));
            guard.origin_pos = Some((x, y));
            guard.origin_scale = 1.0;
            guard.was_clamped = false;
            guard.has_moved_since_open = false;
            guard.hover = Default::default();
        }

        true
    };

    let on_event = move |event: MouseWheelEvent| {
        handle_wheel_event(&event_handle, event);
    };

    let config = HookConfig {
        hold_threshold_ms: initial_hold_ms,
        ..HookConfig::default()
    };
    if let Err(err) = start_mouse_hook(config, should_open, on_event) {
        eprintln!("File Wheel hook failed to start: {err}");
    }
}

fn handle_wheel_event<R: Runtime>(app: &AppHandle<R>, event: MouseWheelEvent) {
    match event {
        MouseWheelEvent::Opened { x, y } => {
            let Some(wheel) = app.get_webview_window("wheel") else {
                return;
            };

            let monitor = wheel
                .monitor_from_point(x as f64, y as f64)
                .ok()
                .flatten()
                .or_else(|| wheel.primary_monitor().ok().flatten());
            let scale = monitor
                .as_ref()
                .map(|m| m.scale_factor())
                .filter(|s| *s > 0.0)
                .unwrap_or_else(|| wheel.scale_factor().unwrap_or(1.0));
            let phys_size = (WHEEL_WINDOW_LOGICAL_SIZE * scale).round() as i32;
            let margin_px = (WHEEL_EDGE_MARGIN_LOGICAL_PX * scale).round() as i32;

            let placement = if let Some(m) = monitor {
                let work = m.work_area();
                clamp_wheel_to_work_area(
                    x,
                    y,
                    phys_size,
                    work.position.x,
                    work.position.y,
                    work.size.width as i32,
                    work.size.height as i32,
                    margin_px,
                )
            } else {
                let half = phys_size / 2;
                crate::state::ClampedWheelPlacement {
                    window_x: x - half,
                    window_y: y - half,
                    center_x: x,
                    center_y: y,
                    was_clamped: false,
                }
            };

            let payload = {
                let state = app.state::<Mutex<AppState>>();
                let Ok(mut guard) = state.lock() else {
                    return;
                };

                guard.click_pos = Some((x, y));
                guard.origin_pos = Some((placement.center_x, placement.center_y));
                guard.origin_scale = scale;
                guard.was_clamped = placement.was_clamped;
                guard.has_moved_since_open = false;

                let categories: Vec<WheelCategoryGroupDto> = guard
                    .category_slots
                    .iter()
                    .map(WheelCategoryGroupDto::from)
                    .collect();

                WheelOpenPayload {
                    categories,
                    file_count: guard.active_files.len(),
                    file_label: format_selection_label(&guard.active_files),
                    deadzone_px: WHEEL_DEADZONE_LOGICAL_PX,
                    outer_ring_start_px: WHEEL_OUTER_RING_START_PX,
                    theme: guard.settings.theme.as_str().to_string(),
                }
            };

            let _ = wheel.set_position(PhysicalPosition::new(
                placement.window_x,
                placement.window_y,
            ));
            let _ = wheel.set_ignore_cursor_events(true);
            let _ = wheel.emit("wheel:open", payload);
            let _ = wheel.show();
        }
        MouseWheelEvent::Moved { x, y } => {
            let Some(wheel) = app.get_webview_window("wheel") else {
                return;
            };

            let move_payload = {
                let state = app.state::<Mutex<AppState>>();
                let Ok(mut guard) = state.lock() else {
                    return;
                };
                let Some((ox, oy)) = guard.origin_pos else {
                    return;
                };
                let scale = if guard.origin_scale > 0.0 {
                    guard.origin_scale
                } else {
                    1.0
                };

                if guard.was_clamped && !guard.has_moved_since_open {
                    if let Some((cx, cy)) = guard.click_pos {
                        let mdx = (x - cx) as f64 / scale;
                        let mdy = (y - cy) as f64 / scale;
                        if (mdx * mdx + mdy * mdy).sqrt() >= CLAMPED_RELEASE_MOVE_THRESHOLD_PX {
                            guard.has_moved_since_open = true;
                        }
                    } else {
                        guard.has_moved_since_open = true;
                    }
                }

                let dx = (x - ox) as f64 / scale;
                let dy = (y - oy) as f64 / scale;

                let hover = if guard.was_clamped && !guard.has_moved_since_open {
                    Default::default()
                } else {
                    resolve_radial_hover(dx, dy, &guard.category_slots, guard.hover)
                };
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
                let zips = std::mem::take(&mut guard.active_zips);
                let slots = std::mem::take(&mut guard.category_slots);
                let prev_hover = guard.hover;
                let settings = guard.settings.clone();
                let click_pos = guard.click_pos.take();
                let origin = guard.origin_pos.take();
                let scale = if guard.origin_scale > 0.0 {
                    guard.origin_scale
                } else {
                    1.0
                };
                let was_clamped = guard.was_clamped;
                let has_moved_since_open = guard.has_moved_since_open;
                guard.origin_scale = 1.0;
                guard.was_clamped = false;
                guard.has_moved_since_open = false;
                guard.hover = Default::default();

                let moved_enough = if was_clamped && !has_moved_since_open {
                    click_pos
                        .map(|(cx, cy)| {
                            let mdx = (x - cx) as f64 / scale;
                            let mdy = (y - cy) as f64 / scale;
                            (mdx * mdx + mdy * mdy).sqrt() >= CLAMPED_RELEASE_MOVE_THRESHOLD_PX
                        })
                        .unwrap_or(false)
                } else {
                    true
                };

                if !moved_enough {
                    None
                } else {
                    let chosen_action = origin.and_then(|(ox, oy)| {
                        let dx = (x - ox) as f64 / scale;
                        let dy = (y - oy) as f64 / scale;
                        let hit = resolve_radial_hover(dx, dy, &slots, prev_hover);
                        let cat = hit.active_category?;
                        let sub_idx = hit.hovered_sub_index?;
                        let slot = slots.iter().find(|s| s.category == cat)?;
                        slot.actions.get(sub_idx).copied()
                    });

                    chosen_action.map(|act| (all_files, images, zips, act, settings))
                }
            };

            let Some((all_files, images, zips, action, settings)) = selection else {
                return;
            };

            let toast_handle = app.clone();
            thread::spawn(move || {
                let payload = execute_wheel_action(
                    &toast_handle,
                    &all_files,
                    &images,
                    &zips,
                    action,
                    &settings,
                );
                show_toast(&toast_handle, payload);
            });
        }
    }
}

fn output_dir_for_source(
    _source: &std::path::Path,
    settings: &UserSettings,
) -> Option<std::path::PathBuf> {
    match settings.output_location {
        OutputLocation::SameFolder => None,
        OutputLocation::CustomFolder => {
            let dir = settings.output_custom_dir.trim();
            if dir.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(dir))
            }
        }
    }
}

fn dest_note_for_settings(settings: &UserSettings) -> String {
    match settings.output_location {
        OutputLocation::SameFolder => String::new(),
        OutputLocation::CustomFolder => {
            let dir = settings.output_custom_dir.trim();
            if dir.is_empty() {
                String::new()
            } else {
                let name = std::path::Path::new(dir)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(dir);
                format!("{name}\\")
            }
        }
    }
}

fn format_error_summary(errors: &[String]) -> String {
    match errors {
        [] => String::new(),
        [only] => only.clone(),
        [first, rest @ ..] => format!("{first} (+{} more failed)", rest.len()),
    }
}

fn short_file_name(path: &std::path::Path) -> &str {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("file")
}

fn show_working_toast<R: Runtime>(app: &AppHandle<R>, title: &str, detail: &str) {
    show_toast(
        app,
        ToastPayload {
            kind: "working".to_string(),
            title: title.to_string(),
            detail: detail.to_string(),
            theme: String::new(),
            reveal_path: None,
            persistent: true,
        },
    );
}

fn execute_wheel_action<R: Runtime>(
    app: &AppHandle<R>,
    all_files: &[std::path::PathBuf],
    images: &[std::path::PathBuf],
    zips: &[std::path::PathBuf],
    action: WheelAction,
    settings: &UserSettings,
) -> ToastPayload {
    let dest_note = dest_note_for_settings(settings);

    match action {
        WheelAction::Convert(target) => {
            let total = images.len();
            let mut ok_pairs: Vec<(std::path::PathBuf, std::path::PathBuf)> = Vec::new();
            let mut errors = Vec::new();

            for (idx, src) in images.iter().enumerate() {
                if total >= 2 {
                    show_working_toast(
                        app,
                        &format!("Converting to {}", target.label()),
                        &format!("Converting {} of {total}…", idx + 1),
                    );
                }
                let options = ConvertOptions {
                    quality: settings.output_quality,
                    output_dir: output_dir_for_source(src, settings),
                };
                match convert_file_with_options(src, target, &options) {
                    Ok(out_path) => ok_pairs.push((src.clone(), out_path)),
                    Err(err) => errors.push(format!("{}: {err}", short_file_name(src))),
                }
            }

            let mut recycle_warning: Option<String> = None;
            if settings.recycle_originals && !ok_pairs.is_empty() {
                let to_recycle: Vec<std::path::PathBuf> = ok_pairs
                    .iter()
                    .filter(|(src, out)| out.exists() && out != src)
                    .map(|(src, _)| src.clone())
                    .collect();
                if !to_recycle.is_empty() {
                    if let Err(err) = move_to_recycle_bin(&to_recycle) {
                        recycle_warning = Some(format!("Originals kept: {err}"));
                    }
                }
            }

            let ok_paths: Vec<&std::path::PathBuf> = ok_pairs.iter().map(|(_, out)| out).collect();
            if errors.is_empty() {
                let detail = if let Some(warn) = recycle_warning {
                    warn
                } else if ok_paths.len() == 1 {
                    let name = short_file_name(ok_paths[0]);
                    if dest_note.is_empty() {
                        name.to_string()
                    } else {
                        format!("{dest_note}{name}")
                    }
                } else if dest_note.is_empty() {
                    format!("Saved {} files in the same folder", ok_paths.len())
                } else {
                    format!("Saved {} files to {dest_note}", ok_paths.len())
                };
                ToastPayload {
                    kind: "success".to_string(),
                    title: format!("Converted to {}", target.label()),
                    detail,
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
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
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
                }
            } else {
                ToastPayload {
                    kind: "error".to_string(),
                    title: format!("Failed to convert to {}", target.label()),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                }
            }
        }
        WheelAction::Resize(preset) => {
            let total = images.len();
            let mut ok_paths: Vec<std::path::PathBuf> = Vec::new();
            let mut errors = Vec::new();

            for (idx, src) in images.iter().enumerate() {
                if total >= 2 {
                    show_working_toast(
                        app,
                        &format!("Resizing to {}", preset.label()),
                        &format!("Resizing {} of {total}…", idx + 1),
                    );
                }
                let options = ConvertOptions {
                    quality: settings.output_quality,
                    output_dir: output_dir_for_source(src, settings),
                };
                match resize_file_with_options(src, preset, &options) {
                    Ok(out_path) => ok_paths.push(out_path),
                    Err(err) => errors.push(format!("{}: {err}", short_file_name(src))),
                }
            }

            if errors.is_empty() {
                let detail = if ok_paths.len() == 1 {
                    let name = short_file_name(&ok_paths[0]);
                    if dest_note.is_empty() {
                        name.to_string()
                    } else {
                        format!("{dest_note}{name}")
                    }
                } else if dest_note.is_empty() {
                    format!("Saved {} files in the same folder", ok_paths.len())
                } else {
                    format!("Saved {} files to {dest_note}", ok_paths.len())
                };
                ToastPayload {
                    kind: "success".to_string(),
                    title: format!("Resized to {}", preset.label()),
                    detail,
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
                }
            } else if !ok_paths.is_empty() {
                ToastPayload {
                    kind: "info".to_string(),
                    title: format!(
                        "Resized {}/{} files to {}",
                        ok_paths.len(),
                        ok_paths.len() + errors.len(),
                        preset.label()
                    ),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
                }
            } else {
                ToastPayload {
                    kind: "error".to_string(),
                    title: format!("Failed to resize to {}", preset.label()),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                }
            }
        }
        WheelAction::MergePdf => {
            if images.len() >= 2 {
                show_working_toast(
                    app,
                    "Merging into PDF",
                    &format!("Combining {} images…", images.len()),
                );
            }
            let options = ConvertOptions {
                quality: settings.output_quality,
                output_dir: images
                    .first()
                    .and_then(|p| output_dir_for_source(p, settings)),
            };
            match merge_selected_images_pdf(images, &options) {
                Ok(out_path) => {
                    let name = short_file_name(&out_path);
                    let page_word = if images.len() == 1 { "page" } else { "pages" };
                    ToastPayload {
                        kind: "success".to_string(),
                        title: format!("Merged into PDF ({} {page_word})", images.len()),
                        detail: name.to_string(),
                        theme: String::new(),
                        reveal_path: Some(out_path.to_string_lossy().into_owned()),
                        persistent: false,
                    }
                }
                Err(err) => ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to merge into PDF".to_string(),
                    detail: err.to_string(),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                },
            }
        }
        WheelAction::MergeZip => {
            if all_files.len() >= 2 {
                show_working_toast(
                    app,
                    "Creating ZIP",
                    &format!("Packing {} files…", all_files.len()),
                );
            }
            let options = ConvertOptions {
                quality: settings.output_quality,
                output_dir: all_files
                    .first()
                    .and_then(|p| output_dir_for_source(p, settings)),
            };
            match merge_selected_files_zip(all_files, &options) {
                Ok(out_path) => {
                    let name = short_file_name(&out_path);
                    let file_word = if all_files.len() == 1 { "file" } else { "files" };
                    ToastPayload {
                        kind: "success".to_string(),
                        title: format!("Created ZIP ({} {file_word})", all_files.len()),
                        detail: name.to_string(),
                        theme: String::new(),
                        reveal_path: Some(out_path.to_string_lossy().into_owned()),
                        persistent: false,
                    }
                }
                Err(err) => ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to create ZIP".to_string(),
                    detail: err.to_string(),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                },
            }
        }
        WheelAction::ExtractToFolder | WheelAction::ExtractHere => {
            let mode = if matches!(action, WheelAction::ExtractToFolder) {
                ExtractMode::ToFolder
            } else {
                ExtractMode::Here
            };
            let total = zips.len();
            let mut total_files_extracted = 0usize;
            let mut last_dir: Option<std::path::PathBuf> = None;
            let mut ok_count = 0usize;
            let mut errors = Vec::new();

            for (idx, archive) in zips.iter().enumerate() {
                show_working_toast(
                    app,
                    "Extracting ZIP",
                    if total == 1 {
                        "Extracting archive…".to_string()
                    } else {
                        format!("Extracting {} of {total}…", idx + 1)
                    }
                    .as_str(),
                );
                let options = ConvertOptions {
                    quality: settings.output_quality,
                    output_dir: output_dir_for_source(archive, settings),
                };
                match extract_zip_with_options(archive, mode, &options) {
                    Ok(report) => {
                        ok_count += 1;
                        total_files_extracted += report.file_count;
                        last_dir = Some(report.output_dir);
                    }
                    Err(err) => errors.push(format!("{}: {err}", short_file_name(archive))),
                }
            }

            if errors.is_empty() {
                let file_word = if total_files_extracted == 1 {
                    "file"
                } else {
                    "files"
                };
                let title = if ok_count == 1 {
                    format!("Extracted {total_files_extracted} {file_word}")
                } else {
                    format!("Extracted {ok_count} archives ({total_files_extracted} {file_word})")
                };
                let detail = if ok_count == 1 {
                    last_dir
                        .as_ref()
                        .map(|d| short_file_name(d).to_string())
                        .unwrap_or_else(|| "Opened folder ready".to_string())
                } else {
                    format!("Saved {total_files_extracted} {file_word}")
                };
                ToastPayload {
                    kind: "success".to_string(),
                    title,
                    detail,
                    theme: String::new(),
                    reveal_path: last_dir.map(|d| d.to_string_lossy().into_owned()),
                    persistent: false,
                }
            } else if ok_count > 0 {
                ToastPayload {
                    kind: "info".to_string(),
                    title: format!("Extracted {ok_count}/{} archives", ok_count + errors.len()),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: last_dir.map(|d| d.to_string_lossy().into_owned()),
                    persistent: false,
                }
            } else {
                ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to extract ZIP".to_string(),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                }
            }
        }
    }
}

fn show_toast<R: Runtime>(app: &AppHandle<R>, mut payload: ToastPayload) {
    if let Some(state) = app.try_state::<Mutex<AppState>>() {
        if let Ok(guard) = state.lock() {
            payload.theme = guard.settings.theme.as_str().to_string();
        }
    }
    if payload.theme.is_empty() {
        payload.theme = ThemeMode::System.as_str().to_string();
    }

    if let Some(toast) = app.get_webview_window("toast") {
        position_toast_window(&toast);
        let _ = toast.set_ignore_cursor_events(payload.reveal_path.is_none());
        let _ = toast.show();
        let _ = toast.emit("toast:show", payload);
    }
}
