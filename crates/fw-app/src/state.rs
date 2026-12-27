use std::path::PathBuf;

/// Shared runtime state for the File Wheel app.
#[derive(Debug, Default)]
pub struct AppState {
    pub paused: bool,
    pub active_files: Vec<PathBuf>,
    pub cursor_pos: Option<(i32, i32)>,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }
}
