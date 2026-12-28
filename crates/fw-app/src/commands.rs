use std::f64::consts::PI;
use std::path::{Path, PathBuf};

use fw_converter::{
    convert_batch_with_options, is_zip_archive, merge_to_pdf_with_options,
    merge_to_zip_with_options, ConvertError, ConvertOptions, ImageFormat, ResizePreset,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};

use crate::state::{
    sanitize_custom_dir, OutputLocation, ThemeMode, UserSettings, WheelCategorySlot,
    DEFAULT_HOLD_DELAY_MS,
};

const DEG: f64 = PI / 180.0;

/// Top-level action categories displayed on the inner ring of the radial wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelCategory {
    Convert,
    Resize,
    Merge,
    Extract,
}

impl WheelCategory {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Convert => "convert",
            Self::Resize => "resize",
            Self::Merge => "merge",
            Self::Extract => "extract",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Convert => "Convert",
            Self::Resize => "Resize",
            Self::Merge => "Merge",
            Self::Extract => "Extract",
        }
    }
}

/// Concrete actions expanded on the outer ring for each category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelAction {
    Convert(ImageFormat),
    Resize(ResizePreset),
    MergePdf,
    MergeZip,
    ExtractToFolder,
    ExtractHere,
}

impl WheelAction {
    pub const fn category(self) -> WheelCategory {
        match self {
            Self::Convert(_) => WheelCategory::Convert,
            Self::Resize(_) => WheelCategory::Resize,
            Self::MergePdf | Self::MergeZip => WheelCategory::Merge,
            Self::ExtractToFolder | Self::ExtractHere => WheelCategory::Extract,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Convert(fmt) => fmt.extension(),
            Self::Resize(preset) => preset.id(),
            Self::MergePdf => "merge-pdf",
            Self::MergeZip => "merge-zip",
            Self::ExtractToFolder => "extract-folder",
            Self::ExtractHere => "extract-here",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Convert(fmt) => fmt.label(),
            Self::Resize(preset) => preset.label(),
            Self::MergePdf => "Merge PDF",
            Self::MergeZip => "Merge ZIP",
            Self::ExtractToFolder => "To Folder",
            Self::ExtractHere => "Extract Here",
        }
    }

    pub fn ext(self) -> String {
        match self {
            Self::Convert(fmt) => format!(".{}", fmt.extension()),
            Self::Resize(preset) => preset.suffix().to_string(),
            Self::MergePdf => ".pdf".to_string(),
            Self::MergeZip => ".zip".to_string(),
            Self::ExtractToFolder => "folder".to_string(),
            Self::ExtractHere => "here".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WheelTargetDto {
    pub id: String,
    pub label: String,
    pub ext: String,
    pub category: String,
    pub category_label: String,
}

impl From<WheelAction> for WheelTargetDto {
    fn from(action: WheelAction) -> Self {
        let cat = action.category();
        Self {
            id: action.id().to_string(),
            label: action.label().to_string(),
            ext: action.ext(),
            category: cat.id().to_string(),
            category_label: cat.label().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WheelCategoryGroupDto {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub center_angle_rad: f64,
    pub inner_start_rad: f64,
    pub inner_end_rad: f64,
    pub fan_span_rad: f64,
    pub fan_clockwise: bool,
    pub items: Vec<WheelTargetDto>,
}

impl From<&WheelCategorySlot> for WheelCategoryGroupDto {
    fn from(slot: &WheelCategorySlot) -> Self {
        Self {
            id: slot.category.id().to_string(),
            label: slot.category.label().to_string(),
            hint: slot.hint.to_string(),
            center_angle_rad: slot.center_angle_rad,
            inner_start_rad: slot.inner_start_rad,
            inner_end_rad: slot.inner_end_rad,
            fan_span_rad: slot.fan_span_rad,
            fan_clockwise: slot.fan_clockwise,
            items: slot.actions.iter().copied().map(WheelTargetDto::from).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WheelOpenPayload {
    pub categories: Vec<WheelCategoryGroupDto>,
    pub file_count: usize,
    pub file_label: String,
    pub deadzone_px: f64,
    pub outer_ring_start_px: f64,
    pub theme: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WheelMovePayload {
    pub dx: f64,
    pub dy: f64,
    pub active_category: Option<String>,
    pub hovered_sub_index: Option<usize>,
    pub in_deadzone: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastPayload {
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub theme: String,
    pub reveal_path: Option<String>,
    pub persistent: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshot {
    pub launch_at_startup: bool,
    pub theme: String,
    pub hold_delay_ms: u64,
    pub output_quality: u8,
    pub output_location: String,
    pub output_custom_dir: String,
    pub recycle_originals: bool,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    pub theme: Option<String>,
    pub hold_delay_ms: Option<u64>,
    pub output_quality: Option<u8>,
    pub output_location: Option<String>,
    pub output_custom_dir: Option<String>,
    pub recycle_originals: Option<bool>,
}

/// Filter Explorer/Desktop selection to only supported raster image files.
pub fn filter_convertible_images(files: &[PathBuf]) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|path| ImageFormat::is_convertible_source(path))
        .cloned()
        .collect()
}

/// Compute convert target formats for the selected image files.
pub fn available_targets_for_files(files: &[PathBuf]) -> Vec<ImageFormat> {
    let first_ext = files.first().and_then(|p| ImageFormat::from_path(p));

    // If all selected files share the same source format, hide that format from the wheel.
    let uniform_source = match first_ext {
        Some(fmt)
            if files
                .iter()
                .all(|p| ImageFormat::from_path(p) == Some(fmt)) =>
        {
            Some(fmt)
        }
        _ => None,
    };

    ImageFormat::targets_excluding(uniform_source)
}

/// Filter Explorer/Desktop selection to only `.zip` archive files.
pub fn filter_zip_archives(files: &[PathBuf]) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|path| is_zip_archive(path))
        .cloned()
        .collect()
}

/// Build the radial wheel category slots and exact angles for the current selection.
///
/// - **1+ images:** 3 equal 120° sectors (`Resize` top, `Convert` lower-left, `Merge` lower-right).
/// - **No images, 1 `.zip`:** 1 sector (`Extract`: `To Folder`, `Extract Here`).
/// - **No images, 1+ `.zip` with 2+ total files:** 2 sectors (`Extract` left, `Merge` right).
/// - **No images, no `.zip`, 2+ files:** 1 sector (`Merge`: `Merge ZIP`).
/// - **Otherwise:** empty (normal Windows right-click passes through).
pub fn available_category_slots(
    all_files: &[PathBuf],
    image_files: &[PathBuf],
    zip_files: &[PathBuf],
) -> Vec<WheelCategorySlot> {
    if !image_files.is_empty() {
        let convert_actions: Vec<WheelAction> = available_targets_for_files(image_files)
            .into_iter()
            .map(WheelAction::Convert)
            .collect();
        let resize_actions: Vec<WheelAction> = ResizePreset::ALL
            .into_iter()
            .map(WheelAction::Resize)
            .collect();
        return vec![
            WheelCategorySlot {
                category: WheelCategory::Resize,
                actions: resize_actions,
                center_angle_rad: -PI / 2.0,
                inner_start_rad: -5.0 * PI / 6.0,
                inner_end_rad: -PI / 6.0,
                fan_span_rad: 120.0 * DEG,
                fan_clockwise: true,
                hint: "Slide up",
            },
            WheelCategorySlot {
                category: WheelCategory::Convert,
                actions: convert_actions,
                center_angle_rad: 5.0 * PI / 6.0,
                inner_start_rad: PI / 2.0,
                inner_end_rad: 7.0 * PI / 6.0,
                fan_span_rad: 156.0 * DEG,
                fan_clockwise: false,
                hint: "Slide left",
            },
            WheelCategorySlot {
                category: WheelCategory::Merge,
                actions: vec![WheelAction::MergePdf, WheelAction::MergeZip],
                center_angle_rad: PI / 6.0,
                inner_start_rad: -PI / 6.0,
                inner_end_rad: PI / 2.0,
                fan_span_rad: 104.0 * DEG,
                fan_clockwise: true,
                hint: "Slide right",
            },
        ];
    }

    if !zip_files.is_empty() {
        if all_files.len() == 1 {
            return vec![WheelCategorySlot {
                category: WheelCategory::Extract,
                actions: vec![WheelAction::ExtractToFolder, WheelAction::ExtractHere],
                center_angle_rad: 0.0,
                inner_start_rad: -PI / 2.0 + 0.06,
                inner_end_rad: 1.5 * PI - 0.06,
                fan_span_rad: 104.0 * DEG,
                fan_clockwise: true,
                hint: "Slide right",
            }];
        }
        return vec![
            WheelCategorySlot {
                category: WheelCategory::Extract,
                actions: vec![WheelAction::ExtractToFolder, WheelAction::ExtractHere],
                center_angle_rad: PI,
                inner_start_rad: PI / 2.0,
                inner_end_rad: 1.5 * PI,
                fan_span_rad: 104.0 * DEG,
                fan_clockwise: false,
                hint: "Slide left",
            },
            WheelCategorySlot {
                category: WheelCategory::Merge,
                actions: vec![WheelAction::MergeZip],
                center_angle_rad: 0.0,
                inner_start_rad: -PI / 2.0,
                inner_end_rad: PI / 2.0,
                fan_span_rad: 84.0 * DEG,
                fan_clockwise: true,
                hint: "Slide right",
            },
        ];
    }

    if all_files.len() >= 2 {
        return vec![WheelCategorySlot {
            category: WheelCategory::Merge,
            actions: vec![WheelAction::MergeZip],
            center_angle_rad: 0.0,
            inner_start_rad: -PI / 2.0 + 0.06,
            inner_end_rad: 1.5 * PI - 0.06,
            fan_span_rad: 84.0 * DEG,
            fan_clockwise: true,
            hint: "Slide right",
        }];
    }

    Vec::new()
}

/// Trigger batch conversion for selected image files using `options`.
pub fn convert_selected_files(
    files: &[PathBuf],
    target: ImageFormat,
    options: &ConvertOptions,
) -> Vec<Result<PathBuf, ConvertError>> {
    convert_batch_with_options(files, target, options)
}

/// Merge selected image files sequentially into a single multi-page PDF using `options`.
pub fn merge_selected_images_pdf(
    images: &[PathBuf],
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    merge_to_pdf_with_options(images, options)
}

/// Combine all selected files into a single `.zip` archive using `options`.
pub fn merge_selected_files_zip(
    files: &[PathBuf],
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    merge_to_zip_with_options(files, options)
}

/// Format a concise display label for the selected file(s) shown in the wheel center.
pub fn format_selection_label(files: &[PathBuf]) -> String {
    match files {
        [] => String::new(),
        [single] => single
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string(),
        many => format!("{} files", many.len()),
    }
}

fn snapshot_from_settings<R: Runtime>(app: &AppHandle<R>, settings: &UserSettings) -> SettingsSnapshot {
    let launch_at_startup = fw_win32::is_launch_at_startup_enabled().unwrap_or(false);
    SettingsSnapshot {
        launch_at_startup,
        theme: settings.theme.as_str().to_string(),
        hold_delay_ms: settings.hold_delay_ms,
        output_quality: settings.output_quality,
        output_location: settings.output_location.as_str().to_string(),
        output_custom_dir: settings.output_custom_dir.clone(),
        recycle_originals: settings.recycle_originals,
        version: app.package_info().version.to_string(),
    }
}

/// Return the active appearance theme mode (`"system"`, `"dark"`, or `"light"`).
#[tauri::command]
pub fn get_theme<R: Runtime>(app: AppHandle<R>) -> String {
    if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
        if let Ok(guard) = state.lock() {
            return guard.settings.theme.as_str().to_string();
        }
    }
    "system".to_string()
}

/// Update and persist the appearance theme mode, syncing all open WebViews and tray menu items.
#[tauri::command]
pub fn set_theme<R: Runtime>(app: AppHandle<R>, mode: String) -> String {
    let parsed = ThemeMode::from_str_lossy(&mode);
    crate::save_theme_mode(&app, parsed);
    crate::tray::sync_tray_for_theme_change(&app, parsed);
    parsed.as_str().to_string()
}

/// Return current Settings window values (Windows startup toggle, preferences, and app version).
#[tauri::command]
pub fn get_settings<R: Runtime>(app: AppHandle<R>) -> SettingsSnapshot {
    let settings = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| s.lock().ok().map(|g| g.settings.clone()))
        .unwrap_or_default();
    snapshot_from_settings(&app, &settings)
}

/// Apply a partial settings update, persist `settings.json`, and sync live hooks/tray.
#[tauri::command]
pub fn update_settings<R: Runtime>(app: AppHandle<R>, patch: SettingsPatch) -> SettingsSnapshot {
    let (next, theme_changed) = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|state| {
            state.lock().ok().map(|mut guard| {
                let prev_theme = guard.settings.theme;
                let mut updated = guard.settings.clone();
                if let Some(t) = patch.theme {
                    updated.theme = ThemeMode::from_str_lossy(&t);
                }
                if let Some(ms) = patch.hold_delay_ms {
                    updated.hold_delay_ms = ms;
                }
                if let Some(q) = patch.output_quality {
                    updated.output_quality = q;
                }
                if let Some(loc) = patch.output_location {
                    updated.output_location = OutputLocation::from_str_lossy(&loc);
                }
                if let Some(custom) = patch.output_custom_dir {
                    updated.output_custom_dir = custom;
                }
                if let Some(recycle) = patch.recycle_originals {
                    updated.recycle_originals = recycle;
                }
                updated = updated.sanitized();
                let changed = updated.theme != prev_theme;
                guard.settings = updated.clone();
                (updated, changed)
            })
        })
        .unwrap_or_else(|| (UserSettings::default(), false));

    crate::save_user_settings(&app, &next);
    fw_win32::set_hold_threshold_ms(next.hold_delay_ms);

    if theme_changed {
        use tauri::Emitter;
        let _ = app.emit("theme:changed", next.theme.as_str());
        crate::tray::sync_tray_for_theme_change(&app, next.theme);
    }

    snapshot_from_settings(&app, &next)
}

/// Open a native Windows folder picker to choose a custom output directory.
///
/// Updates `output_location` to `customFolder` and persists `settings.json` when a folder is selected.
#[tauri::command]
pub async fn pick_output_folder<R: Runtime>(app: AppHandle<R>) -> Option<SettingsSnapshot> {
    let initial_dir = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| s.lock().ok().map(|g| g.settings.output_custom_dir.clone()))
        .unwrap_or_default();

    let dialog_app = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;

        let mut dialog = dialog_app.dialog().file().set_title("Choose output folder");
        if !initial_dir.is_empty() {
            let p = PathBuf::from(&initial_dir);
            if p.is_dir() {
                dialog = dialog.set_directory(p);
            }
        }
        dialog
            .blocking_pick_folder()
            .and_then(|fp| fp.into_path().ok())
    })
    .await
    .ok()
    .flatten()?;

    let cleaned = sanitize_custom_dir(&picked.to_string_lossy());
    let next = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|state| {
            state.lock().ok().map(|mut guard| {
                guard.settings.output_custom_dir = cleaned.clone();
                guard.settings.output_location = OutputLocation::CustomFolder;
                guard.settings = guard.settings.clone().sanitized();
                guard.settings.clone()
            })
        })
        .unwrap_or_default();

    crate::save_user_settings(&app, &next);
    Some(snapshot_from_settings(&app, &next))
}

/// Open the configured output directory in Windows File Explorer (creating it if needed).
#[tauri::command]
pub fn open_output_folder(path: String) -> Result<(), String> {
    let cleaned = sanitize_custom_dir(&path);
    if cleaned.is_empty() {
        return Err("No output folder selected.".to_string());
    }

    let dir = PathBuf::from(&cleaned);
    if !dir.exists() {
        std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("explorer.exe")
            .raw_arg(format!("\"{}\"", cleaned.replace('"', "")))
            .spawn()
            .map_err(|err| err.to_string())?;
    }

    Ok(())
}

/// Enable or disable automatic launch when Windows starts, returning the persisted state.
#[tauri::command]
pub fn set_launch_at_startup(enabled: bool) -> Result<bool, String> {
    fw_win32::set_launch_at_startup(enabled).map_err(|err| err.to_string())?;
    fw_win32::is_launch_at_startup_enabled().map_err(|err| err.to_string())
}

/// Reset all preferences and startup registration back to factory defaults.
#[tauri::command]
pub fn reset_settings<R: Runtime>(app: AppHandle<R>) -> SettingsSnapshot {
    let defaults = UserSettings::default();
    if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
        if let Ok(mut guard) = state.lock() {
            guard.settings = defaults.clone();
        }
    }

    crate::save_user_settings(&app, &defaults);
    fw_win32::set_hold_threshold_ms(DEFAULT_HOLD_DELAY_MS);
    if fw_win32::is_launch_at_startup_enabled().unwrap_or(false) {
        let _ = fw_win32::set_launch_at_startup(false);
    }

    use tauri::Emitter;
    let _ = app.emit("theme:changed", defaults.theme.as_str());
    crate::tray::sync_tray_for_theme_change(&app, defaults.theme);

    snapshot_from_settings(&app, &defaults)
}

/// Hide the frameless Settings window without quitting File Wheel.
#[tauri::command]
pub fn close_settings<R: Runtime>(app: AppHandle<R>) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.hide();
    }
}

/// Begin dragging the frameless Settings window when the user drags its custom title bar.
#[tauri::command]
pub fn drag_settings<R: Runtime>(app: AppHandle<R>) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.start_dragging();
    }
}

/// Format the raw `/select,"<path>"` argument passed to `explorer.exe`.
///
/// Strips Windows `\\?\` verbatim prefixes and stray quote characters so paths containing
/// spaces, commas, or Unicode filenames (including Thai) are highlighted properly.
pub fn format_explorer_select_arg(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let cleaned = raw.strip_prefix(r"\\?\").unwrap_or(&raw).replace('"', "");
    format!("/select,\"{cleaned}\"")
}

/// Open File Explorer pointing directly at an extracted folder, or highlighting a created file.
#[tauri::command]
pub fn reveal_in_explorer<R: Runtime>(app: AppHandle<R>, path: String) {
    hide_toast(app);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;

        let target = PathBuf::from(path.trim());
        if target.is_dir() {
            let raw = target.to_string_lossy();
            let cleaned = raw.strip_prefix(r"\\?\").unwrap_or(&raw).replace('"', "");
            let _ = std::process::Command::new("explorer.exe")
                .raw_arg(format!("\"{cleaned}\""))
                .spawn();
        } else if target.exists() {
            let arg = format_explorer_select_arg(&target);
            let _ = std::process::Command::new("explorer.exe")
                .raw_arg(arg)
                .spawn();
        } else if let Some(parent) = target.parent().filter(|p| p.exists()) {
            let raw = parent.to_string_lossy();
            let cleaned = raw.strip_prefix(r"\\?\").unwrap_or(&raw).replace('"', "");
            let _ = std::process::Command::new("explorer.exe")
                .raw_arg(format!("\"{cleaned}\""))
                .spawn();
        }
    }

    #[cfg(not(windows))]
    let _ = path;
}

/// Called by the Toast WebView once its fade-out animation completes.
#[tauri::command]
pub fn hide_toast<R: Runtime>(app: AppHandle<R>) {
    if let Some(toast) = app.get_webview_window("toast") {
        let _ = toast.set_ignore_cursor_events(true);
        let _ = toast.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_explorer_select_arg_handles_spaces_unicode_and_verbatim_prefix() {
        let spaced = PathBuf::from(r"C:\Users\Demo\My Photos\cat photo.webp");
        assert_eq!(
            format_explorer_select_arg(&spaced),
            r#"/select,"C:\Users\Demo\My Photos\cat photo.webp""#
        );

        let thai = PathBuf::from(r"\\?\D:\งานออกแบบ\รูปภาพ_merged.pdf");
        assert_eq!(
            format_explorer_select_arg(&thai),
            r#"/select,"D:\งานออกแบบ\รูปภาพ_merged.pdf""#
        );

        let quoted = PathBuf::from("C:\\temp\\a\"b.png");
        assert_eq!(
            format_explorer_select_arg(&quoted),
            r#"/select,"C:\temp\ab.png""#
        );
    }
}
