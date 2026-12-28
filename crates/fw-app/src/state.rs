use std::path::PathBuf;

use crate::commands::{WheelAction, WheelCategory};

/// Logical pixel radius of the center cancel zone on the radial wheel.
pub const WHEEL_DEADZONE_LOGICAL_PX: f64 = 54.0;

/// Logical pixel boundary between the inner main category ring and the outer sub-menu ring.
pub const WHEEL_OUTER_RING_START_PX: f64 = 126.0;

/// Logical width/height of the transparent radial wheel overlay window.
pub const WHEEL_WINDOW_LOGICAL_SIZE: f64 = 520.0;

/// Angular span (in radians) for the Convert sub-menu fan on the left side (168 degrees).
pub const CONVERT_FAN_SPAN_RAD: f64 = 168.0_f64 * std::f64::consts::PI / 180.0;

/// Angular span (in radians) for the Merge sub-menu fan on the right side (96 degrees for 2 items).
pub const MERGE_FAN_SPAN_2_RAD: f64 = 96.0_f64 * std::f64::consts::PI / 180.0;

/// Angular span (in radians) for a single-item Merge sub-menu fan on the right side (60 degrees).
pub const MERGE_FAN_SPAN_1_RAD: f64 = 60.0_f64 * std::f64::consts::PI / 180.0;

/// Small forgiveness margin (in radians) at the outer fan edges so fast flicks feel crisp.
const FAN_EDGE_MARGIN_RAD: f64 = 0.22;

/// Appearance theme mode for File Wheel's achromatic Liquid Glass overlays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

/// Resolved hover state for the two-ring concentric radial wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WheelHoverState {
    pub active_category: Option<WheelCategory>,
    pub hovered_sub_index: Option<usize>,
}

/// Shared runtime state for the File Wheel app.
#[derive(Debug, Default)]
pub struct AppState {
    pub paused: bool,
    pub theme_mode: ThemeMode,
    pub active_files: Vec<PathBuf>,
    pub active_images: Vec<PathBuf>,
    pub convert_actions: Vec<WheelAction>,
    pub merge_actions: Vec<WheelAction>,
    pub origin_pos: Option<(i32, i32)>,
    pub hover: WheelHoverState,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear_session(&mut self) {
        self.active_files.clear();
        self.active_images.clear();
        self.convert_actions.clear();
        self.merge_actions.clear();
        self.origin_pos = None;
        self.hover = WheelHoverState::default();
    }

    pub fn actions_for(&self, category: WheelCategory) -> &[WheelAction] {
        match category {
            WheelCategory::Convert => &self.convert_actions,
            WheelCategory::Merge => &self.merge_actions,
        }
    }
}

/// Resolve which main category (inner ring) and sub-item (outer side fan) are hovered
/// for logical cursor offset `(dx, dy)` from the wheel center.
///
/// - `r < 54px`: Center cancel zone (`active_category = None`, `hovered_sub_index = None`).
/// - `54px <= r < 126px`: Inner category ring — selects **Convert** (left) or **Merge** (right)
///   so its sub-menu fans out right beside it, without selecting an executable action yet.
/// - `r >= 126px`: Outer sub-menu ring — resolves the exact sub-item inside the active category's fan.
pub fn resolve_two_ring_hover(
    dx: f64,
    dy: f64,
    convert_count: usize,
    merge_count: usize,
) -> WheelHoverState {
    let has_convert = convert_count > 0;
    let has_merge = merge_count > 0;

    if !has_convert && !has_merge {
        return WheelHoverState::default();
    }

    let dist = (dx * dx + dy * dy).sqrt();
    if dist < WHEEL_DEADZONE_LOGICAL_PX {
        return WheelHoverState::default();
    }

    let active_category = match (has_convert, has_merge) {
        (true, true) => {
            if dx < 0.0 {
                WheelCategory::Convert
            } else {
                WheelCategory::Merge
            }
        }
        (true, false) => WheelCategory::Convert,
        (false, true) => WheelCategory::Merge,
        (false, false) => return WheelHoverState::default(),
    };

    if dist < WHEEL_OUTER_RING_START_PX {
        return WheelHoverState {
            active_category: Some(active_category),
            hovered_sub_index: None,
        };
    }

    let (count, rel_angle, span) = match active_category {
        WheelCategory::Convert => {
            // Left half: atan2(dy, -dx) runs smoothly from negative (top-left) through 0 (left) to positive (bottom-left).
            (convert_count, dy.atan2(-dx), CONVERT_FAN_SPAN_RAD)
        }
        WheelCategory::Merge => {
            // Right half: atan2(dy, dx) runs smoothly from negative (top-right) through 0 (right) to positive (bottom-right).
            let span = if merge_count <= 1 {
                MERGE_FAN_SPAN_1_RAD
            } else {
                MERGE_FAN_SPAN_2_RAD
            };
            (merge_count, dy.atan2(dx), span)
        }
    };

    let half_span = span / 2.0;
    if rel_angle.abs() > half_span + FAN_EDGE_MARGIN_RAD {
        return WheelHoverState {
            active_category: Some(active_category),
            hovered_sub_index: None,
        };
    }

    let clamped = rel_angle.clamp(-half_span, half_span);
    let normalized = (clamped + half_span) / span; // 0.0 (top) .. 1.0 (bottom)
    let idx = ((normalized * count as f64).floor() as usize).min(count - 1);

    WheelHoverState {
        active_category: Some(active_category),
        hovered_sub_index: Some(idx),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_deadzone_cancels_cleanly() {
        let hit = resolve_two_ring_hover(10.0, -15.0, 5, 2);
        assert_eq!(hit, WheelHoverState::default());
    }

    #[test]
    fn inner_ring_expands_category_without_selecting_action() {
        let left = resolve_two_ring_hover(-90.0, 0.0, 5, 2);
        assert_eq!(left.active_category, Some(WheelCategory::Convert));
        assert_eq!(left.hovered_sub_index, None);

        let right = resolve_two_ring_hover(90.0, 0.0, 5, 2);
        assert_eq!(right.active_category, Some(WheelCategory::Merge));
        assert_eq!(right.hovered_sub_index, None);
    }

    #[test]
    fn outer_left_ring_selects_convert_items_top_to_bottom() {
        let mid = resolve_two_ring_hover(-180.0, 0.0, 5, 2);
        assert_eq!(mid.active_category, Some(WheelCategory::Convert));
        assert_eq!(mid.hovered_sub_index, Some(2));

        let top = resolve_two_ring_hover(-100.0, -160.0, 5, 2);
        assert_eq!(top.active_category, Some(WheelCategory::Convert));
        assert_eq!(top.hovered_sub_index, Some(0));

        let bottom = resolve_two_ring_hover(-100.0, 160.0, 5, 2);
        assert_eq!(bottom.active_category, Some(WheelCategory::Convert));
        assert_eq!(bottom.hovered_sub_index, Some(4));
    }

    #[test]
    fn outer_right_ring_selects_merge_pdf_and_merge_zip() {
        let pdf = resolve_two_ring_hover(170.0, -50.0, 5, 2);
        assert_eq!(pdf.active_category, Some(WheelCategory::Merge));
        assert_eq!(pdf.hovered_sub_index, Some(0));

        let zip = resolve_two_ring_hover(170.0, 50.0, 5, 2);
        assert_eq!(zip.active_category, Some(WheelCategory::Merge));
        assert_eq!(zip.hovered_sub_index, Some(1));
    }

    #[test]
    fn theme_mode_round_trips_and_defaults_to_system() {
        assert_eq!(ThemeMode::from_str_lossy("dark"), ThemeMode::Dark);
        assert_eq!(ThemeMode::from_str_lossy(" LIGHT \n"), ThemeMode::Light);
        assert_eq!(ThemeMode::from_str_lossy("system"), ThemeMode::System);
        assert_eq!(ThemeMode::from_str_lossy("unknown"), ThemeMode::System);
    }
}
