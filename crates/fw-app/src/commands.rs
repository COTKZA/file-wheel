use std::path::PathBuf;

use fw_converter::{convert_batch, merge_to_pdf, merge_to_zip, ConvertError, ImageFormat};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

/// Top-level action categories displayed on the inner ring of the radial wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelCategory {
    Convert,
    Merge,
}

impl WheelCategory {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Convert => "convert",
            Self::Merge => "merge",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Convert => "Convert",
            Self::Merge => "Merge",
        }
    }
}

/// Concrete actions expanded on the outer side ring for each category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelAction {
    Convert(ImageFormat),
    MergePdf,
    MergeZip,
}

impl WheelAction {
    pub const fn category(self) -> WheelCategory {
        match self {
            Self::Convert(_) => WheelCategory::Convert,
            Self::MergePdf | Self::MergeZip => WheelCategory::Merge,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Convert(fmt) => fmt.extension(),
            Self::MergePdf => "merge-pdf",
            Self::MergeZip => "merge-zip",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Convert(fmt) => fmt.label(),
            Self::MergePdf => "Merge PDF",
            Self::MergeZip => "Merge ZIP",
        }
    }

    pub fn ext(self) -> String {
        match self {
            Self::Convert(fmt) => format!(".{}", fmt.extension()),
            Self::MergePdf => ".pdf".to_string(),
            Self::MergeZip => ".zip".to_string(),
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
    pub side: String,
    pub items: Vec<WheelTargetDto>,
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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSnapshot {
    pub launch_at_startup: bool,
    pub theme: String,
    pub version: String,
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

/// Build the two-tier `(convert_actions, merge_actions)` lists for the current selection.
///
/// - When one or more images are selected: both **Convert** (left) and **Merge** (right: `Merge PDF`, `Merge ZIP`).
/// - When 2+ non-image files are selected: **Merge** only (`Merge ZIP`).
/// - Otherwise both are empty so normal Windows right-clicks are untouched.
pub fn available_category_actions(
    all_files: &[PathBuf],
    image_files: &[PathBuf],
) -> (Vec<WheelAction>, Vec<WheelAction>) {
    let mut convert_actions = Vec::new();
    let mut merge_actions = Vec::new();

    if !image_files.is_empty() {
        for fmt in available_targets_for_files(image_files) {
            convert_actions.push(WheelAction::Convert(fmt));
        }
        merge_actions.push(WheelAction::MergePdf);
        merge_actions.push(WheelAction::MergeZip);
    } else if all_files.len() >= 2 {
        merge_actions.push(WheelAction::MergeZip);
    }

    (convert_actions, merge_actions)
}

/// Trigger batch conversion for selected image files.
pub fn convert_selected_files(
    files: &[PathBuf],
    target: ImageFormat,
) -> Vec<Result<PathBuf, ConvertError>> {
    convert_batch(files, target)
}

/// Merge selected image files sequentially into a single multi-page PDF.
pub fn merge_selected_images_pdf(images: &[PathBuf]) -> Result<PathBuf, ConvertError> {
    merge_to_pdf(images)
}

/// Combine all selected files into a single `.zip` archive.
pub fn merge_selected_files_zip(files: &[PathBuf]) -> Result<PathBuf, ConvertError> {
    merge_to_zip(files)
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

/// Return the active appearance theme mode (`"system"`, `"dark"`, or `"light"`).
#[tauri::command]
pub fn get_theme<R: Runtime>(app: AppHandle<R>) -> String {
    if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
        if let Ok(guard) = state.lock() {
            return guard.theme_mode.as_str().to_string();
        }
    }
    "system".to_string()
}

/// Update and persist the appearance theme mode, syncing all open WebViews and tray menu items.
#[tauri::command]
pub fn set_theme<R: Runtime>(app: AppHandle<R>, mode: String) -> String {
    let parsed = crate::state::ThemeMode::from_str_lossy(&mode);
    if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
        if let Ok(mut guard) = state.lock() {
            guard.theme_mode = parsed;
        }
    }
    crate::save_theme_mode(&app, parsed);
    crate::tray::sync_tray_for_theme_change(&app, parsed);
    parsed.as_str().to_string()
}

/// Return current Settings window values (Windows startup toggle, theme mode, and app version).
#[tauri::command]
pub fn get_settings<R: Runtime>(app: AppHandle<R>) -> SettingsSnapshot {
    let launch_at_startup = fw_win32::is_launch_at_startup_enabled().unwrap_or(false);
    let theme = get_theme(app.clone());
    let version = app.package_info().version.to_string();
    SettingsSnapshot {
        launch_at_startup,
        theme,
        version,
    }
}

/// Enable or disable automatic launch when Windows starts, returning the persisted state.
#[tauri::command]
pub fn set_launch_at_startup(enabled: bool) -> Result<bool, String> {
    fw_win32::set_launch_at_startup(enabled).map_err(|err| err.to_string())?;
    fw_win32::is_launch_at_startup_enabled().map_err(|err| err.to_string())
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

/// Called by the Toast WebView once its fade-out animation completes.
#[tauri::command]
pub fn hide_toast<R: Runtime>(app: AppHandle<R>) {
    if let Some(toast) = app.get_webview_window("toast") {
        let _ = toast.hide();
    }
}
