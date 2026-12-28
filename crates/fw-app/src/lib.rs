pub mod commands;
pub mod state;
pub mod tray;

use std::fs;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fw_converter::{
    convert_file_with_options, decode_image_for_clipboard, extract_archive_with_password,
    merge_pdfs_with_options, resize_file_with_options, rotate_image_with_options,
    rotate_pdf_with_options, sha256_batch_lines, split_pdf_with_options,
    strip_metadata_with_options, ConvertError, ConvertOptions, ExtractMode, RotateDirection,
};
use fw_win32::{
    acquire_single_instance, copy_image_to_clipboard, copy_text_to_clipboard,
    get_selected_explorer_files, move_to_recycle_bin, start_mouse_hook, HookConfig,
    MouseWheelEvent, SingleInstanceOutcome,
};
use rayon::prelude::*;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Runtime};
use tauri_plugin_updater::UpdaterExt;

use crate::commands::{
    available_category_slots, filter_convertible_images, filter_pdf_documents,
    filter_supported_archives, format_selection_label, has_any_directory,
    merge_selected_files_zip, merge_selected_images_pdf, ToastPayload, WheelAction,
    WheelCategoryGroupDto, WheelMovePayload, WheelOpenPayload,
};
use crate::state::{
    clamp_wheel_to_work_area, push_recent_item, resolve_radial_hover, sanitize_custom_dir,
    AppState, OutputLocation, PendingArchiveDialog, RecentItem, ThemeMode, UserSettings,
    CLAMPED_RELEASE_MOVE_THRESHOLD_PX, WHEEL_DEADZONE_LOGICAL_PX, WHEEL_EDGE_MARGIN_LOGICAL_PX,
    WHEEL_OUTER_RING_START_PX, WHEEL_WINDOW_LOGICAL_SIZE,
};

const TOAST_WINDOW_LOGICAL_WIDTH: f64 = 360.0;
const TOAST_WINDOW_LOGICAL_HEIGHT: f64 = 124.0;
const SETTINGS_CONFIG_FILE: &str = "settings.json";
const HISTORY_CONFIG_FILE: &str = "history.json";
const LEGACY_THEME_CONFIG_FILE: &str = "theme.txt";
const DAILY_UPDATE_INTERVAL_SECS: u64 = 86_400;
const WORKING_TOAST_THROTTLE_MS: u64 = 80;

static TOAST_VISIBLE: AtomicBool = AtomicBool::new(false);
static LAST_WORKING_TOAST_MS: AtomicU64 = AtomicU64::new(0);

/// Mark the Toast overlay as hidden so the next Toast re-positions and shows cleanly.
pub fn mark_toast_hidden() {
    TOAST_VISIBLE.store(false, Ordering::Release);
}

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
            commands::get_recent_history,
            commands::clear_recent_history,
            commands::open_settings_tab,
            commands::check_app_updates,
            commands::install_latest_update,
            commands::list_previous_versions,
            commands::rollback_to_version,
            commands::reset_settings,
            commands::close_settings,
            commands::drag_settings,
            commands::open_github_repo,
            commands::get_archive_dialog_state,
            commands::pick_archive_folder,
            commands::submit_compress_dialog,
            commands::submit_unlock_dialog,
            commands::close_archive_dialog,
            commands::drag_archive_dialog,
            commands::get_rename_dialog_state,
            commands::preview_rename_dialog,
            commands::submit_rename_dialog,
            commands::undo_last_rename,
            commands::close_rename_dialog,
            commands::drag_rename_dialog,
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
            ("archive", tauri::WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                if let Some(state) = window.app_handle().try_state::<Mutex<AppState>>() {
                    if let Ok(mut guard) = state.lock() {
                        guard.pending_archive_dialog = None;
                    }
                }
                let _ = window.hide();
            }
            ("rename", tauri::WindowEvent::CloseRequested { api, .. }) => {
                api.prevent_close();
                if let Some(state) = window.app_handle().try_state::<Mutex<AppState>>() {
                    if let Ok(mut guard) = state.lock() {
                        guard.pending_rename_inputs.clear();
                    }
                }
                let _ = window.hide();
            }
            _ => {}
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            let initial_settings = load_user_settings(&handle);
            let initial_history = load_recent_history(&handle);
            let initial_hold_ms = initial_settings.hold_delay_ms;
            if let Ok(mut guard) = handle.state::<Mutex<AppState>>().lock() {
                guard.settings = initial_settings;
                guard.recent_history = initial_history;
            }

            if let Some(mut guard) = single_instance_guard {
                let activate_handle = handle.clone();
                guard.spawn_activation_listener(move || {
                    open_settings_window(&activate_handle);
                });
                app.manage(guard);
            }

            tray::setup_tray(&handle)?;

            commands::cleanup_stale_rollback_files();
            configure_overlay_windows(&handle);
            spawn_auto_update_checker(handle.clone());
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

fn load_recent_history<R: Runtime>(app: &AppHandle<R>) -> Vec<RecentItem> {
    let Ok(dir) = app.path().app_config_dir() else {
        return Vec::new();
    };
    let path = dir.join(HISTORY_CONFIG_FILE);
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(mut items) = serde_json::from_str::<Vec<RecentItem>>(&raw) {
            items.truncate(crate::state::MAX_RECENT_ITEMS);
            return items;
        }
    }
    Vec::new()
}

/// Persist the recent activity list to `<app_config_dir>/history.json`.
pub fn save_recent_history<R: Runtime>(app: &AppHandle<R>, items: &[RecentItem]) {
    if let Ok(dir) = app.path().app_config_dir() {
        let _ = fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_string_pretty(items) {
            let _ = fs::write(dir.join(HISTORY_CONFIG_FILE), json);
        }
    }
}

pub(crate) fn record_recent_from_toast<R: Runtime>(app: &AppHandle<R>, payload: &ToastPayload) {
    let Some(ref path) = payload.reveal_path else {
        return;
    };
    if payload.kind == "error" || payload.kind == "working" || payload.action.is_some() {
        return;
    }
    let timestamp_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let item = RecentItem {
        title: payload.title.clone(),
        detail: payload.detail.clone(),
        path: path.clone(),
        timestamp_epoch,
    };
    let updated = app.try_state::<Mutex<AppState>>().and_then(|state| {
        state.lock().ok().map(|mut guard| {
            push_recent_item(&mut guard.recent_history, item);
            guard.recent_history.clone()
        })
    });
    if let Some(list) = updated {
        save_recent_history(app, &list);
        let _ = app.emit("history:changed", list);
    }
}

fn spawn_auto_update_checker<R: Runtime>(app: AppHandle<R>) {
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(15));
        tauri::async_runtime::spawn(async move {
            let should_check = app
                .try_state::<Mutex<AppState>>()
                .and_then(|state| {
                    state.lock().ok().map(|guard| {
                        let now = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        guard.settings.auto_check_updates
                            && now.saturating_sub(guard.settings.last_update_check_epoch)
                                >= DAILY_UPDATE_INTERVAL_SECS
                    })
                })
                .unwrap_or(false);
            if !should_check {
                return;
            }

            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let updated = app.try_state::<Mutex<AppState>>().and_then(|state| {
                state.lock().ok().map(|mut guard| {
                    guard.settings.last_update_check_epoch = now;
                    guard.settings.clone()
                })
            });
            if let Some(s) = updated {
                save_user_settings(&app, &s);
            }

            let Ok(updater) = app.updater() else {
                return;
            };
            if let Ok(Some(update)) = updater.check().await {
                show_toast(
                    &app,
                    ToastPayload {
                        kind: "info".to_string(),
                        title: "Update available".to_string(),
                        detail: format!("File Wheel v{} — Click to install", update.version),
                        theme: String::new(),
                        reveal_path: None,
                        persistent: false,
                        action: Some("open_updates".to_string()),
            undoable: false,
                    },
                );
            }
        });
    });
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

/// Center, show, and focus the **Compress / Unlock** archive dialog window.
pub(crate) fn open_archive_dialog_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(win) = app.get_webview_window("archive") {
        let is_unlock = app
            .try_state::<Mutex<AppState>>()
            .and_then(|s| {
                s.lock()
                    .ok()
                    .map(|g| matches!(g.pending_archive_dialog, Some(PendingArchiveDialog::Unlock { .. })))
            })
            .unwrap_or(false);
        let height = if is_unlock { 376.0 } else { 548.0 };
        let _ = win.set_size(tauri::LogicalSize::new(440.0, height));
        let _ = win.center();
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        let _ = win.emit("archive:open", ());
    }
}

/// Center, show, and focus the **Batch Rename** dialog window.
pub(crate) fn open_rename_dialog_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(win) = app.get_webview_window("rename") {
        let _ = win.center();
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
        let _ = win.emit("rename:open", ());
    }
}

fn configure_overlay_windows<R: Runtime>(app: &AppHandle<R>) {
    if let Some(wheel) = app.get_webview_window("wheel") {
        let _ = wheel.set_ignore_cursor_events(true);
        let _ = wheel.hide();
    }

    if let Some(toast) = app.get_webview_window("toast") {
        let _ = toast.set_ignore_cursor_events(true);
        position_toast_window(&toast, None);
        let _ = toast.hide();
    }

    if let Some(settings) = app.get_webview_window("settings") {
        let _ = settings.hide();
    }

    if let Some(archive) = app.get_webview_window("archive") {
        let _ = archive.hide();
    }

    if let Some(rename) = app.get_webview_window("rename") {
        let _ = rename.hide();
    }
}

fn position_toast_window<R: Runtime>(
    toast: &tauri::WebviewWindow<R>,
    anchor_point: Option<(i32, i32)>,
) {
    let monitor = anchor_point
        .and_then(|(px, py)| toast.monitor_from_point(px as f64, py as f64).ok().flatten())
        .or_else(|| toast.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };

    let scale = monitor.scale_factor();
    let work = monitor.work_area();

    let toast_w = (TOAST_WINDOW_LOGICAL_WIDTH * scale).round() as i32;
    let toast_h = (TOAST_WINDOW_LOGICAL_HEIGHT * scale).round() as i32;
    let margin_right = (20.0 * scale).round() as i32;
    let margin_bottom = (16.0 * scale).round() as i32;

    let x = work.position.x + work.size.width as i32 - toast_w - margin_right;
    let y = work.position.y + work.size.height as i32 - toast_h - margin_bottom;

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
        let archives = filter_supported_archives(&all_files);
        let pdfs = filter_pdf_documents(&all_files);
        let has_dirs = has_any_directory(&all_files);
        let slots = available_category_slots(&all_files, &images, &archives, &pdfs);
        if slots.is_empty() {
            return false;
        }

        if let Ok(mut guard) = state.lock() {
            guard.active_files = all_files;
            guard.active_images = images;
            guard.active_archives = archives;
            guard.active_pdfs = pdfs;
            guard.has_dirs = has_dirs;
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
                guard.last_wheel_point = Some((x, y));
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
                let archives = std::mem::take(&mut guard.active_archives);
                let pdfs = std::mem::take(&mut guard.active_pdfs);
                let has_dirs = std::mem::take(&mut guard.has_dirs);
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

                    chosen_action.map(|act| (all_files, images, archives, pdfs, has_dirs, act, settings))
                }
            };

            let Some((all_files, images, archives, pdfs, has_dirs, action, settings)) = selection else {
                return;
            };

            let toast_handle = app.clone();
            thread::spawn(move || {
                if let Some(payload) = execute_wheel_action(
                    &toast_handle,
                    &all_files,
                    &images,
                    &archives,
                    &pdfs,
                    has_dirs,
                    action,
                    &settings,
                ) {
                    record_recent_from_toast(&toast_handle, &payload);
                    show_toast(&toast_handle, payload);
                }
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

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub(crate) fn show_working_toast<R: Runtime>(app: &AppHandle<R>, title: &str, detail: &str) {
    show_working_toast_throttled(app, title, detail, true);
}

fn show_working_toast_throttled<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
    detail: &str,
    force: bool,
) {
    let now = now_epoch_ms();
    if !force {
        let last = LAST_WORKING_TOAST_MS.load(Ordering::Relaxed);
        if now.saturating_sub(last) < WORKING_TOAST_THROTTLE_MS {
            return;
        }
    }
    LAST_WORKING_TOAST_MS.store(now, Ordering::Relaxed);

    show_toast(
        app,
        ToastPayload {
            kind: "working".to_string(),
            title: title.to_string(),
            detail: detail.to_string(),
            theme: String::new(),
            reveal_path: None,
            persistent: true,
            action: None,
            undoable: false,
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn execute_wheel_action<R: Runtime>(
    app: &AppHandle<R>,
    all_files: &[std::path::PathBuf],
    images: &[std::path::PathBuf],
    archives: &[std::path::PathBuf],
    pdfs: &[std::path::PathBuf],
    has_dirs: bool,
    action: WheelAction,
    settings: &UserSettings,
) -> Option<ToastPayload> {
    let dest_note = dest_note_for_settings(settings);

    let payload = match action {
        WheelAction::Convert(target) => {
            let total = images.len();
            if total >= 2 {
                show_working_toast(
                    app,
                    &format!("Converting to {}", target.label()),
                    &format!("Converting 0 of {total}…"),
                );
            }
            let done_counter = AtomicUsize::new(0);
            let results: Vec<_> = images
                .par_iter()
                .map(|src| {
                    let options = ConvertOptions {
                        quality: settings.output_quality,
                        output_dir: output_dir_for_source(src, settings),
                    };
                    let res = convert_file_with_options(src, target, &options)
                        .map(|out| (src.clone(), out))
                        .map_err(|err| format!("{}: {err}", short_file_name(src)));
                    if total >= 2 {
                        let done = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                        show_working_toast_throttled(
                            app,
                            &format!("Converting to {}", target.label()),
                            &format!("Converted {done} of {total}…"),
                            done == total,
                        );
                    }
                    res
                })
                .collect();

            let mut ok_pairs = Vec::new();
            let mut errors = Vec::new();
            for r in results {
                match r {
                    Ok(pair) => ok_pairs.push(pair),
                    Err(e) => errors.push(e),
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
                    action: None,
            undoable: false,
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
                    action: None,
            undoable: false,
                }
            } else {
                ToastPayload {
                    kind: "error".to_string(),
                    title: format!("Failed to convert to {}", target.label()),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
            undoable: false,
                }
            }
        }
        WheelAction::Resize(preset) => {
            let total = images.len();
            if total >= 2 {
                show_working_toast(
                    app,
                    &format!("Resizing to {}", preset.label()),
                    &format!("Resizing 0 of {total}…"),
                );
            }
            let done_counter = AtomicUsize::new(0);
            let results: Vec<_> = images
                .par_iter()
                .map(|src| {
                    let options = ConvertOptions {
                        quality: settings.output_quality,
                        output_dir: output_dir_for_source(src, settings),
                    };
                    let res = resize_file_with_options(src, preset, &options)
                        .map_err(|err| format!("{}: {err}", short_file_name(src)));
                    if total >= 2 {
                        let done = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                        show_working_toast_throttled(
                            app,
                            &format!("Resizing to {}", preset.label()),
                            &format!("Resized {done} of {total}…"),
                            done == total,
                        );
                    }
                    res
                })
                .collect();

            let mut ok_paths = Vec::new();
            let mut errors = Vec::new();
            for r in results {
                match r {
                    Ok(p) => ok_paths.push(p),
                    Err(e) => errors.push(e),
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
                    action: None,
            undoable: false,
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
                    action: None,
            undoable: false,
                }
            } else {
                ToastPayload {
                    kind: "error".to_string(),
                    title: format!("Failed to resize to {}", preset.label()),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
            undoable: false,
                }
            }
        }
        WheelAction::StripExif => {
            let total = images.len();
            if total >= 2 {
                show_working_toast(app, "Stripping EXIF", &format!("Cleaning 0 of {total}…"));
            }
            let done_counter = AtomicUsize::new(0);
            let results: Vec<_> = images
                .par_iter()
                .map(|src| {
                    let options = ConvertOptions {
                        quality: settings.output_quality,
                        output_dir: output_dir_for_source(src, settings),
                    };
                    let res = strip_metadata_with_options(src, &options)
                        .map_err(|err| format!("{}: {err}", short_file_name(src)));
                    if total >= 2 {
                        let done = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                        show_working_toast_throttled(
                            app,
                            "Stripping EXIF",
                            &format!("Cleaned {done} of {total}…"),
                            done == total,
                        );
                    }
                    res
                })
                .collect();

            let mut ok_paths = Vec::new();
            let mut errors = Vec::new();
            for r in results {
                match r {
                    Ok(p) => ok_paths.push(p),
                    Err(e) => errors.push(e),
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
                    format!("Cleaned {} files in the same folder", ok_paths.len())
                } else {
                    format!("Cleaned {} files to {dest_note}", ok_paths.len())
                };
                ToastPayload {
                    kind: "success".to_string(),
                    title: "Stripped EXIF metadata".to_string(),
                    detail,
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
            undoable: false,
                }
            } else if !ok_paths.is_empty() {
                ToastPayload {
                    kind: "info".to_string(),
                    title: format!("Cleaned {}/{} files", ok_paths.len(), ok_paths.len() + errors.len()),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
            undoable: false,
                }
            } else {
                ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to strip EXIF".to_string(),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
            undoable: false,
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
                        action: None,
            undoable: false,
                    }
                }
                Err(err) => ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to merge into PDF".to_string(),
                    detail: err.to_string(),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
            undoable: false,
                },
            }
        }
        WheelAction::MergePdfs => {
            show_working_toast(
                app,
                "Merging PDFs",
                &format!("Combining {} PDF files…", pdfs.len()),
            );
            let options = ConvertOptions {
                quality: settings.output_quality,
                output_dir: pdfs
                    .first()
                    .and_then(|p| output_dir_for_source(p, settings)),
            };
            match merge_pdfs_with_options(pdfs, &options) {
                Ok(out_path) => ToastPayload {
                    kind: "success".to_string(),
                    title: format!("Merged {} PDFs", pdfs.len()),
                    detail: short_file_name(&out_path).to_string(),
                    theme: String::new(),
                    reveal_path: Some(out_path.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
            undoable: false,
                },
                Err(err) => ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to merge PDFs".to_string(),
                    detail: err.to_string(),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
            undoable: false,
                },
            }
        }
        WheelAction::SplitPdf => {
            let total = pdfs.len();
            show_working_toast(
                app,
                "Splitting PDF",
                if total == 1 {
                    "Splitting pages…".to_string()
                } else {
                    format!("Splitting 0 of {total}…")
                }
                .as_str(),
            );
            let done_counter = AtomicUsize::new(0);
            let results: Vec<_> = pdfs
                .par_iter()
                .map(|pdf_path| {
                    let options = ConvertOptions {
                        quality: settings.output_quality,
                        output_dir: output_dir_for_source(pdf_path, settings),
                    };
                    let res = split_pdf_with_options(pdf_path, &options)
                        .map_err(|err| format!("{}: {err}", short_file_name(pdf_path)));
                    if total >= 2 {
                        let done = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                        show_working_toast_throttled(
                            app,
                            "Splitting PDF",
                            &format!("Split {done} of {total}…"),
                            done == total,
                        );
                    }
                    res
                })
                .collect();

            let mut total_pages = 0usize;
            let mut last_dir: Option<std::path::PathBuf> = None;
            let mut ok_count = 0usize;
            let mut errors = Vec::new();
            for r in results {
                match r {
                    Ok(report) => {
                        ok_count += 1;
                        total_pages += report.page_count;
                        last_dir = Some(report.output_dir);
                    }
                    Err(e) => errors.push(e),
                }
            }

            if errors.is_empty() {
                let page_word = if total_pages == 1 { "page" } else { "pages" };
                let detail = if ok_count == 1 {
                    last_dir
                        .as_ref()
                        .map(|d| short_file_name(d).to_string())
                        .unwrap_or_else(|| "Folder ready".to_string())
                } else {
                    format!("Split {ok_count} PDFs ({total_pages} {page_word})")
                };
                ToastPayload {
                    kind: "success".to_string(),
                    title: format!("Split into {total_pages} {page_word}"),
                    detail,
                    theme: String::new(),
                    reveal_path: last_dir.map(|d| d.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
            undoable: false,
                }
            } else if ok_count > 0 {
                ToastPayload {
                    kind: "info".to_string(),
                    title: format!("Split {ok_count}/{} PDFs", ok_count + errors.len()),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: last_dir.map(|d| d.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
            undoable: false,
                }
            } else {
                ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to split PDF".to_string(),
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
            undoable: false,
                }
            }
        }
        WheelAction::MergeZip => {
            if has_dirs || all_files.len() >= 2 {
                show_working_toast(
                    app,
                    "Creating ZIP",
                    if has_dirs && all_files.len() == 1 {
                        "Packing folder…".to_string()
                    } else {
                        format!("Packing {} items…", all_files.len())
                    }
                    .as_str(),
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
                    let title = if has_dirs && all_files.len() == 1 {
                        "Created ZIP (folder)".to_string()
                    } else if has_dirs {
                        format!("Created ZIP ({} items)", all_files.len())
                    } else {
                        let file_word = if all_files.len() == 1 { "file" } else { "files" };
                        format!("Created ZIP ({} {file_word})", all_files.len())
                    };
                    ToastPayload {
                        kind: "success".to_string(),
                        title,
                        detail: name.to_string(),
                        theme: String::new(),
                        reveal_path: Some(out_path.to_string_lossy().into_owned()),
                        persistent: false,
                        action: None,
            undoable: false,
                    }
                }
                Err(err) => ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to create ZIP".to_string(),
                    detail: err.to_string(),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
            undoable: false,
                },
            }
        }
        WheelAction::CompressDialog => {
            let first = all_files.first()?;
            let default_dir = output_dir_for_source(first, settings)
                .or_else(|| first.parent().map(|p| p.to_path_buf()))
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            let default_name = if all_files.len() == 1 {
                if first.is_dir() {
                    first
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("archive")
                        .to_string()
                } else {
                    first
                        .file_stem()
                        .and_then(|n| n.to_str())
                        .unwrap_or("archive")
                        .to_string()
                }
            } else {
                let base = if first.is_dir() {
                    first.file_name().and_then(|n| n.to_str())
                } else {
                    first.file_stem().and_then(|n| n.to_str())
                }
                .unwrap_or("archive");
                format!("{base}_archive")
            };
            let selection_summary = if all_files.len() == 1 {
                let name = short_file_name(first);
                if first.is_dir() {
                    format!("{name} (folder)")
                } else {
                    name.to_string()
                }
            } else {
                format!("{} items selected", all_files.len())
            };

            if let Some(state) = app.try_state::<Mutex<AppState>>() {
                if let Ok(mut guard) = state.lock() {
                    guard.pending_archive_dialog = Some(PendingArchiveDialog::Compress {
                        inputs: all_files.to_vec(),
                        default_dir,
                        default_name,
                        selection_summary,
                    });
                }
            }
            open_archive_dialog_window(app);
            return None;
        }
        WheelAction::RotateImage90 => {
            let total = images.len();
            if total >= 2 {
                show_working_toast(app, "Rotating images", &format!("Rotating 0 of {total}…"));
            }
            let done_counter = AtomicUsize::new(0);
            let results: Vec<_> = images
                .par_iter()
                .map(|src| {
                    let options = ConvertOptions {
                        quality: settings.output_quality,
                        output_dir: output_dir_for_source(src, settings),
                    };
                    let res = rotate_image_with_options(src, RotateDirection::Cw90, &options)
                        .map_err(|err| format!("{}: {err}", short_file_name(src)));
                    if total >= 2 {
                        let done = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                        show_working_toast_throttled(
                            app,
                            "Rotating images",
                            &format!("Rotated {done} of {total}…"),
                            done == total,
                        );
                    }
                    res
                })
                .collect();

            let mut ok_paths = Vec::new();
            let mut errors = Vec::new();
            for r in results {
                match r {
                    Ok(p) => ok_paths.push(p),
                    Err(e) => errors.push(e),
                }
            }

            if errors.is_empty() {
                ToastPayload {
                    kind: "success".to_string(),
                    title: "Rotated 90° CW".to_string(),
                    detail: if ok_paths.len() == 1 {
                        short_file_name(&ok_paths[0]).to_string()
                    } else {
                        format!("Saved {} rotated files", ok_paths.len())
                    },
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
                    undoable: false,
                }
            } else {
                ToastPayload {
                    kind: if ok_paths.is_empty() { "error" } else { "info" }.to_string(),
                    title: if ok_paths.is_empty() {
                        "Failed to rotate images".to_string()
                    } else {
                        format!("Rotated {}/{} images", ok_paths.len(), ok_paths.len() + errors.len())
                    },
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
                    undoable: false,
                }
            }
        }
        WheelAction::RotatePdf90 => {
            let total = pdfs.len();
            if total >= 2 {
                show_working_toast(app, "Rotating PDFs", &format!("Rotating 0 of {total}…"));
            }
            let done_counter = AtomicUsize::new(0);
            let results: Vec<_> = pdfs
                .par_iter()
                .map(|src| {
                    let options = ConvertOptions {
                        quality: settings.output_quality,
                        output_dir: output_dir_for_source(src, settings),
                    };
                    let res = rotate_pdf_with_options(src, 90, &options)
                        .map_err(|err| format!("{}: {err}", short_file_name(src)));
                    if total >= 2 {
                        let done = done_counter.fetch_add(1, Ordering::Relaxed) + 1;
                        show_working_toast_throttled(
                            app,
                            "Rotating PDFs",
                            &format!("Rotated {done} of {total}…"),
                            done == total,
                        );
                    }
                    res
                })
                .collect();

            let mut ok_paths = Vec::new();
            let mut errors = Vec::new();
            for r in results {
                match r {
                    Ok(p) => ok_paths.push(p),
                    Err(e) => errors.push(e),
                }
            }

            if errors.is_empty() {
                ToastPayload {
                    kind: "success".to_string(),
                    title: "Rotated PDF 90° CW".to_string(),
                    detail: if ok_paths.len() == 1 {
                        short_file_name(&ok_paths[0]).to_string()
                    } else {
                        format!("Saved {} rotated PDFs", ok_paths.len())
                    },
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
                    undoable: false,
                }
            } else {
                ToastPayload {
                    kind: if ok_paths.is_empty() { "error" } else { "info" }.to_string(),
                    title: if ok_paths.is_empty() {
                        "Failed to rotate PDF".to_string()
                    } else {
                        format!("Rotated {}/{} PDFs", ok_paths.len(), ok_paths.len() + errors.len())
                    },
                    detail: format_error_summary(&errors),
                    theme: String::new(),
                    reveal_path: ok_paths.first().map(|p| p.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
                    undoable: false,
                }
            }
        }
        WheelAction::CopyImage => {
            let first = images.first()?;
            match decode_image_for_clipboard(first).and_then(|(w, h, rgba, png)| {
                copy_image_to_clipboard(w, h, &rgba, &png)
                    .map_err(|e| ConvertError::Encode(e.to_string()))
            }) {
                Ok(()) => ToastPayload {
                    kind: "success".to_string(),
                    title: "Copied image".to_string(),
                    detail: short_file_name(first).to_string(),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
                    undoable: false,
                },
                Err(err) => ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to copy image".to_string(),
                    detail: err.to_string(),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
                    undoable: false,
                },
            }
        }
        WheelAction::CopyPath => {
            let lines: Vec<String> = all_files
                .iter()
                .map(|p| sanitize_custom_dir(&p.to_string_lossy()))
                .collect();
            let text = lines.join("\r\n");
            match copy_text_to_clipboard(&text) {
                Ok(()) => ToastPayload {
                    kind: "success".to_string(),
                    title: if lines.len() == 1 {
                        "Copied path".to_string()
                    } else {
                        format!("Copied {} paths", lines.len())
                    },
                    detail: if lines.len() == 1 {
                        short_file_name(&all_files[0]).to_string()
                    } else {
                        "Ready to paste (Ctrl+V)".to_string()
                    },
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
                    undoable: false,
                },
                Err(err) => ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to copy path".to_string(),
                    detail: err.to_string(),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
                    undoable: false,
                },
            }
        }
        WheelAction::CopySha256 => {
            let files_only: Vec<std::path::PathBuf> =
                all_files.iter().filter(|p| p.is_file()).cloned().collect();
            let total_size: u64 = files_only
                .iter()
                .filter_map(|p| std::fs::metadata(p).ok().map(|m| m.len()))
                .sum();
            if files_only.len() >= 2 || total_size > 50 * 1024 * 1024 {
                show_working_toast(app, "Computing SHA-256", "Hashing files…");
            }
            match sha256_batch_lines(&files_only) {
                Ok(pairs) => {
                    let text = if pairs.len() == 1 {
                        pairs[0].0.clone()
                    } else {
                        pairs
                            .iter()
                            .map(|(hex, name)| format!("{hex}  {name}"))
                            .collect::<Vec<_>>()
                            .join("\r\n")
                    };
                    match copy_text_to_clipboard(&text) {
                        Ok(()) => ToastPayload {
                            kind: "success".to_string(),
                            title: "Copied SHA-256".to_string(),
                            detail: if pairs.len() == 1 {
                                format!("{}…", &pairs[0].0[..12.min(pairs[0].0.len())])
                            } else {
                                format!("{} file hashes copied", pairs.len())
                            },
                            theme: String::new(),
                            reveal_path: None,
                            persistent: false,
                            action: None,
                            undoable: false,
                        },
                        Err(err) => ToastPayload {
                            kind: "error".to_string(),
                            title: "Failed to copy SHA-256".to_string(),
                            detail: err.to_string(),
                            theme: String::new(),
                            reveal_path: None,
                            persistent: false,
                            action: None,
                            undoable: false,
                        },
                    }
                }
                Err(err) => ToastPayload {
                    kind: "error".to_string(),
                    title: "Failed to compute SHA-256".to_string(),
                    detail: err.to_string(),
                    theme: String::new(),
                    reveal_path: None,
                    persistent: false,
                    action: None,
                    undoable: false,
                },
            }
        }
        WheelAction::BatchRenameDialog => {
            if let Some(state) = app.try_state::<Mutex<AppState>>() {
                if let Ok(mut guard) = state.lock() {
                    guard.pending_rename_inputs = all_files.to_vec();
                }
            }
            open_rename_dialog_window(app);
            return None;
        }
        WheelAction::ExtractToFolder | WheelAction::ExtractHere => {
            let mode = if matches!(action, WheelAction::ExtractToFolder) {
                ExtractMode::ToFolder
            } else {
                ExtractMode::Here
            };
            let override_dir = archives
                .first()
                .and_then(|p| output_dir_for_source(p, settings));
            return run_extract_batch(app, archives, mode, override_dir, settings);
        }
        WheelAction::ExtractTo => {
            let initial_dir = archives
                .first()
                .and_then(|p| output_dir_for_source(p, settings).or_else(|| p.parent().map(|d| d.to_path_buf())));
            let picked = {
                use tauri_plugin_dialog::DialogExt;
                let mut dialog = app.dialog().file().set_title("Extract archive to…");
                if let Some(ref dir) = initial_dir {
                    if dir.is_dir() {
                        dialog = dialog.set_directory(dir);
                    }
                }
                dialog
                    .blocking_pick_folder()
                    .and_then(|fp| fp.into_path().ok())
            };
            let dest_dir = picked?;
            let clean_dest = std::path::PathBuf::from(sanitize_custom_dir(&dest_dir.to_string_lossy()));
            return run_extract_batch(app, archives, ExtractMode::Here, Some(clean_dest), settings);
        }
    };
    Some(payload)
}

/// Extract a list of supported archives sequentially so any password-protected archive cleanly
/// pauses the batch and opens the **Unlock Archive** dialog with its remaining queue intact.
pub(crate) fn run_extract_batch<R: Runtime>(
    app: &AppHandle<R>,
    archives: &[std::path::PathBuf],
    mode: ExtractMode,
    override_output_dir: Option<std::path::PathBuf>,
    settings: &UserSettings,
) -> Option<ToastPayload> {
    let total = archives.len();
    if total == 0 {
        return None;
    }

    show_working_toast(
        app,
        "Extracting archive",
        if total == 1 {
            "Extracting archive…"
        } else {
            "Extracting 1 of…"
        },
    );

    let mut total_files_extracted = 0usize;
    let mut last_dir: Option<std::path::PathBuf> = None;
    let mut ok_count = 0usize;
    let mut errors = Vec::new();

    for (idx, archive) in archives.iter().enumerate() {
        if total >= 2 {
            show_working_toast_throttled(
                app,
                "Extracting archives",
                &format!("Extracting {} of {total}…", idx + 1),
                true,
            );
        }
        let options = ConvertOptions {
            quality: settings.output_quality,
            output_dir: override_output_dir
                .clone()
                .or_else(|| output_dir_for_source(archive, settings)),
        };

        match extract_archive_with_password(archive, mode, &options, None) {
            Ok(report) => {
                ok_count += 1;
                total_files_extracted += report.file_count;
                last_dir = Some(report.output_dir);
            }
            Err(ConvertError::PasswordRequired) => {
                commands::hide_toast(app.clone());
                let dest_display = match (&options.output_dir, mode) {
                    (Some(dir), ExtractMode::Here) => dir.to_string_lossy().into_owned(),
                    (Some(dir), ExtractMode::ToFolder) => {
                        let stem = archive
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("extracted");
                        dir.join(stem).to_string_lossy().into_owned()
                    }
                    (None, ExtractMode::Here) => archive
                        .parent()
                        .unwrap_or_else(|| std::path::Path::new("."))
                        .to_string_lossy()
                        .into_owned(),
                    (None, ExtractMode::ToFolder) => {
                        let stem = archive
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("extracted");
                        archive
                            .parent()
                            .unwrap_or_else(|| std::path::Path::new("."))
                            .join(stem)
                            .to_string_lossy()
                            .into_owned()
                    }
                };
                let remaining = archives[idx + 1..].to_vec();
                if let Some(state) = app.try_state::<Mutex<AppState>>() {
                    if let Ok(mut guard) = state.lock() {
                        guard.pending_archive_dialog = Some(PendingArchiveDialog::Unlock {
                            archive: archive.clone(),
                            mode,
                            output_dir: options.output_dir.clone(),
                            dest_display,
                            remaining_archives: remaining,
                        });
                    }
                }
                open_archive_dialog_window(app);
                return None;
            }
            Err(err) => {
                errors.push(format!("{}: {err}", short_file_name(archive)));
            }
        }
    }

    let payload = if errors.is_empty() {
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
            action: None,
            undoable: false,
        }
    } else if ok_count > 0 {
        ToastPayload {
            kind: "info".to_string(),
            title: format!("Extracted {ok_count}/{} archives", ok_count + errors.len()),
            detail: format_error_summary(&errors),
            theme: String::new(),
            reveal_path: last_dir.map(|d| d.to_string_lossy().into_owned()),
            persistent: false,
            action: None,
            undoable: false,
        }
    } else {
        ToastPayload {
            kind: "error".to_string(),
            title: "Failed to extract archive".to_string(),
            detail: format_error_summary(&errors),
            theme: String::new(),
            reveal_path: None,
            persistent: false,
            action: None,
            undoable: false,
        }
    };
    Some(payload)
}

pub(crate) fn show_toast<R: Runtime>(app: &AppHandle<R>, mut payload: ToastPayload) {
    let mut last_wheel_point = None;
    if let Some(state) = app.try_state::<Mutex<AppState>>() {
        if let Ok(guard) = state.lock() {
            payload.theme = guard.settings.theme.as_str().to_string();
            last_wheel_point = guard.last_wheel_point;
        }
    }
    if payload.theme.is_empty() {
        payload.theme = ThemeMode::System.as_str().to_string();
    }

    if let Some(toast) = app.get_webview_window("toast") {
        let interactive = !payload.persistent
            && (payload.reveal_path.is_some()
                || payload.action.is_some()
                || payload.undoable
                || payload.kind == "error");
        let _ = toast.set_ignore_cursor_events(!interactive);
        if !TOAST_VISIBLE.swap(true, Ordering::AcqRel) {
            position_toast_window(&toast, last_wheel_point);
            let _ = toast.show();
        }
        let _ = toast.emit("toast:show", payload);
    }
}
