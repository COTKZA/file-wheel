use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use sevenz_rust2::{ArchiveReader, Password};
use zip::result::ZipError;
use zip::ZipArchive;

use crate::naming::{reserve_unique_file_path, unique_dir_in_dir};
use crate::{ConvertError, ConvertOptions};

/// Maximum total uncompressed bytes extracted from a single archive (2 GiB zip-bomb guard).
const MAX_EXTRACT_BYTES: u64 = 2 * 1024 * 1024 * 1024;

/// Destination mode when extracting an archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtractMode {
    /// Extract into a new collision-safe subfolder named after the archive stem.
    ToFolder,
    /// Extract directly into the destination folder (or beside the archive), keeping collisions safe.
    Here,
}

/// Summary returned after successfully extracting an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractReport {
    pub output_dir: PathBuf,
    pub file_count: usize,
}

/// Check whether `path` has a `.zip` extension (case-insensitive).
pub fn is_zip_archive(path: &Path) -> bool {
    has_ext(path, "zip")
}

/// Check whether `path` has a `.7z` extension (case-insensitive).
pub fn is_7z_archive(path: &Path) -> bool {
    has_ext(path, "7z")
}

/// Check whether `path` has a `.rar` extension (case-insensitive).
pub fn is_rar_archive(path: &Path) -> bool {
    has_ext(path, "rar")
}

/// Check whether `path` is an archive format File Wheel can extract right now.
///
/// `.zip` and `.7z` are always supported offline; `.rar` is enabled when `UnRAR.exe` / `Rar.exe`
/// is detected on the system.
pub fn is_supported_archive(path: &Path) -> bool {
    is_zip_archive(path)
        || is_7z_archive(path)
        || (is_rar_archive(path) && crate::archive::rar::is_rar_extraction_available())
}

fn has_ext(path: &Path, expected: &str) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| ext.eq_ignore_ascii_case(expected))
        .unwrap_or(false)
}

fn sanitize_archive_entry_path(raw: &str) -> Result<Option<PathBuf>, ConvertError> {
    if raw.contains('\0') || raw.contains(':') {
        return Err(ConvertError::Decode("unsafe path in archive".to_string()));
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(ConvertError::Decode("unsafe path in archive".to_string()));
    }

    let mut clean = PathBuf::new();
    for segment in raw.split(['/', '\\']) {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(ConvertError::Decode("unsafe path in archive".to_string()));
        }
        clean.push(segment);
    }

    if clean.as_os_str().is_empty() {
        Ok(None)
    } else {
        Ok(Some(clean))
    }
}

fn resolve_dest_root(
    archive: &Path,
    mode: ExtractMode,
    options: &ConvertOptions,
) -> Result<(PathBuf, bool), ConvertError> {
    let base_dir = match options.output_dir.as_deref() {
        Some(custom) => {
            fs::create_dir_all(custom)?;
            custom
        }
        None => archive.parent().unwrap_or_else(|| Path::new(".")),
    };

    match mode {
        ExtractMode::ToFolder => {
            let stem = archive
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("extracted");
            let folder = unique_dir_in_dir(base_dir, stem)?;
            fs::create_dir_all(&folder)?;
            Ok((folder, true))
        }
        ExtractMode::Here => {
            fs::create_dir_all(base_dir)?;
            Ok((base_dir.to_path_buf(), false))
        }
    }
}

fn cleanup_empty_dir(dir: &Path, created: bool) {
    if created {
        let _ = fs::remove_dir_all(dir);
    }
}

/// Backward-compatible wrapper extracting a `.zip` archive without a password.
pub fn extract_zip_with_options(
    archive: &Path,
    mode: ExtractMode,
    options: &ConvertOptions,
) -> Result<ExtractReport, ConvertError> {
    extract_archive_with_password(archive, mode, options, None)
}

/// Extract a `.zip`, `.7z`, or optional `.rar` archive safely with Zip-Slip protection,
/// a 2 GiB total byte limit, and full support for encrypted archives when `password` is supplied.
///
/// Returns [`ConvertError::PasswordRequired`] when an encrypted archive is opened without a
/// password, or [`ConvertError::InvalidPassword`] when the supplied password is wrong.
/// Never leaves an empty `<stem>\` folder behind when password validation fails.
pub fn extract_archive_with_password(
    archive: &Path,
    mode: ExtractMode,
    options: &ConvertOptions,
    password: Option<&str>,
) -> Result<ExtractReport, ConvertError> {
    if !archive.exists() {
        return Err(ConvertError::FileNotFound(archive.to_path_buf()));
    }
    let pwd = password.filter(|p| !p.is_empty());

    if is_zip_archive(archive) {
        extract_zip_impl(archive, mode, options, pwd)
    } else if is_7z_archive(archive) {
        extract_7z_impl(archive, mode, options, pwd)
    } else if is_rar_archive(archive) {
        extract_rar_impl(archive, mode, options, pwd)
    } else {
        Err(ConvertError::UnsupportedFormat(
            archive
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("unknown")
                .to_string(),
        ))
    }
}

fn map_zip_error(err: ZipError, has_password: bool) -> ConvertError {
    match err {
        ZipError::InvalidPassword => {
            if has_password {
                ConvertError::InvalidPassword
            } else {
                ConvertError::PasswordRequired
            }
        }
        ZipError::Io(io_err) => ConvertError::Io(io_err),
        ZipError::UnsupportedArchive(msg) => {
            let lower = msg.to_ascii_lowercase();
            if lower.contains("password") || lower.contains("encrypt") {
                if has_password {
                    ConvertError::InvalidPassword
                } else {
                    ConvertError::PasswordRequired
                }
            } else {
                ConvertError::UnsupportedFormat(msg.to_string())
            }
        }
        other => {
            let msg = other.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("invalid password") || lower.contains("wrong password") {
                if has_password {
                    ConvertError::InvalidPassword
                } else {
                    ConvertError::PasswordRequired
                }
            } else {
                ConvertError::Decode(msg)
            }
        }
    }
}

fn extract_zip_impl(
    archive_path: &Path,
    mode: ExtractMode,
    options: &ConvertOptions,
    password: Option<&str>,
) -> Result<ExtractReport, ConvertError> {
    let file = File::open(archive_path)?;
    let mut zip = ZipArchive::new(file).map_err(|e| map_zip_error(e, password.is_some()))?;

    // Pass 1: validate entry paths and check encryption before creating any destination folder.
    let mut first_encrypted_file: Option<usize> = None;
    let mut any_encrypted = false;
    for i in 0..zip.len() {
        let entry = zip
            .by_index_raw(i)
            .map_err(|e| map_zip_error(e, password.is_some()))?;
        let name = entry
            .name()
            .map_err(|e| map_zip_error(e, password.is_some()))?
            .into_owned();
        let _ = sanitize_archive_entry_path(&name)?;
        if entry.encrypted() {
            any_encrypted = true;
            if first_encrypted_file.is_none() && !entry.is_dir() {
                first_encrypted_file = Some(i);
            }
        }
    }

    if any_encrypted && password.is_none() {
        return Err(ConvertError::PasswordRequired);
    }

    // Verify password on the first encrypted file before creating any folders on disk.
    if let (Some(idx), Some(pwd)) = (first_encrypted_file, password) {
        let mut probe = zip
            .by_index_decrypt(idx, pwd.as_bytes())
            .map_err(|e| map_zip_error(e, true))?;
        let mut sink = std::io::sink();
        std::io::copy(&mut probe.by_ref().take(MAX_EXTRACT_BYTES.saturating_add(1)), &mut sink)
            .map_err(|e| {
                let lower = e.to_string().to_ascii_lowercase();
                if lower.contains("password") || lower.contains("hmac") || lower.contains("crc") {
                    ConvertError::InvalidPassword
                } else {
                    ConvertError::Decode(format!("failed to decrypt entry: {e}"))
                }
            })?;
    }

    let (dest_root, created_root) = resolve_dest_root(archive_path, mode, options)?;
    let mut total_bytes: u64 = 0;
    let mut file_count: usize = 0;

    let result = (|| -> Result<(), ConvertError> {
        for i in 0..zip.len() {
            let (name, is_dir, encrypted) = {
                let raw = zip
                    .by_index_raw(i)
                    .map_err(|e| map_zip_error(e, password.is_some()))?;
                let raw_name = raw
                    .name()
                    .map_err(|e| map_zip_error(e, password.is_some()))?
                    .into_owned();
                (raw_name, raw.is_dir(), raw.encrypted())
            };
            let Some(rel_path) = sanitize_archive_entry_path(&name)? else {
                continue;
            };
            let target_path = dest_root.join(&rel_path);

            if is_dir {
                fs::create_dir_all(&target_path)?;
                continue;
            }

            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)?;
            }

            let remaining_budget = MAX_EXTRACT_BYTES.saturating_sub(total_bytes);
            let mut content = Vec::new();
            if encrypted {
                let pwd = password.ok_or(ConvertError::PasswordRequired)?;
                let entry = zip
                    .by_index_decrypt(i, pwd.as_bytes())
                    .map_err(|e| map_zip_error(e, true))?;
                entry
                    .take(remaining_budget.saturating_add(1))
                    .read_to_end(&mut content)
                    .map_err(|e| {
                        let lower = e.to_string().to_ascii_lowercase();
                        if lower.contains("password") || lower.contains("hmac") {
                            ConvertError::InvalidPassword
                        } else {
                            ConvertError::Decode(format!("failed to extract {name}: {e}"))
                        }
                    })?;
            } else {
                let entry = zip
                    .by_index(i)
                    .map_err(|e| map_zip_error(e, password.is_some()))?;
                entry
                    .take(remaining_budget.saturating_add(1))
                    .read_to_end(&mut content)
                    .map_err(|e| ConvertError::Decode(format!("failed to extract {name}: {e}")))?;
            }

            if content.len() as u64 > remaining_budget {
                return Err(ConvertError::Decode(
                    "archive exceeds 2 GiB safety extraction limit".to_string(),
                ));
            }
            total_bytes = total_bytes.saturating_add(content.len() as u64);

            let final_path = match mode {
                ExtractMode::ToFolder => target_path,
                ExtractMode::Here => reserve_unique_file_path(&target_path)?,
            };
            if let Err(err) = fs::write(&final_path, &content) {
                if matches!(mode, ExtractMode::Here) {
                    let _ = fs::remove_file(&final_path);
                }
                return Err(err.into());
            }
            file_count += 1;
        }
        Ok(())
    })();

    if let Err(err) = result {
        if file_count == 0 {
            cleanup_empty_dir(&dest_root, created_root);
        }
        return Err(err);
    }

    Ok(ExtractReport {
        output_dir: dest_root,
        file_count,
    })
}

fn map_7z_error(err: &sevenz_rust2::Error, has_password: bool) -> ConvertError {
    match err {
        sevenz_rust2::Error::PasswordRequired => ConvertError::PasswordRequired,
        sevenz_rust2::Error::MaybeBadPassword(_) => {
            if has_password {
                ConvertError::InvalidPassword
            } else {
                ConvertError::PasswordRequired
            }
        }
        other => {
            let msg = other.to_string();
            let lower = msg.to_ascii_lowercase();
            if lower.contains("password") || lower.contains("decrypt") || lower.contains("aes") {
                if has_password {
                    ConvertError::InvalidPassword
                } else {
                    ConvertError::PasswordRequired
                }
            } else {
                ConvertError::Decode(msg)
            }
        }
    }
}

fn extract_7z_impl(
    archive_path: &Path,
    mode: ExtractMode,
    options: &ConvertOptions,
    password: Option<&str>,
) -> Result<ExtractReport, ConvertError> {
    let sz_password = password
        .map(Password::from)
        .unwrap_or_else(Password::empty);

    let mut reader = ArchiveReader::open(archive_path, sz_password)
        .map_err(|e| map_7z_error(&e, password.is_some()))?;

    // Validate all entry names before creating destination directories.
    for entry in &reader.archive().files {
        let _ = sanitize_archive_entry_path(&entry.name)?;
    }

    let (dest_root, created_root) = resolve_dest_root(archive_path, mode, options)?;
    let mut total_bytes: u64 = 0;
    let mut file_count: usize = 0;
    let mut deferred_err: Option<ConvertError> = None;

    let for_each_res = reader.for_each_entries(|entry, entry_reader| {
        let rel_opt = match sanitize_archive_entry_path(&entry.name) {
            Ok(v) => v,
            Err(e) => {
                deferred_err = Some(e);
                return Ok(false);
            }
        };
        let Some(rel_path) = rel_opt else {
            return Ok(true);
        };
        let target_path = dest_root.join(&rel_path);

        if entry.is_directory() {
            if let Err(e) = fs::create_dir_all(&target_path) {
                deferred_err = Some(e.into());
                return Ok(false);
            }
            return Ok(true);
        }

        if let Some(parent) = target_path.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                deferred_err = Some(e.into());
                return Ok(false);
            }
        }

        let remaining_budget = MAX_EXTRACT_BYTES.saturating_sub(total_bytes);
        let mut content = Vec::new();
        if let Err(e) = entry_reader
            .take(remaining_budget.saturating_add(1))
            .read_to_end(&mut content)
        {
            let lower = e.to_string().to_ascii_lowercase();
            let mapped = if lower.contains("password")
                || lower.contains("crc")
                || lower.contains("bad password")
            {
                if password.is_some() {
                    ConvertError::InvalidPassword
                } else {
                    ConvertError::PasswordRequired
                }
            } else {
                ConvertError::Decode(format!("failed to extract {}: {e}", entry.name))
            };
            deferred_err = Some(mapped);
            return Ok(false);
        }

        if content.len() as u64 > remaining_budget {
            deferred_err = Some(ConvertError::Decode(
                "archive exceeds 2 GiB safety extraction limit".to_string(),
            ));
            return Ok(false);
        }
        total_bytes = total_bytes.saturating_add(content.len() as u64);

        let final_path = match mode {
            ExtractMode::ToFolder => target_path,
            ExtractMode::Here => match reserve_unique_file_path(&target_path) {
                Ok(p) => p,
                Err(e) => {
                    deferred_err = Some(e);
                    return Ok(false);
                }
            },
        };
        if let Err(e) = fs::write(&final_path, &content) {
            if matches!(mode, ExtractMode::Here) {
                let _ = fs::remove_file(&final_path);
            }
            deferred_err = Some(e.into());
            return Ok(false);
        }
        file_count += 1;
        Ok(true)
    });

    if let Some(err) = deferred_err {
        if file_count == 0 {
            cleanup_empty_dir(&dest_root, created_root);
        }
        return Err(err);
    }

    if let Err(err) = for_each_res {
        if file_count == 0 {
            cleanup_empty_dir(&dest_root, created_root);
        }
        return Err(map_7z_error(&err, password.is_some()));
    }

    Ok(ExtractReport {
        output_dir: dest_root,
        file_count,
    })
}

fn extract_rar_impl(
    archive_path: &Path,
    mode: ExtractMode,
    options: &ConvertOptions,
    password: Option<&str>,
) -> Result<ExtractReport, ConvertError> {
    let (dest_root, created_root) = resolve_dest_root(archive_path, mode, options)?;
    match crate::archive::rar::extract_rar(
        archive_path,
        &dest_root,
        password,
        matches!(mode, ExtractMode::Here),
    ) {
        Ok(file_count) => Ok(ExtractReport {
            output_dir: dest_root,
            file_count,
        }),
        Err(err) => {
            cleanup_empty_dir(&dest_root, created_root);
            Err(err)
        }
    }
}
