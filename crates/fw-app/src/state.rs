use std::f64::consts::{FRAC_PI_2, TAU};
use std::path::PathBuf;

use crate::commands::WheelAction;

/// Logical pixel radius of the center cancel zone on the radial wheel.
pub const WHEEL_DEADZONE_LOGICAL_PX: f64 = 50.0;

/// Logical width/height of the transparent radial wheel overlay window.
pub const WHEEL_WINDOW_LOGICAL_SIZE: f64 = 460.0;

/// Shared runtime state for the File Wheel app.
#[derive(Debug, Default)]
pub struct AppState {
    pub paused: bool,
    pub active_files: Vec<PathBuf>,
    pub active_images: Vec<PathBuf>,
    pub active_actions: Vec<WheelAction>,
    pub origin_pos: Option<(i32, i32)>,
    pub hovered_index: Option<usize>,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear_session(&mut self) {
        self.active_files.clear();
        self.active_images.clear();
        self.active_actions.clear();
        self.origin_pos = None;
        self.hovered_index = None;
    }
}

/// Resolve which radial slice index is pointed to by logical offset `(dx, dy)` from the wheel center.
///
/// Slice `0` is centered at 12 o'clock (top) and subsequent slices proceed clockwise.
/// Returns `None` when inside the center dead-zone (cancel region).
pub fn resolve_slice_index(
    dx: f64,
    dy: f64,
    slice_count: usize,
    deadzone_px: f64,
) -> Option<usize> {
    if slice_count == 0 {
        return None;
    }

    let dist = (dx * dx + dy * dy).sqrt();
    if dist < deadzone_px {
        return None;
    }

    if slice_count == 1 {
        return Some(0);
    }

    let mut angle = dy.atan2(dx) + FRAC_PI_2;
    if angle < 0.0 {
        angle += TAU;
    }

    let step = TAU / slice_count as f64;
    let shifted = (angle + step / 2.0) % TAU;
    let idx = (shifted / step).floor() as usize;
    Some(idx.min(slice_count - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadzone_returns_none() {
        assert_eq!(resolve_slice_index(0.0, 0.0, 7, 50.0), None);
        assert_eq!(resolve_slice_index(25.0, 25.0, 7, 50.0), None);
    }

    #[test]
    fn top_direction_maps_to_slice_zero() {
        assert_eq!(resolve_slice_index(0.0, -100.0, 7, 50.0), Some(0));
        assert_eq!(resolve_slice_index(0.0, -100.0, 1, 50.0), Some(0));
    }

    #[test]
    fn bottom_direction_maps_to_opposite_slice_for_even_count() {
        assert_eq!(resolve_slice_index(0.0, 100.0, 8, 50.0), Some(4));
    }
}
