use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::{ConvertError, ImageFormat};

static NAMING_LOCK: Mutex<()> = Mutex::new(());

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

fn reserve_in_dir(parent: &Path, base_name: &str, ext: &str) -> Result<PathBuf, ConvertError> {
    let _guard = NAMING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    fs::create_dir_all(parent)?;

    let first = parent.join(format!("{base_name}.{ext}"));
    if OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&first)
        .is_ok()
    {
        return Ok(first);
    }

    let mut index: u32 = 1;
    loop {
        let candidate = parent.join(format!("{base_name}_{index}.{ext}"));
        if OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
            .is_ok()
        {
            return Ok(candidate);
        }
        index += 1;
    }
}

/// Atomically reserve a non-colliding output path (safe under concurrent `rayon` threads).
pub(crate) fn reserve_unique_output_path_in_dir(
    input: &Path,
    target: ImageFormat,
    output_dir: Option<&Path>,
) -> Result<PathBuf, ConvertError> {
    let dir = match output_dir {
        Some(custom) => custom,
        None => input.parent().unwrap_or_else(|| Path::new(".")),
    };
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ConvertError::InvalidFileName(input.to_path_buf()))?;

    reserve_in_dir(dir, stem, target.extension())
}

/// Atomically reserve a non-colliding suffixed output path (safe under concurrent `rayon` threads).
pub(crate) fn reserve_unique_suffixed_output_path_in_dir(
    input: &Path,
    suffix: &str,
    target: ImageFormat,
    output_dir: Option<&Path>,
) -> Result<PathBuf, ConvertError> {
    let dir = match output_dir {
        Some(custom) => custom,
        None => input.parent().unwrap_or_else(|| Path::new(".")),
    };
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| ConvertError::InvalidFileName(input.to_path_buf()))?;

    let base_name = format!("{stem}{suffix}");
    reserve_in_dir(dir, &base_name, target.extension())
}

/// Atomically reserve a non-colliding file path (used by parallel `Extract Here`).
pub(crate) fn reserve_unique_file_path(path: &Path) -> Result<PathBuf, ConvertError> {
    let _guard = NAMING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    if OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .is_ok()
    {
        return Ok(path.to_path_buf());
    }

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
        if OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
            .is_ok()
        {
            return Ok(candidate);
        }
        index += 1;
    }
}

/// Sanitize a user-supplied archive base filename for Windows filesystems.
///
/// Strips forbidden characters (`< > : " / \ | ? *`) and control characters, trims trailing
/// dots and spaces, and prefixes reserved Windows device names (`CON`, `NUL`, `COM1`, etc.)
/// with `_` so output creation never fails. Returns `None` if nothing usable remains.
pub fn sanitize_archive_stem(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
        .collect();
    let trimmed = cleaned.trim().trim_end_matches(['.', ' ']).trim();
    if trimmed.is_empty() {
        return None;
    }

    let before_dot = trimmed.split('.').next().unwrap_or(trimmed);
    let upper = before_dot.to_ascii_uppercase();
    let is_reserved = matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );

    if is_reserved {
        Some(format!("_{trimmed}"))
    } else {
        Some(trimmed.to_string())
    }
}

/// Build a non-colliding output path in `output_dir` (creating it if needed) using `stem` and `ext`.
pub fn unique_named_output_path(
    output_dir: &Path,
    stem: &str,
    ext: &str,
) -> Result<PathBuf, ConvertError> {
    fs::create_dir_all(output_dir)?;
    unique_in_dir(output_dir, stem, ext.trim_start_matches('.'))
}
