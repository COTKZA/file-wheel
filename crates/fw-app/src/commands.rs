use std::f64::consts::PI;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use fw_converter::{
    compress_with_options, convert_batch_with_options, execute_batch_rename,
    extract_archive_with_password, is_pdf_document, is_rar_creation_available,
    is_supported_archive, is_svg_file, merge_to_pdf_with_options, merge_to_zip_with_options,
    preview_batch_rename, sanitize_archive_stem, undo_batch_rename, ArchiveFormat, CompressOptions,
    ConvertError, ConvertOptions, ImageFormat, NumberPosition, NumberingOptions, RenameCase,
    RenameOptions, ResizePreset,
};
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_updater::UpdaterExt;

use crate::state::{
    sanitize_custom_dir, OutputLocation, RecentItem, ThemeMode, UserSettings, WheelCategorySlot,
    DEFAULT_HOLD_DELAY_MS,
};

const DEG: f64 = PI / 180.0;
const GITHUB_REPO_URL: &str = "https://github.com/COTKZA/file-wheel";
const GITHUB_RELEASES_API: &str = "https://api.github.com/repos/COTKZA/file-wheel/releases?per_page=15";
const ALLOWED_DOWNLOAD_PREFIX: &str = "https://github.com/COTKZA/file-wheel/releases/download/";
const UPDATER_PUBKEY_B64: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDg0QUFBNDEzQjlFQUQ3NTYKUldSVzErcTVFNlNxaEgxVjh6enFHb3NQdVRCOFlPS3dhQ0RTcDlXaTNQTGpFam5FNEdwYXJKUkUK";

/// Top-level action categories displayed on the inner ring of the radial wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelCategory {
    Convert,
    Resize,
    Merge,
    Archive,
    Tools,
    Extract,
    Pdf,
}

impl WheelCategory {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Convert => "convert",
            Self::Resize => "edit",
            Self::Merge => "merge",
            Self::Archive => "archive",
            Self::Tools => "tools",
            Self::Extract => "extract",
            Self::Pdf => "pdf",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Convert => "Convert",
            Self::Resize => "Edit",
            Self::Merge => "Merge",
            Self::Archive => "Archive",
            Self::Tools => "Tools",
            Self::Extract => "Extract",
            Self::Pdf => "PDF",
        }
    }
}

/// Concrete actions expanded on the outer ring for each category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelAction {
    Convert(ImageFormat),
    Resize(ResizePreset),
    RotateImage90,
    StripExif,
    MergePdf,
    MergePdfs,
    MergeZip,
    CompressDialog,
    SplitPdf,
    RotatePdf90,
    ExtractToFolder,
    ExtractHere,
    ExtractTo,
    CopyImage,
    CopyPath,
    CopySha256,
    BatchRenameDialog,
}

impl WheelAction {
    pub const fn category(self) -> WheelCategory {
        match self {
            Self::Convert(_) => WheelCategory::Convert,
            Self::Resize(_) | Self::RotateImage90 => WheelCategory::Resize,
            Self::StripExif
            | Self::CopyImage
            | Self::CopyPath
            | Self::CopySha256
            | Self::BatchRenameDialog => WheelCategory::Tools,
            Self::MergePdf | Self::MergePdfs | Self::MergeZip | Self::CompressDialog => {
                WheelCategory::Merge
            }
            Self::SplitPdf | Self::RotatePdf90 => WheelCategory::Pdf,
            Self::ExtractToFolder | Self::ExtractHere | Self::ExtractTo => WheelCategory::Extract,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Convert(fmt) => fmt.extension(),
            Self::Resize(preset) => preset.id(),
            Self::RotateImage90 => "rotate-90",
            Self::StripExif => "strip-exif",
            Self::MergePdf => "merge-pdf",
            Self::MergePdfs => "merge-pdfs",
            Self::MergeZip => "merge-zip",
            Self::CompressDialog => "compress-dialog",
            Self::SplitPdf => "split-pdf",
            Self::RotatePdf90 => "rotate-pdf-90",
            Self::ExtractToFolder => "extract-folder",
            Self::ExtractHere => "extract-here",
            Self::ExtractTo => "extract-to",
            Self::CopyImage => "copy-image",
            Self::CopyPath => "copy-path",
            Self::CopySha256 => "copy-sha256",
            Self::BatchRenameDialog => "batch-rename",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Convert(fmt) => fmt.label(),
            Self::Resize(preset) => preset.label(),
            Self::RotateImage90 | Self::RotatePdf90 => "Rotate 90°",
            Self::StripExif => "Strip EXIF",
            Self::MergePdf | Self::MergePdfs => "Merge PDF",
            Self::MergeZip => "ZIP Here",
            Self::CompressDialog => "Compress…",
            Self::SplitPdf => "Split Pages",
            Self::ExtractToFolder => "To Folder",
            Self::ExtractHere => "Extract Here",
            Self::ExtractTo => "Extract To…",
            Self::CopyImage => "Copy Image",
            Self::CopyPath => "Copy Path",
            Self::CopySha256 => "SHA-256",
            Self::BatchRenameDialog => "Rename…",
        }
    }

    pub fn ext(self) -> String {
        match self {
            Self::Convert(fmt) => format!(".{}", fmt.extension()),
            Self::Resize(preset) => preset.suffix().to_string(),
            Self::RotateImage90 | Self::RotatePdf90 => "_rot90".to_string(),
            Self::StripExif => "_clean".to_string(),
            Self::MergePdf | Self::MergePdfs => ".pdf".to_string(),
            Self::MergeZip => ".zip".to_string(),
            Self::CompressDialog => "options".to_string(),
            Self::SplitPdf => "pages".to_string(),
            Self::ExtractToFolder => "folder".to_string(),
            Self::ExtractHere => "here".to_string(),
            Self::ExtractTo => "pick".to_string(),
            Self::CopyImage | Self::CopyPath => "clip".to_string(),
            Self::CopySha256 => "hash".to_string(),
            Self::BatchRenameDialog => "rename".to_string(),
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
        let cat_id = slot.category.id();
        let cat_label = slot.category.label();
        Self {
            id: cat_id.to_string(),
            label: cat_label.to_string(),
            hint: slot.hint.to_string(),
            center_angle_rad: slot.center_angle_rad,
            inner_start_rad: slot.inner_start_rad,
            inner_end_rad: slot.inner_end_rad,
            fan_span_rad: slot.fan_span_rad,
            fan_clockwise: slot.fan_clockwise,
            items: slot
                .actions
                .iter()
                .copied()
                .map(|action| {
                    let mut dto = WheelTargetDto::from(action);
                    dto.category = cat_id.to_string();
                    dto.category_label = cat_label.to_string();
                    dto
                })
                .collect(),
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
    pub action: Option<String>,
    pub undoable: bool,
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
    pub auto_check_updates: bool,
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
    pub auto_check_updates: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub release_notes: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseVersionDto {
    pub version: String,
    pub tag: String,
    pub published_at: String,
    pub size_bytes: u64,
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

/// Filter Explorer/Desktop selection to supported archive files (`.zip`, `.7z`, and optional `.rar`).
pub fn filter_supported_archives(files: &[PathBuf]) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|path| path.is_file() && is_supported_archive(path))
        .cloned()
        .collect()
}

/// Filter Explorer/Desktop selection to only `.pdf` documents.
pub fn filter_pdf_documents(files: &[PathBuf]) -> Vec<PathBuf> {
    files
        .iter()
        .filter(|path| path.is_file() && is_pdf_document(path))
        .cloned()
        .collect()
}

/// Check whether any selected item is a directory (enables single-folder Folder → ZIP).
pub fn has_any_directory(files: &[PathBuf]) -> bool {
    files.iter().any(|path| path.is_dir())
}

/// Build the radial wheel category slots and exact angles for the current selection.
///
/// - **1+ images (with any raster):** 4 cardinal 90° sectors (`Resize` top, `Convert` left, `Merge` right, `Privacy` bottom).
/// - **Only `.svg` images:** 3 equal 120° sectors (`Resize` top, `Convert` lower-left, `Merge` lower-right).
/// - **No images, 1 `.pdf`:** 1 sector (`PDF`: `Split Pages`).
/// - **No images, 1+ `.pdf` with 2+ items:** 2 sectors (`PDF` left, `Merge` right with real `Merge PDF` + `Merge ZIP` when 2+ PDFs).
/// - **No images, no `.pdf`, 1+ `.zip`:** `Extract` (single or paired with `Merge`).
/// - **Any folder or 2+ files:** 1 sector (`Merge`: `Merge ZIP`).
pub fn available_category_slots(
    all_files: &[PathBuf],
    image_files: &[PathBuf],
    zip_files: &[PathBuf],
    pdf_files: &[PathBuf],
) -> Vec<WheelCategorySlot> {
    if !image_files.is_empty() {
        let convert_actions: Vec<WheelAction> = available_targets_for_files(image_files)
            .into_iter()
            .map(WheelAction::Convert)
            .collect();
        let mut edit_actions: Vec<WheelAction> = ResizePreset::ALL
            .into_iter()
            .map(WheelAction::Resize)
            .collect();
        edit_actions.push(WheelAction::RotateImage90);
        let has_raster = image_files.iter().any(|p| !is_svg_file(p));

        let tools_actions = if has_raster {
            if all_files.len() == 1 {
                vec![
                    WheelAction::StripExif,
                    WheelAction::CopyImage,
                    WheelAction::CopyPath,
                ]
            } else {
                vec![
                    WheelAction::StripExif,
                    WheelAction::BatchRenameDialog,
                    WheelAction::CopyPath,
                ]
            }
        } else if all_files.len() == 1 {
            vec![
                WheelAction::CopyImage,
                WheelAction::CopyPath,
                WheelAction::CopySha256,
            ]
        } else {
            vec![
                WheelAction::BatchRenameDialog,
                WheelAction::CopyPath,
                WheelAction::CopySha256,
            ]
        };

        return vec![
            WheelCategorySlot {
                category: WheelCategory::Resize,
                actions: edit_actions,
                center_angle_rad: -PI / 2.0,
                inner_start_rad: -3.0 * PI / 4.0,
                inner_end_rad: -PI / 4.0,
                fan_span_rad: 140.0 * DEG,
                fan_clockwise: true,
                hint: "Slide up",
            },
            WheelCategorySlot {
                category: WheelCategory::Convert,
                actions: convert_actions,
                center_angle_rad: PI,
                inner_start_rad: 3.0 * PI / 4.0,
                inner_end_rad: 5.0 * PI / 4.0,
                fan_span_rad: 156.0 * DEG,
                fan_clockwise: false,
                hint: "Slide left",
            },
            WheelCategorySlot {
                category: WheelCategory::Merge,
                actions: vec![
                    WheelAction::MergePdf,
                    WheelAction::MergeZip,
                    WheelAction::CompressDialog,
                ],
                center_angle_rad: 0.0,
                inner_start_rad: -PI / 4.0,
                inner_end_rad: PI / 4.0,
                fan_span_rad: 120.0 * DEG,
                fan_clockwise: true,
                hint: "Slide right",
            },
            WheelCategorySlot {
                category: WheelCategory::Tools,
                actions: tools_actions,
                center_angle_rad: PI / 2.0,
                inner_start_rad: PI / 4.0,
                inner_end_rad: 3.0 * PI / 4.0,
                fan_span_rad: 120.0 * DEG,
                fan_clockwise: true,
                hint: "Slide down",
            },
        ];
    }

    if !pdf_files.is_empty() {
        if all_files.len() == 1 {
            return vec![
                WheelCategorySlot {
                    category: WheelCategory::Pdf,
                    actions: vec![WheelAction::SplitPdf, WheelAction::RotatePdf90],
                    center_angle_rad: PI,
                    inner_start_rad: PI / 2.0,
                    inner_end_rad: 1.5 * PI,
                    fan_span_rad: 104.0 * DEG,
                    fan_clockwise: false,
                    hint: "Slide left",
                },
                WheelCategorySlot {
                    category: WheelCategory::Tools,
                    actions: vec![WheelAction::CopyPath, WheelAction::CopySha256],
                    center_angle_rad: 0.0,
                    inner_start_rad: -PI / 2.0,
                    inner_end_rad: PI / 2.0,
                    fan_span_rad: 104.0 * DEG,
                    fan_clockwise: true,
                    hint: "Slide right",
                },
            ];
        }

        let (right_cat, merge_actions, merge_span) = if pdf_files.len() >= 2 {
            (
                WheelCategory::Merge,
                vec![
                    WheelAction::MergePdfs,
                    WheelAction::MergeZip,
                    WheelAction::CompressDialog,
                ],
                120.0 * DEG,
            )
        } else {
            (
                WheelCategory::Archive,
                vec![WheelAction::MergeZip, WheelAction::CompressDialog],
                104.0 * DEG,
            )
        };

        return vec![
            WheelCategorySlot {
                category: WheelCategory::Pdf,
                actions: vec![WheelAction::SplitPdf, WheelAction::RotatePdf90],
                center_angle_rad: -PI / 2.0,
                inner_start_rad: -5.0 * PI / 6.0,
                inner_end_rad: -PI / 6.0,
                fan_span_rad: 104.0 * DEG,
                fan_clockwise: true,
                hint: "Slide up",
            },
            WheelCategorySlot {
                category: WheelCategory::Tools,
                actions: vec![
                    WheelAction::BatchRenameDialog,
                    WheelAction::CopyPath,
                    WheelAction::CopySha256,
                ],
                center_angle_rad: 5.0 * PI / 6.0,
                inner_start_rad: PI / 2.0,
                inner_end_rad: 7.0 * PI / 6.0,
                fan_span_rad: 120.0 * DEG,
                fan_clockwise: false,
                hint: "Slide left",
            },
            WheelCategorySlot {
                category: right_cat,
                actions: merge_actions,
                center_angle_rad: PI / 6.0,
                inner_start_rad: -PI / 6.0,
                inner_end_rad: PI / 2.0,
                fan_span_rad: merge_span,
                fan_clockwise: true,
                hint: "Slide right",
            },
        ];
    }

    if !zip_files.is_empty() {
        if all_files.len() == 1 {
            return vec![
                WheelCategorySlot {
                    category: WheelCategory::Extract,
                    actions: vec![
                        WheelAction::ExtractToFolder,
                        WheelAction::ExtractHere,
                        WheelAction::ExtractTo,
                    ],
                    center_angle_rad: PI,
                    inner_start_rad: PI / 2.0,
                    inner_end_rad: 1.5 * PI,
                    fan_span_rad: 120.0 * DEG,
                    fan_clockwise: false,
                    hint: "Slide left",
                },
                WheelCategorySlot {
                    category: WheelCategory::Tools,
                    actions: vec![WheelAction::CopyPath, WheelAction::CopySha256],
                    center_angle_rad: 0.0,
                    inner_start_rad: -PI / 2.0,
                    inner_end_rad: PI / 2.0,
                    fan_span_rad: 104.0 * DEG,
                    fan_clockwise: true,
                    hint: "Slide right",
                },
            ];
        }
        return vec![
            WheelCategorySlot {
                category: WheelCategory::Extract,
                actions: vec![
                    WheelAction::ExtractToFolder,
                    WheelAction::ExtractHere,
                    WheelAction::ExtractTo,
                ],
                center_angle_rad: -PI / 2.0,
                inner_start_rad: -5.0 * PI / 6.0,
                inner_end_rad: -PI / 6.0,
                fan_span_rad: 120.0 * DEG,
                fan_clockwise: true,
                hint: "Slide up",
            },
            WheelCategorySlot {
                category: WheelCategory::Tools,
                actions: vec![
                    WheelAction::BatchRenameDialog,
                    WheelAction::CopyPath,
                    WheelAction::CopySha256,
                ],
                center_angle_rad: 5.0 * PI / 6.0,
                inner_start_rad: PI / 2.0,
                inner_end_rad: 7.0 * PI / 6.0,
                fan_span_rad: 120.0 * DEG,
                fan_clockwise: false,
                hint: "Slide left",
            },
            WheelCategorySlot {
                category: WheelCategory::Archive,
                actions: vec![WheelAction::MergeZip, WheelAction::CompressDialog],
                center_angle_rad: PI / 6.0,
                inner_start_rad: -PI / 6.0,
                inner_end_rad: PI / 2.0,
                fan_span_rad: 104.0 * DEG,
                fan_clockwise: true,
                hint: "Slide right",
            },
        ];
    }

    // Option A: open Tools + Archive for single generic files, folders, and multi-selections.
    if !all_files.is_empty() {
        let mut tools_actions = Vec::with_capacity(3);
        if all_files.len() >= 2 {
            tools_actions.push(WheelAction::BatchRenameDialog);
        }
        tools_actions.push(WheelAction::CopyPath);
        if all_files.iter().any(|p| p.is_file()) {
            tools_actions.push(WheelAction::CopySha256);
        }
        let tools_span = match tools_actions.len() {
            3 => 120.0 * DEG,
            2 => 104.0 * DEG,
            _ => 84.0 * DEG,
        };

        return vec![
            WheelCategorySlot {
                category: WheelCategory::Tools,
                actions: tools_actions,
                center_angle_rad: PI,
                inner_start_rad: PI / 2.0,
                inner_end_rad: 1.5 * PI,
                fan_span_rad: tools_span,
                fan_clockwise: false,
                hint: "Slide left",
            },
            WheelCategorySlot {
                category: WheelCategory::Archive,
                actions: vec![WheelAction::MergeZip, WheelAction::CompressDialog],
                center_angle_rad: 0.0,
                inner_start_rad: -PI / 2.0,
                inner_end_rad: PI / 2.0,
                fan_span_rad: 104.0 * DEG,
                fan_clockwise: true,
                hint: "Slide right",
            },
        ];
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

/// Format a concise display label for the selected item(s) shown in the wheel center.
pub fn format_selection_label(files: &[PathBuf]) -> String {
    match files {
        [] => String::new(),
        [single] => single
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string(),
        many => {
            if many.iter().any(|p| p.is_dir()) {
                format!("{} items", many.len())
            } else {
                format!("{} files", many.len())
            }
        }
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
        auto_check_updates: settings.auto_check_updates,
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
                if let Some(auto_upd) = patch.auto_check_updates {
                    updated.auto_check_updates = auto_upd;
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

/// Return the 5 most recent completed File Wheel actions.
#[tauri::command]
pub fn get_recent_history<R: Runtime>(app: AppHandle<R>) -> Vec<RecentItem> {
    app.try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| s.lock().ok().map(|g| g.recent_history.clone()))
        .unwrap_or_default()
}

/// Clear all persisted recent activity entries.
#[tauri::command]
pub fn clear_recent_history<R: Runtime>(app: AppHandle<R>) {
    if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
        if let Ok(mut guard) = state.lock() {
            guard.recent_history.clear();
        }
    }
    crate::save_recent_history(&app, &[]);
    let _ = app.emit("history:changed", Vec::<RecentItem>::new());
}

/// Open the Settings window directly on a specific tab (e.g. `"tab-updates"`).
///
/// When `auto_check` is `Some(true)`, also triggers an immediate update check inside the tab.
#[tauri::command]
pub fn open_settings_tab<R: Runtime>(app: AppHandle<R>, tab: String, auto_check: Option<bool>) {
    hide_toast(app.clone());
    crate::open_settings_window(&app);
    if let Some(settings) = app.get_webview_window("settings") {
        let _ = settings.emit("settings:switch-tab", tab);
        if auto_check.unwrap_or(false) {
            let _ = settings.emit("updates:check-now", ());
        }
    }
}

/// Remove previously downloaded rollback installers from `%TEMP%\file-wheel-rollback\`.
pub fn cleanup_stale_rollback_files() {
    let dir = std::env::temp_dir().join("file-wheel-rollback");
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn current_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Parse a semver tuple `(major, minor, patch)` from `"0.6.0"` or `"v0.6.0"`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches('v').split('-').next()?;
    let mut parts = trimmed.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    Some((major, minor, patch))
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    published_at: Option<String>,
    draft: Option<bool>,
    prerelease: Option<bool>,
    assets: Vec<GithubAsset>,
}

fn decode_updater_pubkey() -> Result<PublicKey, String> {
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(UPDATER_PUBKEY_B64)
        .map_err(|e| format!("failed to decode embedded public key: {e}"))?;
    let text = String::from_utf8(decoded)
        .map_err(|e| format!("invalid UTF-8 in embedded public key: {e}"))?;
    PublicKey::decode(&text).map_err(|e| format!("invalid minisign public key: {e}"))
}

fn find_rollback_assets(release: &GithubRelease) -> Option<(String, String, u64)> {
    let ver = release.tag_name.trim().trim_start_matches('v');
    let expected_exe = format!("file-wheel-{ver}-x64-setup.exe");
    let expected_sig = format!("{expected_exe}.sig");
    let exe = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&expected_exe))?;
    let sig = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&expected_sig))?;
    if !exe.browser_download_url.starts_with(ALLOWED_DOWNLOAD_PREFIX)
        || !sig.browser_download_url.starts_with(ALLOWED_DOWNLOAD_PREFIX)
    {
        return None;
    }
    Some((
        exe.browser_download_url.clone(),
        sig.browser_download_url.clone(),
        exe.size,
    ))
}

/// Check GitHub Releases (`latest.json`) for updates from the Settings window.
#[tauri::command]
pub async fn check_app_updates<R: Runtime>(app: AppHandle<R>) -> UpdateCheckResult {
    let current = app.package_info().version.to_string();
    let now = current_epoch_secs();

    if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
        let updated = state.lock().ok().map(|mut guard| {
            guard.settings.last_update_check_epoch = now;
            guard.settings.clone()
        });
        if let Some(s) = updated {
            crate::save_user_settings(&app, &s);
        }
    }

    let updater = match app.updater() {
        Ok(u) => u,
        Err(err) => {
            return UpdateCheckResult {
                current_version: current,
                latest_version: None,
                update_available: false,
                release_notes: None,
                error: Some(err.to_string()),
            };
        }
    };

    match updater.check().await {
        Ok(Some(update)) => UpdateCheckResult {
            current_version: current,
            latest_version: Some(update.version.clone()),
            update_available: true,
            release_notes: update.body.clone(),
            error: None,
        },
        Ok(None) => UpdateCheckResult {
            current_version: current.clone(),
            latest_version: Some(current),
            update_available: false,
            release_notes: None,
            error: None,
        },
        Err(err) => UpdateCheckResult {
            current_version: current,
            latest_version: None,
            update_available: false,
            release_notes: None,
            error: Some(err.to_string()),
        },
    }
}

/// Download, verify, install the latest update via `tauri-plugin-updater`, and restart.
#[tauri::command]
pub async fn install_latest_update<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else {
        return Err("Already on the latest version.".to_string());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}

/// List signed previous releases older than the currently running version from GitHub Releases.
#[tauri::command]
pub async fn list_previous_versions<R: Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<ReleaseVersionDto>, String> {
    let current_str = app.package_info().version.to_string();
    let current_ver = parse_semver(&current_str).unwrap_or((0, 0, 0));

    let client = reqwest::Client::builder()
        .user_agent(format!("file-wheel/{current_str}"))
        .build()
        .map_err(|e| e.to_string())?;

    let releases: Vec<GithubRelease> = client
        .get(GITHUB_RELEASES_API)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    for rel in releases {
        if rel.draft.unwrap_or(false) || rel.prerelease.unwrap_or(false) {
            continue;
        }
        let Some(ver_tuple) = parse_semver(&rel.tag_name) else {
            continue;
        };
        if ver_tuple >= current_ver {
            continue;
        }
        if let Some((_, _, size_bytes)) = find_rollback_assets(&rel) {
            let published_at = rel
                .published_at
                .unwrap_or_default()
                .chars()
                .take(10)
                .collect::<String>();
            out.push(ReleaseVersionDto {
                version: rel.tag_name.trim_start_matches('v').to_string(),
                tag: rel.tag_name,
                published_at,
                size_bytes,
            });
        }
    }

    Ok(out)
}

/// Download a verified previous signed installer from GitHub Releases, verify its minisign signature,
/// launch it, and exit the current process.
#[tauri::command]
pub async fn rollback_to_version<R: Runtime>(
    app: AppHandle<R>,
    version: String,
) -> Result<(), String> {
    let target_ver = parse_semver(&version)
        .ok_or_else(|| "Invalid version selected.".to_string())?;
    let current_str = app.package_info().version.to_string();
    let current_ver = parse_semver(&current_str).unwrap_or((0, 0, 0));
    if target_ver >= current_ver {
        return Err("Can only roll back to a version older than the current one.".to_string());
    }

    let client = reqwest::Client::builder()
        .user_agent(format!("file-wheel/{current_str}"))
        .build()
        .map_err(|e| e.to_string())?;

    // Re-fetch authoritative release metadata instead of trusting any URL from the WebView.
    let releases: Vec<GithubRelease> = client
        .get(GITHUB_RELEASES_API)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let target_release = releases
        .into_iter()
        .find(|r| parse_semver(&r.tag_name) == Some(target_ver))
        .ok_or_else(|| format!("Release v{} was not found on GitHub.", version.trim_start_matches('v')))?;

    let (exe_url, sig_url, _) = find_rollback_assets(&target_release)
        .ok_or_else(|| "Signed installer assets are missing for this release.".to_string())?;

    let sig_raw = client
        .get(&sig_url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    // Tauri updater `.sig` files store base64-encoded minisign signature text.
    let sig_text = base64::engine::general_purpose::STANDARD
        .decode(sig_raw.trim())
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or(sig_raw);

    let pubkey = decode_updater_pubkey()?;
    let signature = Signature::decode(&sig_text)
        .map_err(|e| format!("Invalid signature format: {e}"))?;

    let exe_bytes = client
        .get(&exe_url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;

    pubkey
        .verify(&exe_bytes, &signature, false)
        .map_err(|e| format!("Signature verification failed: {e}"))?;

    cleanup_stale_rollback_files();
    let rollback_dir = std::env::temp_dir().join("file-wheel-rollback");
    std::fs::create_dir_all(&rollback_dir).map_err(|e| e.to_string())?;
    let exe_name = format!(
        "file-wheel-{}.{}.{}-x64-setup.exe",
        target_ver.0, target_ver.1, target_ver.2
    );
    let exe_path = rollback_dir.join(exe_name);
    std::fs::write(&exe_path, &exe_bytes).map_err(|e| e.to_string())?;

    std::process::Command::new(&exe_path)
        .spawn()
        .map_err(|e| format!("Could not launch installer: {e}"))?;

    app.exit(0);
    Ok(())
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

/// Open the official File Wheel GitHub repository in the user's default browser.
#[tauri::command]
pub fn open_github_repo() -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(GITHUB_REPO_URL)
            .spawn()
            .map_err(|err| err.to_string())?;
    }
    Ok(())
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

/// Serializable state pushed to the Solid Monochrome **Compress / Unlock** dialog window.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveDialogStateDto {
    pub mode: String,
    pub title: String,
    pub subtitle: String,
    pub default_name: String,
    pub default_dir: String,
    pub rar_available: bool,
    pub archive_name: String,
    pub dest_display: String,
    pub theme: String,
}

/// Return the current in-memory state for the **Compress / Unlock** dialog window.
#[tauri::command]
pub fn get_archive_dialog_state<R: Runtime>(app: AppHandle<R>) -> Option<ArchiveDialogStateDto> {
    let state = app.try_state::<std::sync::Mutex<crate::state::AppState>>()?;
    let guard = state.lock().ok()?;
    let theme = guard.settings.theme.as_str().to_string();
    let pending = guard.pending_archive_dialog.as_ref()?;

    match pending {
        crate::state::PendingArchiveDialog::Compress {
            default_dir,
            default_name,
            selection_summary,
            ..
        } => Some(ArchiveDialogStateDto {
            mode: "compress".to_string(),
            title: "Compress Archive".to_string(),
            subtitle: selection_summary.clone(),
            default_name: default_name.clone(),
            default_dir: sanitize_custom_dir(&default_dir.to_string_lossy()),
            rar_available: is_rar_creation_available(),
            archive_name: String::new(),
            dest_display: String::new(),
            theme,
        }),
        crate::state::PendingArchiveDialog::Unlock {
            archive,
            dest_display,
            ..
        } => {
            let name = archive
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("archive")
                .to_string();
            Some(ArchiveDialogStateDto {
                mode: "unlock".to_string(),
                title: "Password Required".to_string(),
                subtitle: "Encrypted archive".to_string(),
                default_name: String::new(),
                default_dir: String::new(),
                rar_available: false,
                archive_name: name,
                dest_display: sanitize_custom_dir(dest_display),
                theme,
            })
        }
    }
}

/// Open a native Windows folder picker for selecting the destination folder in the archive dialog.
#[tauri::command]
pub async fn pick_archive_folder<R: Runtime>(
    app: AppHandle<R>,
    initial_dir: Option<String>,
) -> Option<String> {
    let dialog_app = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        use tauri_plugin_dialog::DialogExt;

        let mut dialog = dialog_app.dialog().file().set_title("Choose destination folder");
        if let Some(dir) = initial_dir.as_deref() {
            let p = PathBuf::from(sanitize_custom_dir(dir));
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

    Some(sanitize_custom_dir(&picked.to_string_lossy()))
}

/// Validate and start background compression using options submitted from the **Compress Archive** dialog.
#[tauri::command]
pub fn submit_compress_dialog<R: Runtime>(
    app: AppHandle<R>,
    name: String,
    output_dir: String,
    format: String,
    password: Option<String>,
) -> Result<(), String> {
    let fmt = ArchiveFormat::from_str_lossy(&format);
    let clean_dir = sanitize_custom_dir(&output_dir);
    if clean_dir.is_empty() {
        return Err("Please choose a destination folder.".to_string());
    }
    let trimmed_name = name.trim();
    let stripped = {
        let suffix = format!(".{}", fmt.extension());
        if trimmed_name.len() > suffix.len()
            && trimmed_name[trimmed_name.len() - suffix.len()..].eq_ignore_ascii_case(&suffix)
        {
            &trimmed_name[..trimmed_name.len() - suffix.len()]
        } else {
            trimmed_name
        }
    };
    if sanitize_archive_stem(stripped).is_none() {
        return Err("Please enter a valid archive filename.".to_string());
    }
    if fmt == ArchiveFormat::Rar && !is_rar_creation_available() {
        return Err("WinRAR (Rar.exe) is required to create .rar archives.".to_string());
    }

    let pending = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| s.lock().ok().and_then(|mut g| g.pending_archive_dialog.take()));

    let Some(crate::state::PendingArchiveDialog::Compress { inputs, .. }) = pending else {
        return Err("No active compression selection found.".to_string());
    };

    if let Some(window) = app.get_webview_window("archive") {
        let _ = window.hide();
    }

    let opts = CompressOptions {
        output_dir: PathBuf::from(&clean_dir),
        archive_name: name,
        format: fmt,
        password: password.filter(|p| !p.is_empty()),
    };
    let locked = opts.password.is_some();
    let worker_app = app.clone();
    std::thread::spawn(move || {
        crate::show_working_toast(
            &worker_app,
            &format!("Creating {}", fmt.label()),
            if inputs.len() == 1 {
                "Compressing item…"
            } else {
                "Compressing selected items…"
            },
        );
        let payload = match compress_with_options(&inputs, &opts) {
            Ok(out_path) => {
                let file_name = out_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("archive")
                    .to_string();
                let title = if locked {
                    format!("Created locked {}", fmt.label())
                } else {
                    format!("Created {}", fmt.label())
                };
                ToastPayload {
                    kind: "success".to_string(),
                    title,
                    detail: file_name,
                    theme: String::new(),
                    reveal_path: Some(out_path.to_string_lossy().into_owned()),
                    persistent: false,
                    action: None,
                undoable: false,
                }
            }
            Err(err) => ToastPayload {
                kind: "error".to_string(),
                title: format!("Failed to create {}", fmt.label()),
                detail: err.to_string(),
                theme: String::new(),
                reveal_path: None,
                persistent: false,
                action: None,
                undoable: false,
            },
        };
        crate::record_recent_from_toast(&worker_app, &payload);
        crate::show_toast(&worker_app, payload);
    });

    Ok(())
}

/// Attempt to decrypt and extract the pending encrypted archive using the entered password.
///
/// Leaves the dialog open on `InvalidPassword` so the user can retry inline without restarting.
#[tauri::command]
pub async fn submit_unlock_dialog<R: Runtime>(
    app: AppHandle<R>,
    password: String,
) -> Result<(), String> {
    if password.is_empty() {
        return Err("Please enter a password.".to_string());
    }

    let pending = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| s.lock().ok().and_then(|g| g.pending_archive_dialog.clone()));

    let Some(crate::state::PendingArchiveDialog::Unlock {
        archive,
        mode,
        output_dir,
        remaining_archives,
        ..
    }) = pending
    else {
        return Err("No encrypted archive waiting for a password.".to_string());
    };

    let settings_quality = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| s.lock().ok().map(|g| g.settings.output_quality))
        .unwrap_or(crate::state::DEFAULT_OUTPUT_QUALITY);

    let archive_clone = archive.clone();
    let out_dir_clone = output_dir.clone();
    let pwd_clone = password;
    let extract_res = tauri::async_runtime::spawn_blocking(move || {
        let opts = ConvertOptions {
            quality: settings_quality,
            output_dir: out_dir_clone,
        };
        extract_archive_with_password(&archive_clone, mode, &opts, Some(&pwd_clone))
    })
    .await
    .map_err(|e| format!("Extraction task failed: {e}"))?;

    match extract_res {
        Ok(report) => {
            if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
                if let Ok(mut guard) = state.lock() {
                    guard.pending_archive_dialog = None;
                }
            }
            if let Some(window) = app.get_webview_window("archive") {
                let _ = window.hide();
            }

            let file_word = if report.file_count == 1 {
                "file"
            } else {
                "files"
            };
            let detail = report
                .output_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Extracted folder")
                .to_string();
            let payload = ToastPayload {
                kind: "success".to_string(),
                title: format!("Extracted {} {file_word}", report.file_count),
                detail,
                theme: String::new(),
                reveal_path: Some(report.output_dir.to_string_lossy().into_owned()),
                persistent: false,
                action: None,
                undoable: false,
            };
            crate::record_recent_from_toast(&app, &payload);
            crate::show_toast(&app, payload);

            if !remaining_archives.is_empty() {
                let next_app = app.clone();
                let next_mode = mode;
                let next_out = output_dir;
                let next_settings = app
                    .try_state::<std::sync::Mutex<crate::state::AppState>>()
                    .and_then(|s| s.lock().ok().map(|g| g.settings.clone()))
                    .unwrap_or_default();
                std::thread::spawn(move || {
                    if let Some(next_payload) = crate::run_extract_batch(
                        &next_app,
                        &remaining_archives,
                        next_mode,
                        next_out,
                        &next_settings,
                    ) {
                        crate::record_recent_from_toast(&next_app, &next_payload);
                        crate::show_toast(&next_app, next_payload);
                    }
                });
            }

            Ok(())
        }
        Err(ConvertError::InvalidPassword) => {
            Err("Incorrect password. Please try again.".to_string())
        }
        Err(err) => Err(err.to_string()),
    }
}

/// Clear pending archive dialog state and hide the frameless dialog window.
#[tauri::command]
pub fn close_archive_dialog<R: Runtime>(app: AppHandle<R>) {
    if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
        if let Ok(mut guard) = state.lock() {
            guard.pending_archive_dialog = None;
        }
    }
    if let Some(window) = app.get_webview_window("archive") {
        let _ = window.hide();
    }
}

/// Begin dragging the frameless Archive dialog window when the user drags its custom title bar.
#[tauri::command]
pub fn drag_archive_dialog<R: Runtime>(app: AppHandle<R>) {
    if let Some(window) = app.get_webview_window("archive") {
        let _ = window.start_dragging();
    }
}

/// Serializable Batch Rename options sent from `rename.html`.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RenameOptionsDto {
    pub find: String,
    pub replace: String,
    pub ignore_case: bool,
    pub prefix: String,
    pub suffix: String,
    pub case_mode: String,
    pub numbering_enabled: bool,
    pub number_start: u32,
    pub number_padding: u8,
    pub number_position: String,
    pub number_separator: String,
    pub replace_stem: bool,
}

impl RenameOptionsDto {
    fn to_core(&self) -> RenameOptions {
        let numbering = if self.numbering_enabled {
            Some(NumberingOptions {
                start: self.number_start,
                padding: self.number_padding.clamp(1, 6),
                position: NumberPosition::from_str_lossy(&self.number_position),
                separator: self.number_separator.clone(),
                replace_stem: self.replace_stem,
            })
        } else {
            None
        };
        RenameOptions {
            find: self.find.clone(),
            replace: self.replace.clone(),
            ignore_case: self.ignore_case,
            prefix: self.prefix.clone(),
            suffix: self.suffix.clone(),
            case_mode: RenameCase::from_str_lossy(&self.case_mode),
            numbering,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenamePreviewEntryDto {
    pub original_name: String,
    pub new_name: String,
    pub changed: bool,
    pub conflict: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameDialogStateDto {
    pub item_count: usize,
    pub items: Vec<RenamePreviewEntryDto>,
    pub theme: String,
}

/// Return initial state for the **Batch Rename** dialog window.
#[tauri::command]
pub fn get_rename_dialog_state<R: Runtime>(app: AppHandle<R>) -> RenameDialogStateDto {
    let (inputs, theme) = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| {
            s.lock()
                .ok()
                .map(|g| (g.pending_rename_inputs.clone(), g.settings.theme.as_str().to_string()))
        })
        .unwrap_or_else(|| (Vec::new(), "system".to_string()));

    let preview = preview_batch_rename(&inputs, &RenameOptions::default());
    let items = preview
        .into_iter()
        .map(|e| RenamePreviewEntryDto {
            original_name: e.original_name,
            new_name: e.new_name,
            changed: e.changed,
            conflict: e.conflict,
        })
        .collect();

    RenameDialogStateDto {
        item_count: inputs.len(),
        items,
        theme,
    }
}

/// Compute live Batch Rename preview rows from the Rust engine.
#[tauri::command]
pub fn preview_rename_dialog<R: Runtime>(
    app: AppHandle<R>,
    options: RenameOptionsDto,
) -> Vec<RenamePreviewEntryDto> {
    let inputs = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| s.lock().ok().map(|g| g.pending_rename_inputs.clone()))
        .unwrap_or_default();

    preview_batch_rename(&inputs, &options.to_core())
        .into_iter()
        .map(|e| RenamePreviewEntryDto {
            original_name: e.original_name,
            new_name: e.new_name,
            changed: e.changed,
            conflict: e.conflict,
        })
        .collect()
}

/// Validate and execute the pending Batch Rename operation, saving a 1-step Undo record.
#[tauri::command]
pub async fn submit_rename_dialog<R: Runtime>(
    app: AppHandle<R>,
    options: RenameOptionsDto,
) -> Result<(), String> {
    let inputs = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| s.lock().ok().map(|g| g.pending_rename_inputs.clone()))
        .unwrap_or_default();

    if inputs.is_empty() {
        return Err("No items selected to rename.".to_string());
    }

    let core_opts = options.to_core();
    let preview = preview_batch_rename(&inputs, &core_opts);
    if let Some(conflict) = preview.iter().find_map(|e| e.conflict.as_deref()) {
        return Err(conflict.to_string());
    }
    let changed_count = preview.iter().filter(|e| e.changed).count();
    if changed_count == 0 {
        return Err("No filenames would change.".to_string());
    }

    let records = tauri::async_runtime::spawn_blocking(move || execute_batch_rename(&preview))
        .await
        .map_err(|e| format!("Rename task failed: {e}"))?
        .map_err(|e| e.to_string())?;

    let first_new_path = records.first().map(|r| r.to.to_string_lossy().into_owned());
    let first_name = records
        .first()
        .and_then(|r| r.to.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("renamed file")
        .to_string();
    let count = records.len();

    if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
        if let Ok(mut guard) = state.lock() {
            guard.pending_rename_inputs.clear();
            guard.last_rename_undo = Some(records);
        }
    }
    if let Some(win) = app.get_webview_window("rename") {
        let _ = win.hide();
    }

    let word = if count == 1 { "item" } else { "items" };
    let payload = ToastPayload {
        kind: "success".to_string(),
        title: format!("Renamed {count} {word}"),
        detail: if count == 1 {
            first_name
        } else {
            format!("{first_name} (+{} more)", count - 1)
        },
        theme: String::new(),
        reveal_path: first_new_path,
        persistent: false,
        action: None,
        undoable: true,
    };
    crate::record_recent_from_toast(&app, &payload);
    crate::show_toast(&app, payload);
    Ok(())
}

/// Revert the most recent Batch Rename operation using the stored 1-step Undo record.
#[tauri::command]
pub async fn undo_last_rename<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    let records = app
        .try_state::<std::sync::Mutex<crate::state::AppState>>()
        .and_then(|s| s.lock().ok().and_then(|mut g| g.last_rename_undo.take()));

    let Some(records) = records else {
        return Err("Nothing to undo.".to_string());
    };

    let restored = tauri::async_runtime::spawn_blocking(move || undo_batch_rename(&records))
        .await
        .map_err(|e| format!("Undo task failed: {e}"))?
        .map_err(|e| e.to_string())?;

    let word = if restored == 1 { "item" } else { "items" };
    crate::show_toast(
        &app,
        ToastPayload {
            kind: "success".to_string(),
            title: "Rename undone".to_string(),
            detail: format!("Restored {restored} {word}"),
            theme: String::new(),
            reveal_path: None,
            persistent: false,
            action: None,
            undoable: false,
        },
    );
    Ok(())
}

/// Clear pending Batch Rename selection and hide the dialog window.
#[tauri::command]
pub fn close_rename_dialog<R: Runtime>(app: AppHandle<R>) {
    if let Some(state) = app.try_state::<std::sync::Mutex<crate::state::AppState>>() {
        if let Ok(mut guard) = state.lock() {
            guard.pending_rename_inputs.clear();
        }
    }
    if let Some(win) = app.get_webview_window("rename") {
        let _ = win.hide();
    }
}

/// Begin dragging the frameless Batch Rename dialog window.
#[tauri::command]
pub fn drag_rename_dialog<R: Runtime>(app: AppHandle<R>) {
    if let Some(win) = app.get_webview_window("rename") {
        let _ = win.start_dragging();
    }
}

/// Called by the Toast WebView once its fade-out animation completes.
#[tauri::command]
pub fn hide_toast<R: Runtime>(app: AppHandle<R>) {
    crate::mark_toast_hidden();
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

    #[test]
    fn updater_pubkey_and_semver_parse_cleanly() {
        let pk = decode_updater_pubkey().expect("embedded minisign pubkey must decode");
        let _ = pk;
        assert_eq!(parse_semver("v0.6.0"), Some((0, 6, 0)));
        assert_eq!(parse_semver("1.2.3"), Some((1, 2, 3)));
        assert!(parse_semver("v0.5.0").unwrap() < parse_semver("v0.6.0").unwrap());
    }

    #[test]
    fn archive_and_folder_slots_include_extract_to_and_compress_dialog() {
        let dir = std::env::temp_dir().join("fw_app_commands_slots_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let zip_path = dir.join("sample.zip");
        let a_txt = dir.join("a.txt");
        let b_txt = dir.join("b.txt");
        let exe_path = dir.join("setup.exe");
        for p in [&zip_path, &a_txt, &b_txt, &exe_path] {
            std::fs::write(p, b"demo").unwrap();
        }

        let zip_file = vec![zip_path];
        let single_zip = available_category_slots(&zip_file, &[], &zip_file, &[]);
        assert_eq!(single_zip.len(), 2);
        assert_eq!(single_zip[0].category, WheelCategory::Extract);
        assert_eq!(
            single_zip[0].actions,
            vec![
                WheelAction::ExtractToFolder,
                WheelAction::ExtractHere,
                WheelAction::ExtractTo
            ]
        );
        assert_eq!(single_zip[1].category, WheelCategory::Tools);
        assert_eq!(
            single_zip[1].actions,
            vec![WheelAction::CopyPath, WheelAction::CopySha256]
        );

        let two_files = vec![a_txt, b_txt];
        let merge_only = available_category_slots(&two_files, &[], &[], &[]);
        assert_eq!(merge_only.len(), 2);
        assert_eq!(merge_only[0].category, WheelCategory::Tools);
        assert_eq!(
            merge_only[0].actions,
            vec![
                WheelAction::BatchRenameDialog,
                WheelAction::CopyPath,
                WheelAction::CopySha256
            ]
        );
        assert_eq!(merge_only[1].category, WheelCategory::Archive);
        assert_eq!(
            merge_only[1].actions,
            vec![WheelAction::MergeZip, WheelAction::CompressDialog]
        );
        assert_eq!(WheelAction::MergeZip.label(), "ZIP Here");
        assert_eq!(WheelAction::CompressDialog.label(), "Compress…");
        assert_eq!(WheelAction::ExtractTo.label(), "Extract To…");
        assert_eq!(WheelAction::BatchRenameDialog.label(), "Rename…");

        // Option A: single generic file opens Tools + Archive.
        let single_exe = vec![exe_path];
        let single_generic = available_category_slots(&single_exe, &[], &[], &[]);
        assert_eq!(single_generic.len(), 2);
        assert_eq!(single_generic[0].category, WheelCategory::Tools);
        assert_eq!(
            single_generic[0].actions,
            vec![WheelAction::CopyPath, WheelAction::CopySha256]
        );
        assert_eq!(single_generic[1].category, WheelCategory::Archive);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
