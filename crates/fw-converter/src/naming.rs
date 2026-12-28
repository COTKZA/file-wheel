use std::fs;
use std::path::{Path, PathBuf};

use crate::{ConvertError, ImageFormat};

/// Build a non-colliding output path in the same directory as `input`.
///
/// Example: `photo.png` -> `photo.jpg`; if `photo.jpg` already exists -> `photo_1.jpg`, `photo_2.jpg`, ...
pub fn unique_output_path(input: &Path, target: ImageFormat) -> Result<PathBuf, ConvertError> {
    unique_output_path_in_dir(input, target, None)
}

/// Build a non-colliding output path in `output_dir` (creating it if needed) or beside `input`.
pub fn unique_output_path_in_dir(
    input: &Path,
    target: ImageFormat,
    output_dir: Option<&Path>,
) -> Result<PathBuf, ConvertError> {
    let dir = match output_dir {
        Some(custom) => {
            fs::create_dir_all(custom)?;
            custom
        }
        None => input.parent().unwrap_or_else(|| Path::new(".")),
    };
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ConvertError::InvalidFileName(input.to_path_buf()))?;

    unique_in_dir(dir, stem, target.extension())
}

/// Build a non-colliding output path for a merged archive or multi-page PDF.
///
/// - Single file: `photo.png` -> `photo.zip` / `photo.pdf`
/// - Multiple files: `[a.png, b.png]` -> `a_merged.pdf`, `a_merged_1.pdf`, ...
pub fn unique_merged_output_path(inputs: &[PathBuf], ext: &str) -> Result<PathBuf, ConvertError> {
    unique_merged_output_path_in_dir(inputs, ext, None)
}

/// Build a non-colliding merged output path in `output_dir` (creating it if needed) or beside the first input.
pub fn unique_merged_output_path_in_dir(
    inputs: &[PathBuf],
    ext: &str,
    output_dir: Option<&Path>,
) -> Result<PathBuf, ConvertError> {
    let first = inputs.first().ok_or(ConvertError::EmptyInput)?;
    let dir = match output_dir {
        Some(custom) => {
            fs::create_dir_all(custom)?;
            custom
        }
        None => first.parent().unwrap_or_else(|| Path::new(".")),
    };
    let stem = first
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ConvertError::InvalidFileName(first.to_path_buf()))?;

    let base_name = if inputs.len() > 1 {
        format!("{stem}_merged")
    } else {
        stem.to_string()
    };

    unique_in_dir(dir, &base_name, ext.trim_start_matches('.'))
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

/// Build a non-colliding output path with a suffix appended to the source file stem
/// (e.g. `photo.jpg` with suffix `_1920px` -> `photo_1920px.jpg`, `photo_1920px_1.jpg`).
pub fn unique_suffixed_output_path_in_dir(
    input: &Path,
    suffix: &str,
    target: ImageFormat,
    output_dir: Option<&Path>,
) -> Result<PathBuf, ConvertError> {
    let dir = match output_dir {
        Some(custom) => {
            fs::create_dir_all(custom)?;
            custom
        }
        None => input.parent().unwrap_or_else(|| Path::new(".")),
    };
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ConvertError::InvalidFileName(input.to_path_buf()))?;

    let base_name = format!("{stem}{suffix}");
    unique_in_dir(dir, &base_name, target.extension())
}

/// Build a non-colliding directory path inside `parent` (creating `parent` if needed).
///
/// Example: `archive` -> `archive`; if it already exists -> `archive_1`, `archive_2`, ...
pub fn unique_dir_in_dir(parent: &Path, base_name: &str) -> Result<PathBuf, ConvertError> {
    fs::create_dir_all(parent)?;
    let candidate = parent.join(base_name);
    if !candidate.exists() {
        return Ok(candidate);
    }

    let mut index: u32 = 1;
    loop {
        let numbered = parent.join(format!("{base_name}_{index}"));
        if !numbered.exists() {
            return Ok(numbered);
        }
        index += 1;
    }
}

/// Return `path` if it does not exist, otherwise increment `_1`, `_2`, ... before its extension.
pub fn unique_file_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }

    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let ext = path.extension().and_then(|e| e.to_str());

    let mut index: u32 = 1;
    loop {
        let file_name = match ext {
            Some(e) if !e.is_empty() => format!("{stem}_{index}.{e}"),
            _ => format!("{stem}_{index}"),
        };
        let candidate = parent.join(file_name);
        if !candidate.exists() {
            return candidate;
        }
        index += 1;
    }
}
