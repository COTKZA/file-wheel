use std::path::{Path, PathBuf};

use crate::{ConvertError, ImageFormat};

/// Build a non-colliding output path in the same directory as `input`.
///
/// Example: `photo.png` -> `photo.jpg`; if `photo.jpg` already exists -> `photo_1.jpg`, `photo_2.jpg`, ...
pub fn unique_output_path(input: &Path, target: ImageFormat) -> Result<PathBuf, ConvertError> {
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ConvertError::InvalidFileName(input.to_path_buf()))?;

    let ext = target.extension();
    let candidate = parent.join(format!("{stem}.{ext}"));
    if !candidate.exists() {
        return Ok(candidate);
    }

    let mut index: u32 = 1;
    loop {
        let numbered = parent.join(format!("{stem}_{index}.{ext}"));
        if !numbered.exists() {
            return Ok(numbered);
        }
        index += 1;
    }
}
