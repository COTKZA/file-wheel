use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use crc32fast::Hasher;
use flate2::read::DeflateDecoder;
use rayon::prelude::*;

use crate::naming::{reserve_unique_file_path, unique_dir_in_dir};
use crate::{ConvertError, ConvertOptions};

const SIG_LOCAL_FILE_HEADER: u32 = 0x0403_4b50;
const SIG_CENTRAL_DIR_HEADER: u32 = 0x0201_4b50;
const SIG_END_OF_CENTRAL_DIR: u32 = 0x0605_4b50;

const FLAG_ENCRYPTED: u16 = 0x0001;
const METHOD_STORE: u16 = 0;
const METHOD_DEFLATE: u16 = 8;

/// Maximum total uncompressed bytes extracted from a single archive (2 GiB zip-bomb guard).
const MAX_EXTRACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Maximum EOCD search tail: 22-byte fixed record + 65,535-byte comment field.
const MAX_EOCD_SEARCH_LEN: usize = 22 + u16::MAX as usize;

/// Destination mode when extracting a `.zip` archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractMode {
    /// Extract into a new collision-safe subfolder named after the archive stem.
    ToFolder,
    /// Extract directly beside the archive (or configured output folder), keeping collisions safe.
    Here,
}

/// Summary returned after successfully extracting a `.zip` archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractReport {
    pub output_dir: PathBuf,
    pub file_count: usize,
}

/// Check whether `path` has a `.zip` extension (case-insensitive).
pub fn is_zip_archive(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("zip"))
        .unwrap_or(false)
}

struct CdEntry {
    name: String,
    is_dir: bool,
    method: u16,
    crc32: u32,
    comp_size: u32,
    local_header_offset: u32,
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, ConvertError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or_else(|| ConvertError::Decode("unexpected end of ZIP archive".to_string()))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, ConvertError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or_else(|| ConvertError::Decode("unexpected end of ZIP archive".to_string()))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn find_eocd(bytes: &[u8]) -> Result<usize, ConvertError> {
    if bytes.len() < 22 {
        return Err(ConvertError::Decode("file is not a valid ZIP archive".to_string()));
    }
    let min_pos = bytes.len().saturating_sub(MAX_EOCD_SEARCH_LEN);
    let max_pos = bytes.len() - 22;
    let mut pos = max_pos;
    loop {
        if bytes[pos..pos + 4] == SIG_END_OF_CENTRAL_DIR.to_le_bytes() {
            let comment_len = read_u16_le(bytes, pos + 20)? as usize;
            if pos + 22 + comment_len == bytes.len() {
                return Ok(pos);
            }
        }
        if pos == min_pos {
            break;
        }
        pos -= 1;
    }
    Err(ConvertError::Decode(
        "could not find ZIP end-of-central-directory record".to_string(),
    ))
}

fn sanitize_zip_entry_path(raw: &str) -> Result<Option<PathBuf>, ConvertError> {
    if raw.contains('\0') || raw.contains(':') {
        return Err(ConvertError::Decode("unsafe path in ZIP archive".to_string()));
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(ConvertError::Decode("unsafe path in ZIP archive".to_string()));
    }

    let mut clean = PathBuf::new();
    for segment in raw.split(['/', '\\']) {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(ConvertError::Decode("unsafe path in ZIP archive".to_string()));
        }
        clean.push(segment);
    }

    if clean.as_os_str().is_empty() {
        Ok(None)
    } else {
        Ok(Some(clean))
    }
}

/// Extract a PKZIP archive using its Central Directory (supports Data Descriptors, UTF-8 names,
/// STORE and DEFLATE). Rejects encrypted entries, ZIP64 archives, Zip-Slip paths, and CRC mismatches.
pub fn extract_zip_with_options(
    archive: &Path,
    mode: ExtractMode,
    options: &ConvertOptions,
) -> Result<ExtractReport, ConvertError> {
    if !archive.exists() {
        return Err(ConvertError::FileNotFound(archive.to_path_buf()));
    }

    let bytes = fs::read(archive)?;
    let eocd_pos = find_eocd(&bytes)?;

    let entry_count = read_u16_le(&bytes, eocd_pos + 10)?;
    let cd_size = read_u32_le(&bytes, eocd_pos + 12)?;
    let cd_offset = read_u32_le(&bytes, eocd_pos + 16)?;

    if entry_count == u16::MAX || cd_size == u32::MAX || cd_offset == u32::MAX {
        return Err(ConvertError::UnsupportedFormat(
            "ZIP64 archives are not supported".to_string(),
        ));
    }

    // Parse and validate every Central Directory entry before writing to disk.
    let mut entries = Vec::with_capacity(entry_count as usize);
    let mut pos = cd_offset as usize;
    let cd_end = pos
        .checked_add(cd_size as usize)
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| ConvertError::Decode("invalid ZIP central directory bounds".to_string()))?;

    for _ in 0..entry_count {
        if pos + 46 > cd_end || read_u32_le(&bytes, pos)? != SIG_CENTRAL_DIR_HEADER {
            return Err(ConvertError::Decode(
                "invalid ZIP central directory header".to_string(),
            ));
        }

        let flags = read_u16_le(&bytes, pos + 8)?;
        if flags & FLAG_ENCRYPTED != 0 {
            return Err(ConvertError::UnsupportedFormat(
                "encrypted ZIP archives are not supported".to_string(),
            ));
        }

        let method = read_u16_le(&bytes, pos + 10)?;
        if method != METHOD_STORE && method != METHOD_DEFLATE {
            return Err(ConvertError::UnsupportedFormat(format!(
                "unsupported ZIP compression method: {method}"
            )));
        }

        let crc32 = read_u32_le(&bytes, pos + 16)?;
        let comp_size = read_u32_le(&bytes, pos + 20)?;
        let name_len = read_u16_le(&bytes, pos + 28)? as usize;
        let extra_len = read_u16_le(&bytes, pos + 30)? as usize;
        let comment_len = read_u16_le(&bytes, pos + 32)? as usize;
        let local_header_offset = read_u32_le(&bytes, pos + 42)?;

        let name_start = pos + 46;
        let name_end = name_start
            .checked_add(name_len)
            .filter(|end| *end <= cd_end)
            .ok_or_else(|| ConvertError::Decode("truncated ZIP entry name".to_string()))?;
        let name = String::from_utf8_lossy(&bytes[name_start..name_end]).into_owned();
        let is_dir = name.ends_with('/') || name.ends_with('\\');

        // Validate entry path up front so malformed archives fail before creating folders.
        let _ = sanitize_zip_entry_path(&name)?;

        entries.push(CdEntry {
            name,
            is_dir,
            method,
            crc32,
            comp_size,
            local_header_offset,
        });

        pos = name_end
            .checked_add(extra_len)
            .and_then(|p| p.checked_add(comment_len))
            .filter(|p| *p <= cd_end)
            .ok_or_else(|| ConvertError::Decode("truncated ZIP entry metadata".to_string()))?;
    }

    let base_dir = match options.output_dir.as_deref() {
        Some(custom) => {
            fs::create_dir_all(custom)?;
            custom
        }
        None => archive.parent().unwrap_or_else(|| Path::new(".")),
    };

    let dest_root = match mode {
        ExtractMode::ToFolder => {
            let stem = archive
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("extracted");
            let folder = unique_dir_in_dir(base_dir, stem)?;
            fs::create_dir_all(&folder)?;
            folder
        }
        ExtractMode::Here => {
            fs::create_dir_all(base_dir)?;
            base_dir.to_path_buf()
        }
    };

    let mut file_entries = Vec::new();
    for entry in entries {
        let Some(rel_path) = sanitize_zip_entry_path(&entry.name)? else {
            continue;
        };
        let target_path = dest_root.join(&rel_path);
        if entry.is_dir {
            fs::create_dir_all(&target_path)?;
        } else {
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)?;
            }
            file_entries.push((entry, target_path));
        }
    }

    let total_bytes = AtomicU64::new(0);
    let file_count = AtomicUsize::new(0);

    file_entries
        .par_iter()
        .try_for_each(|(entry, target_path)| -> Result<(), ConvertError> {
            let lh_pos = entry.local_header_offset as usize;
            if lh_pos + 30 > bytes.len() || read_u32_le(&bytes, lh_pos)? != SIG_LOCAL_FILE_HEADER {
                return Err(ConvertError::Decode(format!(
                    "invalid local header for {}",
                    entry.name
                )));
            }

            let local_name_len = read_u16_le(&bytes, lh_pos + 26)? as usize;
            let local_extra_len = read_u16_le(&bytes, lh_pos + 28)? as usize;
            let data_start = lh_pos
                .checked_add(30)
                .and_then(|p| p.checked_add(local_name_len))
                .and_then(|p| p.checked_add(local_extra_len))
                .ok_or_else(|| ConvertError::Decode("invalid ZIP data offset".to_string()))?;
            let data_end = data_start
                .checked_add(entry.comp_size as usize)
                .filter(|end| *end <= bytes.len())
                .ok_or_else(|| ConvertError::Decode("truncated ZIP entry payload".to_string()))?;

            let comp_data = &bytes[data_start..data_end];
            let current_total = total_bytes.load(Ordering::Relaxed);
            let remaining_budget = MAX_EXTRACT_BYTES.saturating_sub(current_total);

            let content = match entry.method {
                METHOD_STORE => {
                    if comp_data.len() as u64 > remaining_budget {
                        return Err(ConvertError::Decode(
                            "archive exceeds 2 GiB safety extraction limit".to_string(),
                        ));
                    }
                    comp_data.to_vec()
                }
                METHOD_DEFLATE => {
                    let mut dec =
                        DeflateDecoder::new(comp_data).take(remaining_budget.saturating_add(1));
                    let mut out = Vec::new();
                    dec.read_to_end(&mut out).map_err(|e| {
                        ConvertError::Decode(format!("failed to inflate {}: {e}", entry.name))
                    })?;
                    if out.len() as u64 > remaining_budget {
                        return Err(ConvertError::Decode(
                            "archive exceeds 2 GiB safety extraction limit".to_string(),
                        ));
                    }
                    out
                }
                _ => unreachable!(),
            };

            let mut hasher = Hasher::new();
            hasher.update(&content);
            if hasher.finalize() != entry.crc32 {
                return Err(ConvertError::Decode(format!(
                    "CRC-32 mismatch for {}",
                    entry.name
                )));
            }

            let new_total = total_bytes
                .fetch_add(content.len() as u64, Ordering::Relaxed)
                .saturating_add(content.len() as u64);
            if new_total > MAX_EXTRACT_BYTES {
                return Err(ConvertError::Decode(
                    "archive exceeds 2 GiB safety extraction limit".to_string(),
                ));
            }

            let final_path = match mode {
                ExtractMode::ToFolder => target_path.clone(),
                ExtractMode::Here => reserve_unique_file_path(target_path)?,
            };
            if let Err(err) = fs::write(&final_path, &content) {
                if matches!(mode, ExtractMode::Here) {
                    let _ = fs::remove_file(&final_path);
                }
                return Err(err.into());
            }
            file_count.fetch_add(1, Ordering::Relaxed);
            Ok(())
        })?;

    Ok(ExtractReport {
        output_dir: dest_root,
        file_count: file_count.load(Ordering::Relaxed),
    })
}
