use std::path::PathBuf;

use fw_converter::{convert_batch, merge_to_pdf, merge_to_zip, ConvertError, ImageFormat};
use serde::Serialize;
use tauri::{AppHandle, Manager, Runtime};

/// Top-level action categories displayed on the radial wheel.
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
            Self::Convert => "แปลงไฟล์",
            Self::Merge => "รวมไฟล์",
        }
    }
}

/// Concrete actions available on the radial wheel across both categories.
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
            Self::MergePdf => "รวม PDF",
            Self::MergeZip => "รวม ZIP",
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
pub struct WheelOpenPayload {
    pub targets: Vec<WheelTargetDto>,
    pub file_count: usize,
    pub file_label: String,
    pub deadzone_px: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WheelMovePayload {
    pub dx: f64,
    pub dy: f64,
    pub hovered_index: Option<usize>,
    pub in_deadzone: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToastPayload {
    pub kind: String,
    pub title: String,
    pub detail: String,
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

/// Build the full categorized list of wheel actions for the current Explorer/Desktop selection.
///
/// - When one or more images are selected: shows both **แปลงไฟล์** (Convert formats) and **รวมไฟล์** (`รวม PDF`, `รวม ZIP`).
/// - When 2+ non-image files are selected: shows **รวมไฟล์** (`รวม ZIP`).
/// - Otherwise returns empty so normal Windows right-clicks are untouched.
pub fn available_actions_for_selection(
    all_files: &[PathBuf],
    image_files: &[PathBuf],
) -> Vec<WheelAction> {
    let mut actions = Vec::new();

    if !image_files.is_empty() {
        for fmt in available_targets_for_files(image_files) {
            actions.push(WheelAction::Convert(fmt));
        }
        actions.push(WheelAction::MergePdf);
        actions.push(WheelAction::MergeZip);
    } else if all_files.len() >= 2 {
        actions.push(WheelAction::MergeZip);
    }

    actions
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
        many => format!("{} ไฟล์", many.len()),
    }
}

/// Called by the Toast WebView once its fade-out animation completes.
#[tauri::command]
pub fn hide_toast<R: Runtime>(app: AppHandle<R>) {
    if let Some(toast) = app.get_webview_window("toast") {
        let _ = toast.hide();
    }
}
