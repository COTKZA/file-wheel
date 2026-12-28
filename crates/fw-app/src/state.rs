use std::f64::consts::PI;
use std::path::PathBuf;

use fw_win32::clamp_hold_threshold_ms;
use serde::{Deserialize, Serialize};

use crate::commands::{WheelAction, WheelCategory};

/// Logical pixel radius of the center cancel zone on the radial wheel.
pub const WHEEL_DEADZONE_LOGICAL_PX: f64 = 54.0;

/// Logical pixel boundary between the inner main category ring and the outer sub-menu ring.
pub const WHEEL_OUTER_RING_START_PX: f64 = 126.0;

/// Logical width/height of the transparent radial wheel overlay window.
pub const WHEEL_WINDOW_LOGICAL_SIZE: f64 = 520.0;

/// Logical pixel breathing margin kept inside monitor work areas when clamping the wheel.
pub const WHEEL_EDGE_MARGIN_LOGICAL_PX: f64 = 8.0;

/// Minimum cursor movement (in logical pixels) required before a clamped wheel executes on release.
pub const CLAMPED_RELEASE_MOVE_THRESHOLD_PX: f64 = 8.0;

/// Small forgiveness margin (in radians) at the outer fan edges so fast flicks feel crisp.
const FAN_EDGE_MARGIN_RAD: f64 = 0.22;

/// Default right-click hold threshold in milliseconds.
pub const DEFAULT_HOLD_DELAY_MS: u64 = 250;

/// Default JPEG/PDF compression quality percentage.
pub const DEFAULT_OUTPUT_QUALITY: u8 = 90;

/// Clamped physical placement of the radial wheel window and its synced visual center.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClampedWheelPlacement {
    pub window_x: i32,
    pub window_y: i32,
    pub center_x: i32,
    pub center_y: i32,
    pub was_clamped: bool,
}

/// Clamp a `win_size × win_size` radial wheel inside a monitor's physical work area
/// `(area_x, area_y, area_w, area_h)` while keeping `margin_px` breathing room.
///
/// Supports negative-coordinate secondary monitors and centers cleanly if a monitor's
/// usable area is smaller than the wheel window.
#[allow(clippy::too_many_arguments)]
pub fn clamp_wheel_to_work_area(
    cursor_x: i32,
    cursor_y: i32,
    win_size: i32,
    area_x: i32,
    area_y: i32,
    area_w: i32,
    area_h: i32,
    margin_px: i32,
) -> ClampedWheelPlacement {
    let half = win_size / 2;
    let ideal_x = cursor_x - half;
    let ideal_y = cursor_y - half;

    let min_x = area_x + margin_px;
    let max_x = area_x + area_w - win_size - margin_px;
    let window_x = if min_x > max_x {
        area_x + (area_w - win_size) / 2
    } else {
        ideal_x.clamp(min_x, max_x)
    };

    let min_y = area_y + margin_px;
    let max_y = area_y + area_h - win_size - margin_px;
    let window_y = if min_y > max_y {
        area_y + (area_h - win_size) / 2
    } else {
        ideal_y.clamp(min_y, max_y)
    };

    ClampedWheelPlacement {
        window_x,
        window_y,
        center_x: window_x + half,
        center_y: window_y + half,
        was_clamped: window_x != ideal_x || window_y != ideal_y,
    }
}

/// Appearance theme mode for File Wheel's achromatic Liquid Glass overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemeMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "dark" => Self::Dark,
            "light" => Self::Light,
            _ => Self::System,
        }
    }
}

/// Destination behavior for converted, resized, merged, and extracted files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputLocation {
    #[default]
    #[serde(alias = "subfolder")]
    SameFolder,
    CustomFolder,
}

impl OutputLocation {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SameFolder => "sameFolder",
            Self::CustomFolder => "customFolder",
        }
    }

    pub fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "customfolder" | "custom" => Self::CustomFolder,
            _ => Self::SameFolder,
        }
    }
}

/// Normalize JPEG/PDF compression quality to one of the supported presets (`80`, `90`, `100`).
pub fn normalize_output_quality(quality: u8) -> u8 {
    if quality <= 85 {
        80
    } else if quality <= 94 {
        90
    } else {
        100
    }
}

/// Trim whitespace and remove any Windows `\\?\` verbatim prefix from a custom output directory path.
pub fn sanitize_custom_dir(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed
        .strip_prefix(r"\\?\")
        .unwrap_or(trimmed)
        .trim()
        .to_string()
}

/// Maximum number of recent completed actions persisted in `history.json`.
pub const MAX_RECENT_ITEMS: usize = 5;

/// A single completed File Wheel action displayed in the Settings **Recent** tab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentItem {
    pub title: String,
    pub detail: String,
    pub path: String,
    pub timestamp_epoch: u64,
}

/// Insert `item` at the front of `list` (removing duplicates of the same path) and cap at `MAX_RECENT_ITEMS`.
pub fn push_recent_item(list: &mut Vec<RecentItem>, item: RecentItem) {
    list.retain(|existing| existing.path != item.path);
    list.insert(0, item);
    list.truncate(MAX_RECENT_ITEMS);
}

/// Persisted user preferences stored in `<app_config_dir>/settings.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserSettings {
    pub theme: ThemeMode,
    pub hold_delay_ms: u64,
    pub output_quality: u8,
    pub output_location: OutputLocation,
    pub output_custom_dir: String,
    pub recycle_originals: bool,
    pub auto_check_updates: bool,
    pub last_update_check_epoch: u64,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            hold_delay_ms: DEFAULT_HOLD_DELAY_MS,
            output_quality: DEFAULT_OUTPUT_QUALITY,
            output_location: OutputLocation::SameFolder,
            output_custom_dir: String::new(),
            recycle_originals: false,
            auto_check_updates: false,
            last_update_check_epoch: 0,
        }
    }
}

impl UserSettings {
    /// Enforce safe bounds on every persisted setting field.
    pub fn sanitized(mut self) -> Self {
        self.hold_delay_ms = clamp_hold_threshold_ms(self.hold_delay_ms);
        self.output_quality = normalize_output_quality(self.output_quality);
        self.output_custom_dir = sanitize_custom_dir(&self.output_custom_dir);
        self
    }
}

/// Geometry and action list for a single primary category sector on the radial wheel.
///
/// Angles use SVG / Windows screen space (`0` = right, `π/2` = down, `π` = left, `-π/2` = up).
#[derive(Debug, Clone)]
pub struct WheelCategorySlot {
    pub category: WheelCategory,
    pub actions: Vec<WheelAction>,
    pub center_angle_rad: f64,
    pub inner_start_rad: f64,
    pub inner_end_rad: f64,
    pub fan_span_rad: f64,
    pub fan_clockwise: bool,
    pub hint: &'static str,
}

/// Resolved hover state for the two-ring concentric radial wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WheelHoverState {
    pub active_category: Option<WheelCategory>,
    pub hovered_sub_index: Option<usize>,
}

/// In-memory payload backing the Solid Monochrome **Compress / Unlock** dialog window.
///
/// Never serialized or persisted to disk so passwords never touch storage.
#[derive(Debug, Clone)]
pub enum PendingArchiveDialog {
    Compress {
        inputs: Vec<PathBuf>,
        default_dir: PathBuf,
        default_name: String,
        selection_summary: String,
    },
    Unlock {
        archive: PathBuf,
        mode: fw_converter::ExtractMode,
        output_dir: Option<PathBuf>,
        dest_display: String,
        remaining_archives: Vec<PathBuf>,
    },
}

/// Shared runtime state for the File Wheel app.
#[derive(Debug, Default)]
pub struct AppState {
    pub paused: bool,
    pub settings: UserSettings,
    pub active_files: Vec<PathBuf>,
    pub active_images: Vec<PathBuf>,
    pub active_archives: Vec<PathBuf>,
    pub active_pdfs: Vec<PathBuf>,
    pub has_dirs: bool,
    pub category_slots: Vec<WheelCategorySlot>,
    pub recent_history: Vec<RecentItem>,
    pub pending_archive_dialog: Option<PendingArchiveDialog>,
    pub pending_rename_inputs: Vec<PathBuf>,
    pub last_rename_undo: Option<Vec<fw_converter::RenameRecord>>,
    pub last_wheel_point: Option<(i32, i32)>,
    pub click_pos: Option<(i32, i32)>,
    pub origin_pos: Option<(i32, i32)>,
    pub origin_scale: f64,
    pub was_clamped: bool,
    pub has_moved_since_open: bool,
    pub hover: WheelHoverState,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear_session(&mut self) {
        self.active_files.clear();
        self.active_images.clear();
        self.active_archives.clear();
        self.active_pdfs.clear();
        self.has_dirs = false;
        self.category_slots.clear();
        self.click_pos = None;
        self.origin_pos = None;
        self.origin_scale = 1.0;
        self.was_clamped = false;
        self.has_moved_since_open = false;
        self.hover = WheelHoverState::default();
    }

    pub fn slot_for(&self, category: WheelCategory) -> Option<&WheelCategorySlot> {
        self.category_slots
            .iter()
            .find(|slot| slot.category == category)
    }
}

/// Normalize signed angular difference `a - b` into `(-π, π]`.
pub fn angle_diff(a: f64, b: f64) -> f64 {
    let mut d = (a - b) % (2.0 * PI);
    if d <= -PI {
        d += 2.0 * PI;
    } else if d > PI {
        d -= 2.0 * PI;
    }
    d
}

fn resolve_sub_index(cursor_angle: f64, slot: &WheelCategorySlot) -> Option<usize> {
    if slot.actions.is_empty() {
        return None;
    }
    let delta = angle_diff(cursor_angle, slot.center_angle_rad);
    let half_span = slot.fan_span_rad / 2.0;
    if delta.abs() > half_span + FAN_EDGE_MARGIN_RAD {
        return None;
    }
    let rel = if slot.fan_clockwise { delta } else { -delta };
    let clamped = rel.clamp(-half_span, half_span);
    let normalized = (clamped + half_span) / slot.fan_span_rad;
    let idx = ((normalized * slot.actions.len() as f64).floor() as usize)
        .min(slot.actions.len() - 1);
    Some(idx)
}

fn nearest_slot(cursor_angle: f64, slots: &[WheelCategorySlot]) -> Option<&WheelCategorySlot> {
    if slots.is_empty() {
        return None;
    }
    if slots.len() == 1 {
        return Some(&slots[0]);
    }
    slots.iter().min_by(|a, b| {
        let da = angle_diff(cursor_angle, a.center_angle_rad).abs();
        let db = angle_diff(cursor_angle, b.center_angle_rad).abs();
        da.total_cmp(&db)
    })
}

/// Resolve which main category (inner ring) and sub-item (outer fan) are hovered
/// for logical cursor offset `(dx, dy)` from the wheel center.
///
/// Uses sticky active-category hysteresis when moving through the outer ring so
/// sweeping diagonally toward the first/last item of an expanded fan never collapses it.
pub fn resolve_radial_hover(
    dx: f64,
    dy: f64,
    slots: &[WheelCategorySlot],
    prev: WheelHoverState,
) -> WheelHoverState {
    if slots.is_empty() {
        return WheelHoverState::default();
    }

    let dist = (dx * dx + dy * dy).sqrt();
    if dist < WHEEL_DEADZONE_LOGICAL_PX {
        return WheelHoverState::default();
    }

    let cursor_angle = dy.atan2(dx);

    if dist < WHEEL_OUTER_RING_START_PX {
        let Some(slot) = nearest_slot(cursor_angle, slots) else {
            return WheelHoverState::default();
        };
        return WheelHoverState {
            active_category: Some(slot.category),
            hovered_sub_index: None,
        };
    }

    // Sticky Active Category Hysteresis: if already expanded in the outer ring,
    // keep that category locked while the cursor stays inside its expanded fan arc.
    if let Some(prev_cat) = prev.active_category {
        if let Some(sticky_slot) = slots.iter().find(|s| s.category == prev_cat) {
            let delta = angle_diff(cursor_angle, sticky_slot.center_angle_rad);
            if delta.abs() <= sticky_slot.fan_span_rad / 2.0 + FAN_EDGE_MARGIN_RAD {
                return WheelHoverState {
                    active_category: Some(sticky_slot.category),
                    hovered_sub_index: resolve_sub_index(cursor_angle, sticky_slot),
                };
            }
        }
    }

    let Some(slot) = nearest_slot(cursor_angle, slots) else {
        return WheelHoverState::default();
    };
    WheelHoverState {
        active_category: Some(slot.category),
        hovered_sub_index: resolve_sub_index(cursor_angle, slot),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fw_converter::{ImageFormat, ResizePreset};

    fn three_category_slots() -> Vec<WheelCategorySlot> {
        let deg = PI / 180.0;
        vec![
            WheelCategorySlot {
                category: WheelCategory::Resize,
                actions: vec![
                    WheelAction::Resize(ResizePreset::Half),
                    WheelAction::Resize(ResizePreset::Max1920),
                    WheelAction::Resize(ResizePreset::Max1080),
                ],
                center_angle_rad: -PI / 2.0,
                inner_start_rad: -5.0 * PI / 6.0,
                inner_end_rad: -PI / 6.0,
                fan_span_rad: 120.0 * deg,
                fan_clockwise: true,
                hint: "Slide up",
            },
            WheelCategorySlot {
                category: WheelCategory::Convert,
                actions: vec![
                    WheelAction::Convert(ImageFormat::Jpg),
                    WheelAction::Convert(ImageFormat::Webp),
                    WheelAction::Convert(ImageFormat::Pdf),
                    WheelAction::Convert(ImageFormat::Ico),
                    WheelAction::Convert(ImageFormat::Bmp),
                ],
                center_angle_rad: 5.0 * PI / 6.0,
                inner_start_rad: PI / 2.0,
                inner_end_rad: 7.0 * PI / 6.0,
                fan_span_rad: 156.0 * deg,
                fan_clockwise: false,
                hint: "Slide left",
            },
            WheelCategorySlot {
                category: WheelCategory::Merge,
                actions: vec![WheelAction::MergePdf, WheelAction::MergeZip],
                center_angle_rad: PI / 6.0,
                inner_start_rad: -PI / 6.0,
                inner_end_rad: PI / 2.0,
                fan_span_rad: 104.0 * deg,
                fan_clockwise: true,
                hint: "Slide right",
            },
        ]
    }

    fn two_category_zip_slots() -> Vec<WheelCategorySlot> {
        let deg = PI / 180.0;
        vec![
            WheelCategorySlot {
                category: WheelCategory::Extract,
                actions: vec![
                    WheelAction::ExtractToFolder,
                    WheelAction::ExtractHere,
                    WheelAction::ExtractTo,
                ],
                center_angle_rad: PI,
                inner_start_rad: PI / 2.0,
                inner_end_rad: 3.0 * PI / 2.0,
                fan_span_rad: 120.0 * deg,
                fan_clockwise: false,
                hint: "Slide left",
            },
            WheelCategorySlot {
                category: WheelCategory::Merge,
                actions: vec![WheelAction::MergeZip, WheelAction::CompressDialog],
                center_angle_rad: 0.0,
                inner_start_rad: -PI / 2.0,
                inner_end_rad: PI / 2.0,
                fan_span_rad: 104.0 * deg,
                fan_clockwise: true,
                hint: "Slide right",
            },
        ]
    }

    fn single_extract_slot() -> Vec<WheelCategorySlot> {
        let deg = PI / 180.0;
        vec![WheelCategorySlot {
            category: WheelCategory::Extract,
            actions: vec![
                WheelAction::ExtractToFolder,
                WheelAction::ExtractHere,
                WheelAction::ExtractTo,
            ],
            center_angle_rad: 0.0,
            inner_start_rad: -PI / 2.0,
            inner_end_rad: PI / 2.0,
            fan_span_rad: 120.0 * deg,
            fan_clockwise: true,
            hint: "Slide right",
        }]
    }

    #[test]
    fn center_deadzone_cancels_cleanly() {
        let slots = three_category_slots();
        let hit = resolve_radial_hover(10.0, -15.0, &slots, WheelHoverState::default());
        assert_eq!(hit, WheelHoverState::default());
    }

    #[test]
    fn three_category_inner_ring_selects_resize_convert_and_merge() {
        let slots = three_category_slots();
        let top = resolve_radial_hover(0.0, -90.0, &slots, WheelHoverState::default());
        assert_eq!(top.active_category, Some(WheelCategory::Resize));
        assert_eq!(top.hovered_sub_index, None);

        let left = resolve_radial_hover(-90.0, 20.0, &slots, WheelHoverState::default());
        assert_eq!(left.active_category, Some(WheelCategory::Convert));
        assert_eq!(left.hovered_sub_index, None);

        let right = resolve_radial_hover(90.0, 20.0, &slots, WheelHoverState::default());
        assert_eq!(right.active_category, Some(WheelCategory::Merge));
        assert_eq!(right.hovered_sub_index, None);
    }

    #[test]
    fn three_category_outer_fans_resolve_resize_and_merge_items() {
        let slots = three_category_slots();

        // Top Resize fan: left = 50%, center = 1920 px, right = 1080 px
        let resize_prev = WheelHoverState {
            active_category: Some(WheelCategory::Resize),
            hovered_sub_index: None,
        };
        let r_left = resolve_radial_hover(-110.0, -150.0, &slots, resize_prev);
        assert_eq!(r_left.active_category, Some(WheelCategory::Resize));
        assert_eq!(r_left.hovered_sub_index, Some(0));

        let r_mid = resolve_radial_hover(0.0, -180.0, &slots, resize_prev);
        assert_eq!(r_mid.hovered_sub_index, Some(1));

        let r_right = resolve_radial_hover(110.0, -150.0, &slots, resize_prev);
        assert_eq!(r_right.hovered_sub_index, Some(2));

        // Lower-right Merge fan: upper = Merge PDF, lower = Merge ZIP
        let merge_prev = WheelHoverState {
            active_category: Some(WheelCategory::Merge),
            hovered_sub_index: None,
        };
        let m_pdf = resolve_radial_hover(180.0, 10.0, &slots, merge_prev);
        assert_eq!(m_pdf.active_category, Some(WheelCategory::Merge));
        assert_eq!(m_pdf.hovered_sub_index, Some(0));

        let m_zip = resolve_radial_hover(80.0, 165.0, &slots, merge_prev);
        assert_eq!(m_zip.active_category, Some(WheelCategory::Merge));
        assert_eq!(m_zip.hovered_sub_index, Some(1));
    }

    #[test]
    fn sticky_hysteresis_keeps_convert_locked_during_diagonal_sweep() {
        let slots = three_category_slots();
        let convert_active = WheelHoverState {
            active_category: Some(WheelCategory::Convert),
            hovered_sub_index: Some(1),
        };
        // 220° lies inside Resize's inner sector (210°..330°), but stays inside Convert's
        // expanded outer fan (72°..228°). Sticky hysteresis must keep Convert locked on index 0.
        let angle = 220.0_f64 * PI / 180.0;
        let hit = resolve_radial_hover(180.0 * angle.cos(), 180.0 * angle.sin(), &slots, convert_active);
        assert_eq!(hit.active_category, Some(WheelCategory::Convert));
        assert_eq!(hit.hovered_sub_index, Some(0));
    }

    #[test]
    fn two_category_and_single_extract_wheels_work() {
        let zip2 = two_category_zip_slots();
        let ex_prev = WheelHoverState {
            active_category: Some(WheelCategory::Extract),
            hovered_sub_index: None,
        };
        let to_folder = resolve_radial_hover(-170.0, -95.0, &zip2, ex_prev);
        assert_eq!(to_folder.active_category, Some(WheelCategory::Extract));
        assert_eq!(to_folder.hovered_sub_index, Some(0));

        let here = resolve_radial_hover(-180.0, 0.0, &zip2, ex_prev);
        assert_eq!(here.hovered_sub_index, Some(1));

        let pick_dest = resolve_radial_hover(-170.0, 95.0, &zip2, ex_prev);
        assert_eq!(pick_dest.hovered_sub_index, Some(2));

        let single = single_extract_slot();
        let inner = resolve_radial_hover(-80.0, 0.0, &single, WheelHoverState::default());
        assert_eq!(inner.active_category, Some(WheelCategory::Extract));
        assert_eq!(inner.hovered_sub_index, None);

        let outer_top = resolve_radial_hover(170.0, -95.0, &single, inner);
        assert_eq!(outer_top.hovered_sub_index, Some(0));

        let outer_bottom = resolve_radial_hover(170.0, 95.0, &single, inner);
        assert_eq!(outer_bottom.hovered_sub_index, Some(2));
    }

    #[test]
    fn theme_mode_round_trips_and_defaults_to_system() {
        assert_eq!(ThemeMode::from_str_lossy("dark"), ThemeMode::Dark);
        assert_eq!(ThemeMode::from_str_lossy(" LIGHT \n"), ThemeMode::Light);
        assert_eq!(ThemeMode::from_str_lossy("system"), ThemeMode::System);
        assert_eq!(ThemeMode::from_str_lossy("unknown"), ThemeMode::System);
    }

    #[test]
    fn clamp_wheel_keeps_interior_cursor_unclamped() {
        let p = clamp_wheel_to_work_area(960, 520, 520, 0, 0, 1920, 1040, 8);
        assert!(!p.was_clamped);
        assert_eq!((p.window_x, p.window_y), (700, 260));
        assert_eq!((p.center_x, p.center_y), (960, 520));
    }

    #[test]
    fn clamp_wheel_clamps_all_four_edges_with_margin() {
        let top_left = clamp_wheel_to_work_area(20, 15, 520, 0, 0, 1920, 1040, 8);
        assert!(top_left.was_clamped);
        assert_eq!((top_left.window_x, top_left.window_y), (8, 8));
        assert_eq!((top_left.center_x, top_left.center_y), (268, 268));

        let bottom_right = clamp_wheel_to_work_area(1910, 1035, 520, 0, 0, 1920, 1040, 8);
        assert!(bottom_right.was_clamped);
        assert_eq!((bottom_right.window_x, bottom_right.window_y), (1392, 512));
        assert_eq!((bottom_right.center_x, bottom_right.center_y), (1652, 772));
    }

    #[test]
    fn clamp_wheel_handles_negative_secondary_monitor_and_small_screen() {
        let neg = clamp_wheel_to_work_area(-1910, 500, 520, -1920, 0, 1920, 1040, 8);
        assert!(neg.was_clamped);
        assert_eq!(neg.window_x, -1912);
        assert_eq!(neg.center_x, -1652);

        let small = clamp_wheel_to_work_area(50, 50, 520, 0, 0, 400, 300, 8);
        assert!(small.was_clamped);
        assert_eq!((small.window_x, small.window_y), (-60, -110));
        assert_eq!((small.center_x, small.center_y), (200, 150));
    }

    #[test]
    fn user_settings_sanitizes_and_round_trips_partial_json() {
        assert_eq!(normalize_output_quality(10), 80);
        assert_eq!(normalize_output_quality(80), 80);
        assert_eq!(normalize_output_quality(90), 90);
        assert_eq!(normalize_output_quality(95), 100);
        assert_eq!(normalize_output_quality(100), 100);
        assert_eq!(
            OutputLocation::from_str_lossy("customFolder"),
            OutputLocation::CustomFolder
        );
        assert_eq!(
            OutputLocation::from_str_lossy("subfolder"),
            OutputLocation::SameFolder
        );
        assert_eq!(
            sanitize_custom_dir(r" \\?\D:\Exports\File Wheel "),
            r"D:\Exports\File Wheel"
        );

        let parsed: UserSettings = serde_json::from_str(
            r#"{"holdDelayMs": 999, "outputQuality": 82, "outputLocation": "subfolder", "outputSubfolder": "../Out/", "outputCustomDir": "\\\\?\\D:\\Exports"}"#,
        )
        .unwrap();
        let clean = parsed.sanitized();
        assert_eq!(clean.theme, ThemeMode::System);
        assert_eq!(clean.hold_delay_ms, 500);
        assert_eq!(clean.output_quality, 80);
        assert_eq!(clean.output_location, OutputLocation::SameFolder);
        assert_eq!(clean.output_custom_dir, r"D:\Exports");
        assert!(!clean.recycle_originals);
        assert!(!clean.auto_check_updates);
        assert_eq!(clean.last_update_check_epoch, 0);
    }

    #[test]
    fn recent_history_caps_at_five_and_deduplicates_paths() {
        let mut list = Vec::new();
        for i in 1..=7 {
            push_recent_item(
                &mut list,
                RecentItem {
                    title: format!("Job {i}"),
                    detail: format!("file_{i}.png"),
                    path: format!(r"C:\Temp\file_{i}.png"),
                    timestamp_epoch: i,
                },
            );
        }
        assert_eq!(list.len(), MAX_RECENT_ITEMS);
        assert_eq!(list[0].title, "Job 7");
        assert_eq!(list[4].title, "Job 3");

        // Re-adding an existing path moves it to the top without increasing length.
        push_recent_item(
            &mut list,
            RecentItem {
                title: "Job 3 again".to_string(),
                detail: "file_3.png".to_string(),
                path: r"C:\Temp\file_3.png".to_string(),
                timestamp_epoch: 99,
            },
        );
        assert_eq!(list.len(), MAX_RECENT_ITEMS);
        assert_eq!(list[0].title, "Job 3 again");
    }

    #[test]
    fn four_category_cardinal_wheel_handles_privacy_and_sticky_sweep() {
        let deg = PI / 180.0;
        let slots = vec![
            WheelCategorySlot {
                category: WheelCategory::Resize,
                actions: vec![
                    WheelAction::Resize(ResizePreset::Half),
                    WheelAction::Resize(ResizePreset::Max1920),
                    WheelAction::Resize(ResizePreset::Max1080),
                ],
                center_angle_rad: -PI / 2.0,
                inner_start_rad: -3.0 * PI / 4.0,
                inner_end_rad: -PI / 4.0,
                fan_span_rad: 120.0 * deg,
                fan_clockwise: true,
                hint: "Slide up",
            },
            WheelCategorySlot {
                category: WheelCategory::Convert,
                actions: vec![
                    WheelAction::Convert(ImageFormat::Jpg),
                    WheelAction::Convert(ImageFormat::Webp),
                    WheelAction::Convert(ImageFormat::Pdf),
                    WheelAction::Convert(ImageFormat::Ico),
                    WheelAction::Convert(ImageFormat::Bmp),
                ],
                center_angle_rad: PI,
                inner_start_rad: 3.0 * PI / 4.0,
                inner_end_rad: 5.0 * PI / 4.0,
                fan_span_rad: 156.0 * deg,
                fan_clockwise: false,
                hint: "Slide left",
            },
            WheelCategorySlot {
                category: WheelCategory::Merge,
                actions: vec![WheelAction::MergePdf, WheelAction::MergeZip],
                center_angle_rad: 0.0,
                inner_start_rad: -PI / 4.0,
                inner_end_rad: PI / 4.0,
                fan_span_rad: 104.0 * deg,
                fan_clockwise: true,
                hint: "Slide right",
            },
            WheelCategorySlot {
                category: WheelCategory::Tools,
                actions: vec![WheelAction::StripExif],
                center_angle_rad: PI / 2.0,
                inner_start_rad: PI / 4.0,
                inner_end_rad: 3.0 * PI / 4.0,
                fan_span_rad: 84.0 * deg,
                fan_clockwise: true,
                hint: "Slide down",
            },
        ];

        let down_inner = resolve_radial_hover(0.0, 90.0, &slots, WheelHoverState::default());
        assert_eq!(down_inner.active_category, Some(WheelCategory::Tools));
        assert_eq!(down_inner.hovered_sub_index, None);

        let down_outer = resolve_radial_hover(0.0, 180.0, &slots, down_inner);
        assert_eq!(down_outer.active_category, Some(WheelCategory::Tools));
        assert_eq!(down_outer.hovered_sub_index, Some(0));

        // Diagonal sweep into upper-left corner of Convert (240° = -120°) stays locked on Convert.
        let convert_active = WheelHoverState {
            active_category: Some(WheelCategory::Convert),
            hovered_sub_index: Some(1),
        };
        let a = 240.0_f64 * deg;
        let hit = resolve_radial_hover(180.0 * a.cos(), 180.0 * a.sin(), &slots, convert_active);
        assert_eq!(hit.active_category, Some(WheelCategory::Convert));
        assert_eq!(hit.hovered_sub_index, Some(0));
    }
}
