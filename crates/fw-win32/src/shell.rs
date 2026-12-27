use std::path::PathBuf;

use crate::Win32Error;

/// Active Windows File Explorer / Desktop selection context under the cursor.
#[derive(Debug, Clone, Default)]
pub struct ExplorerContext {
    pub is_explorer_or_desktop: bool,
    pub selected_files: Vec<PathBuf>,
}

/// Inspect the foreground/cursor window and return selected file paths if in File Explorer or Desktop.
pub fn get_selected_explorer_files(_cursor_x: i32, _cursor_y: i32) -> Result<ExplorerContext, Win32Error> {
    Err(Win32Error::NotImplemented("Explorer / Desktop COM selection query"))
}
