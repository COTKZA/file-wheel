use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use crate::naming::sanitize_archive_stem;
use crate::ConvertError;

/// Case transformation applied to the filename stem (extensions are preserved untouched).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenameCase {
    #[default]
    Keep,
    Lower,
    Upper,
    Title,
}

impl RenameCase {
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "lower" => Self::Lower,
            "upper" => Self::Upper,
            "title" => Self::Title,
            _ => Self::Keep,
        }
    }
}

/// Where sequential numbers are inserted relative to the filename stem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NumberPosition {
    #[default]
    Suffix,
    Prefix,
}

impl NumberPosition {
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "prefix" => Self::Prefix,
            _ => Self::Suffix,
        }
    }
}

/// Sequential numbering settings for Batch Rename.
#[derive(Debug, Clone)]
pub struct NumberingOptions {
    pub start: u32,
    pub padding: u8,
    pub position: NumberPosition,
    pub separator: String,
    pub replace_stem: bool,
}

/// Transformation rules applied uniformly to a batch of selected files/folders.
#[derive(Debug, Clone, Default)]
pub struct RenameOptions {
    pub find: String,
    pub replace: String,
    pub ignore_case: bool,
    pub prefix: String,
    pub suffix: String,
    pub case_mode: RenameCase,
    pub numbering: Option<NumberingOptions>,
}

/// Single preview row returned by [`preview_batch_rename`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamePreviewEntry {
    pub original_path: PathBuf,
    pub original_name: String,
    pub new_name: String,
    pub new_path: PathBuf,
    pub changed: bool,
    pub conflict: Option<String>,
}

/// Undo record capturing one completed rename (`from -> to`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenameRecord {
    pub from: PathBuf,
    pub to: PathBuf,
}

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let needle_lower = needle.to_lowercase();
    let needle_chars: Vec<char> = needle_lower.chars().collect();
    let hay_chars: Vec<char> = haystack.chars().collect();

    if needle_chars.is_empty() || hay_chars.len() < needle_chars.len() {
        return haystack.to_string();
    }

    let mut out = String::with_capacity(haystack.len());
    let mut i = 0;
    while i < hay_chars.len() {
        let matched = if i + needle_chars.len() <= hay_chars.len() {
            let slice: String = hay_chars[i..i + needle_chars.len()].iter().collect();
            slice.to_lowercase() == needle_lower
        } else {
            false
        };

        if matched {
            out.push_str(replacement);
            i += needle_chars.len();
        } else {
            out.push(hay_chars[i]);
            i += 1;
        }
    }
    out
}

fn to_title_case(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut cap_next = true;
    for ch in input.chars() {
        if ch.is_whitespace() || matches!(ch, '_' | '-' | '.') {
            cap_next = true;
            out.push(ch);
        } else if cap_next {
            for upper in ch.to_uppercase() {
                out.push(upper);
            }
            cap_next = false;
        } else {
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
        }
    }
    out
}

fn split_name(path: &Path) -> (String, String, String) {
    let full = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();

    if path.is_dir() {
        return (full.clone(), full, String::new());
    }

    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(&full)
        .to_string();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty())
        .map(|e| format!(".{e}"))
        .unwrap_or_default();

    (full, stem, ext)
}

fn normalize_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Preview renamed filenames for `paths` using `options`, flagging duplicates or existing collisions.
pub fn preview_batch_rename(paths: &[PathBuf], options: &RenameOptions) -> Vec<RenamePreviewEntry> {
    let moving_sources: HashSet<String> = paths.iter().map(|p| normalize_key(p)).collect();
    let mut entries = Vec::with_capacity(paths.len());
    let mut target_counts: HashMap<String, usize> = HashMap::with_capacity(paths.len());

    for (idx, path) in paths.iter().enumerate() {
        let (original_name, raw_stem, ext) = split_name(path);
        let parent = path.parent().unwrap_or_else(|| Path::new("."));

        let mut stem = if options
            .numbering
            .as_ref()
            .is_some_and(|n| n.replace_stem)
        {
            String::new()
        } else if options.find.is_empty() {
            raw_stem
        } else if options.ignore_case {
            replace_case_insensitive(&raw_stem, &options.find, &options.replace)
        } else {
            raw_stem.replace(&options.find, &options.replace)
        };

        stem = match options.case_mode {
            RenameCase::Keep => stem,
            RenameCase::Lower => stem.to_lowercase(),
            RenameCase::Upper => stem.to_uppercase(),
            RenameCase::Title => to_title_case(&stem),
        };

        let mut combined = format!("{}{stem}{}", options.prefix, options.suffix);

        if let Some(ref num) = options.numbering {
            let width = num.padding.clamp(1, 6) as usize;
            let num_str = format!("{:0width$}", num.start.saturating_add(idx as u32));
            let sep = if combined.is_empty() {
                ""
            } else {
                num.separator.as_str()
            };
            combined = match num.position {
                NumberPosition::Prefix => format!("{num_str}{sep}{combined}"),
                NumberPosition::Suffix => format!("{combined}{sep}{num_str}"),
            };
        }

        let (new_name, conflict) = match sanitize_archive_stem(&combined) {
            Some(clean_stem) => (format!("{clean_stem}{ext}"), None),
            None => (
                ext,
                Some("Filename cannot be empty".to_string()),
            ),
        };

        let new_path = parent.join(&new_name);
        let changed = new_name != original_name;
        if conflict.is_none() {
            *target_counts.entry(normalize_key(&new_path)).or_insert(0) += 1;
        }

        entries.push(RenamePreviewEntry {
            original_path: path.clone(),
            original_name,
            new_name,
            new_path,
            changed,
            conflict,
        });
    }

    for entry in &mut entries {
        if entry.conflict.is_some() {
            continue;
        }
        let target_key = normalize_key(&entry.new_path);
        let orig_key = normalize_key(&entry.original_path);

        if target_counts.get(&target_key).copied().unwrap_or(0) > 1 {
            entry.conflict = Some("Duplicate target name".to_string());
            continue;
        }

        if entry.changed
            && target_key != orig_key
            && entry.new_path.exists()
            && !moving_sources.contains(&target_key)
        {
            entry.conflict = Some("File already exists".to_string());
        }
    }

    entries
}

/// Apply a conflict-free batch rename using two-phase temp staging so swaps (`a ↔ b`)
/// and case-only renames on Windows NTFS succeed atomically with rollback on failure.
pub fn execute_batch_rename(entries: &[RenamePreviewEntry]) -> Result<Vec<RenameRecord>, ConvertError> {
    if let Some(bad) = entries.iter().find(|e| e.conflict.is_some()) {
        let reason = bad.conflict.as_deref().unwrap_or("rename conflict");
        return Err(ConvertError::Encode(format!("{}: {reason}", bad.original_name)));
    }

    let jobs: Vec<&RenamePreviewEntry> = entries.iter().filter(|e| e.changed).collect();
    if jobs.is_empty() {
        return Ok(Vec::new());
    }

    for job in &jobs {
        if !job.original_path.exists() {
            return Err(ConvertError::FileNotFound(job.original_path.clone()));
        }
    }

    let pid = process::id();
    let mut staged: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::with_capacity(jobs.len());

    // Phase 1: move every changing item to a unique temporary sibling path.
    for (idx, job) in jobs.iter().enumerate() {
        let parent = job.original_path.parent().unwrap_or_else(|| Path::new("."));
        let mut salt = 0u32;
        let tmp_path = loop {
            let candidate = parent.join(format!(".fw_rename_tmp_{pid}_{idx}_{salt}"));
            if !candidate.exists() {
                break candidate;
            }
            salt += 1;
        };

        if let Err(err) = fs::rename(&job.original_path, &tmp_path) {
            for (orig, staged_tmp, _) in staged.into_iter().rev() {
                let _ = fs::rename(staged_tmp, orig);
            }
            return Err(ConvertError::Io(err));
        }
        staged.push((job.original_path.clone(), tmp_path, job.new_path.clone()));
    }

    // Phase 2: move every staged item to its final target path.
    let mut done_records: Vec<RenameRecord> = Vec::with_capacity(staged.len());
    for i in 0..staged.len() {
        let (_, ref tmp_path, ref target_path) = staged[i];
        if let Err(err) = fs::rename(tmp_path, target_path) {
            for rec in done_records.into_iter().rev() {
                let _ = fs::rename(&rec.to, &rec.from);
            }
            for (orig, rem_tmp, _) in staged[i..].iter().rev() {
                let _ = fs::rename(rem_tmp, orig);
            }
            return Err(ConvertError::Io(err));
        }
        done_records.push(RenameRecord {
            from: staged[i].0.clone(),
            to: staged[i].2.clone(),
        });
    }

    Ok(done_records)
}

/// Restore every item from `records` back to its original path using two-phase safe renaming.
pub fn undo_batch_rename(records: &[RenameRecord]) -> Result<usize, ConvertError> {
    if records.is_empty() {
        return Ok(0);
    }

    let reversed: Vec<RenamePreviewEntry> = records
        .iter()
        .map(|rec| {
            let original_name = rec
                .to
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            let new_name = rec
                .from
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();
            RenamePreviewEntry {
                original_path: rec.to.clone(),
                original_name,
                new_name,
                new_path: rec.from.clone(),
                changed: rec.from != rec.to,
                conflict: None,
            }
        })
        .collect();

    let restored = execute_batch_rename(&reversed)?;
    Ok(restored.len())
}
