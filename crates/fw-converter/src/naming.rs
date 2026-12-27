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

    unique_in_dir(parent, stem, target.extension())
}

/// Build a non-colliding output path for a merged archive or multi-page PDF.
///
/// - Single file: `photo.png` -> `photo.zip` / `photo.pdf`
/// - Multiple files: `[a.png, b.png]` -> `a_merged.pdf`, `a_merged_1.pdf`, ...
pub fn unique_merged_output_path(inputs: &[PathBuf], ext: &str) -> Result<PathBuf, ConvertError> {
    let first = inputs.first().ok_or(ConvertError::EmptyInput)?;
    let parent = first.parent().unwrap_or_else(|| Path::new("."));
    let stem = first
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ConvertError::InvalidFileName(first.to_path_buf()))?;

    let base_name = if inputs.len() > 1 {
        format!("{stem}_merged")
    } else {
        stem.to_string()
    };

    unique_in_dir(parent, &base_name, ext.trim_start_matches('.'))
}

fn unique_in_dir(parent: &Path, base_name: &str, ext: &str) -> Result<PathBuf, ConvertError> {
    let candidate = parent.join(format!("{base_name}.{ext}"));
    if !candidate.exists() {
        return Ok(candidate);
    }

    let mut index: u32 = 1;
    loop {
        let numbered = parent.join(format!("{base_name}_{index}.{ext}"));
        if !numbered.exists() {
            return Ok(numbered);
        }
        index += 1;
    }
}
