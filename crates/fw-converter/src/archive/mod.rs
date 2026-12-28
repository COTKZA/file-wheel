pub mod rar;

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};

use sevenz_rust2::encoder_options::{AesEncoderOptions, Lzma2Options};
use sevenz_rust2::{ArchiveEntry as SevenZEntry, ArchiveWriter, Password};
use zip::write::SimpleFileOptions;
use zip::{AesMode, CompressionMethod, ZipWriter};

use crate::naming::{sanitize_archive_stem, unique_named_output_path};
use crate::ConvertError;

/// Supported output archive formats for the **Compress Archive** dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    Zip,
    SevenZ,
    Rar,
}

impl ArchiveFormat {
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::SevenZ => "7z",
            Self::Rar => "rar",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Zip => "ZIP",
            Self::SevenZ => "7Z",
            Self::Rar => "RAR",
        }
    }

    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().trim_start_matches('.').to_ascii_lowercase().as_str() {
            "7z" | "sevenz" => Self::SevenZ,
            "rar" => Self::Rar,
            _ => Self::Zip,
        }
    }
}

/// Options passed to [`compress_with_options`].
#[derive(Debug, Clone)]
pub struct CompressOptions {
    pub output_dir: PathBuf,
    pub archive_name: String,
    pub format: ArchiveFormat,
    pub password: Option<String>,
}

enum PlannedEntry {
    Dir(String),
    File { path: PathBuf, archive_name: String },
}

struct EntryCollector {
    used_names: HashSet<String>,
    planned: Vec<PlannedEntry>,
    output_canonical: Option<PathBuf>,
}

impl EntryCollector {
    fn is_output_file(&self, candidate: &Path) -> bool {
        let Some(ref out_canon) = self.output_canonical else {
            return false;
        };
        fs::canonicalize(candidate)
            .map(|c| &c == out_canon)
            .unwrap_or(false)
    }

    fn add_dir_recursive(&mut self, dir: &Path, archive_prefix: &str) -> Result<(), ConvertError> {
        let mut child_entries: Vec<fs::DirEntry> = Vec::new();
        for item in fs::read_dir(dir)? {
            child_entries.push(item?);
        }
        child_entries.sort_by_key(|e| e.file_name());

        let mut wrote_any = false;
        for entry in child_entries {
            let ft = entry.file_type()?;
            if ft.is_symlink() {
                continue;
            }
            let path = entry.path();
            let name = entry
                .file_name()
                .to_str()
                .ok_or_else(|| ConvertError::InvalidFileName(path.clone()))?
                .to_string();
            let rel = format!("{archive_prefix}/{name}");

            if ft.is_dir() {
                wrote_any = true;
                self.add_dir_recursive(&path, &rel)?;
            } else if ft.is_file() {
                if self.is_output_file(&path) {
                    continue;
                }
                if self.used_names.insert(rel.to_ascii_lowercase()) {
                    wrote_any = true;
                    self.planned.push(PlannedEntry::File {
                        path,
                        archive_name: rel,
                    });
                }
            }
        }

        if !wrote_any {
            let normalized = format!("{}/", archive_prefix.trim_end_matches('/'));
            if self.used_names.insert(normalized.to_ascii_lowercase()) {
                self.planned.push(PlannedEntry::Dir(normalized));
            }
        }
        Ok(())
    }
}

fn unique_root_name(
    input: &Path,
    is_dir: bool,
    used_names: &mut HashSet<String>,
) -> Result<String, ConvertError> {
    let raw_name = input
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| ConvertError::InvalidFileName(input.to_path_buf()))?;

    if used_names.insert(raw_name.to_ascii_lowercase()) {
        return Ok(raw_name.to_string());
    }

    if is_dir {
        let mut idx = 1u32;
        loop {
            let candidate = format!("{raw_name}_{idx}");
            if used_names.insert(candidate.to_ascii_lowercase()) {
                return Ok(candidate);
            }
            idx += 1;
        }
    }

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(raw_name);
    let ext = input.extension().and_then(|e| e.to_str());

    let mut idx = 1u32;
    loop {
        let candidate = match ext {
            Some(e) => format!("{stem}_{idx}.{e}"),
            None => format!("{stem}_{idx}"),
        };
        if used_names.insert(candidate.to_ascii_lowercase()) {
            return Ok(candidate);
        }
        idx += 1;
    }
}

fn collect_archive_entries(
    inputs: &[PathBuf],
    output: &Path,
) -> Result<Vec<PlannedEntry>, ConvertError> {
    let output_canonical = fs::canonicalize(output).ok();
    let mut collector = EntryCollector {
        used_names: HashSet::new(),
        planned: Vec::new(),
        output_canonical,
    };
    let mut used_roots: HashSet<String> = HashSet::with_capacity(inputs.len());

    for input in inputs {
        if !input.exists() {
            return Err(ConvertError::FileNotFound(input.clone()));
        }
        if input.is_dir() {
            let root_name = unique_root_name(input, true, &mut used_roots)?;
            collector.add_dir_recursive(input, &root_name)?;
        } else if !collector.is_output_file(input) {
            let entry_name = unique_root_name(input, false, &mut used_roots)?;
            if collector.used_names.insert(entry_name.to_ascii_lowercase()) {
                collector.planned.push(PlannedEntry::File {
                    path: input.clone(),
                    archive_name: entry_name,
                });
            }
        }
    }

    Ok(collector.planned)
}

fn strip_matching_extension<'a>(raw: &'a str, ext: &str) -> &'a str {
    let trimmed = raw.trim();
    let suffix = format!(".{ext}");
    if trimmed.len() > suffix.len()
        && trimmed[trimmed.len() - suffix.len()..].eq_ignore_ascii_case(&suffix)
    {
        &trimmed[..trimmed.len() - suffix.len()]
    } else {
        trimmed
    }
}

/// Compress one or more files and/or folders into `.zip`, `.7z`, or optional `.rar`.
///
/// - **`.zip` (no password):** uses File Wheel's multi-core pure-Rust ZIP packer.
/// - **`.zip` (with password):** writes WinZip **AES-256** encrypted DEFLATE entries via `zip`.
/// - **`.7z`:** writes pure-Rust LZMA2 entries via `sevenz-rust2`, optionally encrypted with **AES-256**.
/// - **`.rar`:** delegates to an installed `WinRAR\Rar.exe` (encrypting headers + contents with `-hp`).
pub fn compress_with_options(
    inputs: &[PathBuf],
    options: &CompressOptions,
) -> Result<PathBuf, ConvertError> {
    if inputs.is_empty() {
        return Err(ConvertError::EmptyInput);
    }
    for path in inputs {
        if !path.exists() {
            return Err(ConvertError::FileNotFound(path.clone()));
        }
    }

    let stripped = strip_matching_extension(&options.archive_name, options.format.extension());
    let stem = sanitize_archive_stem(stripped)
        .ok_or_else(|| ConvertError::InvalidFileName(PathBuf::from(&options.archive_name)))?;
    let output = unique_named_output_path(&options.output_dir, &stem, options.format.extension())?;
    let pwd = options.password.as_deref().filter(|p| !p.is_empty());

    let res = match options.format {
        ArchiveFormat::Zip => match pwd {
            None => crate::merge::zip::merge_files_to_zip(inputs, &output),
            Some(password) => compress_zip_encrypted(inputs, &output, password),
        },
        ArchiveFormat::SevenZ => compress_to_7z(inputs, &output, pwd),
        ArchiveFormat::Rar => rar::compress_to_rar(inputs, &output, pwd),
    };

    if let Err(err) = res {
        let _ = fs::remove_file(&output);
        return Err(err);
    }

    Ok(output)
}

fn compress_zip_encrypted(
    inputs: &[PathBuf],
    output: &Path,
    password: &str,
) -> Result<(), ConvertError> {
    let file = File::create(output)?;
    let entries = collect_archive_entries(inputs, output)?;
    let mut writer = ZipWriter::new(BufWriter::new(file));

    let dir_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let file_opts = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .with_aes_encryption(AesMode::Aes256, password);

    for entry in entries {
        match entry {
            PlannedEntry::Dir(name) => {
                writer
                    .add_directory(name, dir_opts)
                    .map_err(|e| ConvertError::Encode(format!("ZIP dir error: {e}")))?;
            }
            PlannedEntry::File { path, archive_name } => {
                writer
                    .start_file(&archive_name, file_opts)
                    .map_err(|e| ConvertError::Encode(format!("ZIP entry error: {e}")))?;
                let mut src = File::open(&path)?;
                io::copy(&mut src, &mut writer)?;
            }
        }
    }

    writer
        .finish()
        .map_err(|e| ConvertError::Encode(format!("ZIP finalize error: {e}")))?;
    Ok(())
}

fn compress_to_7z(
    inputs: &[PathBuf],
    output: &Path,
    password: Option<&str>,
) -> Result<(), ConvertError> {
    let file = File::create(output)?;
    let entries = collect_archive_entries(inputs, output)?;
    let mut writer = ArchiveWriter::new(BufWriter::new(file))
        .map_err(|e| ConvertError::Encode(format!("7Z init error: {e}")))?;

    if let Some(pwd) = password {
        writer.set_content_methods(vec![
            AesEncoderOptions::new(Password::from(pwd)).into(),
            Lzma2Options::from_level(6).into(),
        ]);
    } else {
        writer.set_content_methods(vec![Lzma2Options::from_level(6).into()]);
    }

    for entry in entries {
        match entry {
            PlannedEntry::Dir(name) => {
                let clean = name.trim_end_matches('/').replace('\\', "/");
                if clean.is_empty() {
                    continue;
                }
                let sz_entry = SevenZEntry::new_directory(&clean);
                writer
                    .push_archive_entry(sz_entry, None::<io::Empty>)
                    .map_err(|e| ConvertError::Encode(format!("7Z dir error: {e}")))?;
            }
            PlannedEntry::File { path, archive_name } => {
                let clean = archive_name.replace('\\', "/");
                let sz_entry = SevenZEntry::from_path(&path, clean);
                let src = File::open(&path)?;
                writer
                    .push_archive_entry(sz_entry, Some(src))
                    .map_err(|e| ConvertError::Encode(format!("7Z entry error: {e}")))?;
            }
        }
    }

    writer
        .finish()
        .map_err(|e| ConvertError::Encode(format!("7Z finalize error: {e}")))?;
    Ok(())
}
