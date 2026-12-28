use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crc32fast::Hasher;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use rayon::prelude::*;

use crate::ConvertError;

const SIG_LOCAL_FILE_HEADER: u32 = 0x0403_4b50;
const SIG_CENTRAL_DIR_HEADER: u32 = 0x0201_4b50;
const SIG_END_OF_CENTRAL_DIR: u32 = 0x0605_4b50;

const ZIP_VERSION_20: u16 = 20;
const FLAG_UTF8: u16 = 1 << 11;
const METHOD_STORE: u16 = 0;
const METHOD_DEFLATE: u16 = 8;
/// Valid DOS date (1980-01-01) so Windows Explorer never rejects timestamps.
const DEFAULT_DOS_DATE: u16 = 0x0021;
const DEFAULT_DOS_TIME: u16 = 0x0000;
/// Number of files compressed in parallel per batch to bound peak memory usage.
const PARALLEL_ZIP_CHUNK_SIZE: usize = 16;

enum PlannedEntry {
    Dir(String),
    File { path: PathBuf, archive_name: String },
}

struct PreparedEntry {
    name_bytes: Vec<u8>,
    method: u16,
    crc32: u32,
    uncompressed_size: u32,
    compressed_size: u32,
    payload: Vec<u8>,
}

struct CentralDirEntry {
    name_bytes: Vec<u8>,
    method: u16,
    crc32: u32,
    compressed_size: u32,
    uncompressed_size: u32,
    local_header_offset: u32,
}

fn prepare_dir_entry(dir_name: String) -> Result<PreparedEntry, ConvertError> {
    let name_bytes = dir_name.into_bytes();
    let _ = u16::try_from(name_bytes.len())
        .map_err(|_| ConvertError::Encode("archive entry path exceeds 65535 bytes".to_string()))?;
    Ok(PreparedEntry {
        name_bytes,
        method: METHOD_STORE,
        crc32: 0,
        uncompressed_size: 0,
        compressed_size: 0,
        payload: Vec::new(),
    })
}

fn prepare_file_entry(file_path: &Path, archive_name: String) -> Result<PreparedEntry, ConvertError> {
    let name_bytes = archive_name.into_bytes();
    let _ = u16::try_from(name_bytes.len())
        .map_err(|_| ConvertError::Encode("archive entry path exceeds 65535 bytes".to_string()))?;
    let raw_bytes = fs::read(file_path)?;

    let uncompressed_size = u32::try_from(raw_bytes.len())
        .map_err(|_| ConvertError::Encode("file exceeds 4 GiB ZIP32 limit".to_string()))?;

    let mut hasher = Hasher::new();
    hasher.update(&raw_bytes);
    let crc32 = hasher.finalize();

    let (method, payload): (u16, Vec<u8>) = if raw_bytes.is_empty() {
        (METHOD_STORE, Vec::new())
    } else {
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&raw_bytes)?;
        let deflated = encoder.finish()?;
        if deflated.len() < raw_bytes.len() {
            (METHOD_DEFLATE, deflated)
        } else {
            (METHOD_STORE, raw_bytes)
        }
    };

    let compressed_size = u32::try_from(payload.len())
        .map_err(|_| ConvertError::Encode("compressed file exceeds 4 GiB limit".to_string()))?;

    Ok(PreparedEntry {
        name_bytes,
        method,
        crc32,
        uncompressed_size,
        compressed_size,
        payload,
    })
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

/// Pack one or more files and/or folders into a single PKZIP 2.0 archive (DEFLATE/STORE with UTF-8 filenames).
///
/// Directories are archived recursively, preserving empty folders and skipping symlinks to avoid cycles.
/// File compression and CRC-32 calculation run in bounded parallel batches using all CPU cores.
pub fn merge_files_to_zip(inputs: &[PathBuf], output: &Path) -> Result<(), ConvertError> {
    if inputs.is_empty() {
        return Err(ConvertError::EmptyInput);
    }

    let out_file = File::create(output)?;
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

    let mut writer = BufWriter::new(out_file);
    let mut entries: Vec<CentralDirEntry> = Vec::with_capacity(collector.planned.len());
    let mut offset: u64 = 0;

    for chunk in collector.planned.chunks(PARALLEL_ZIP_CHUNK_SIZE) {
        let prepared: Vec<PreparedEntry> = chunk
            .par_iter()
            .map(|entry| match entry {
                PlannedEntry::Dir(name) => prepare_dir_entry(name.clone()),
                PlannedEntry::File { path, archive_name } => {
                    prepare_file_entry(path, archive_name.clone())
                }
            })
            .collect::<Result<Vec<_>, _>>()?;

        for item in prepared {
            let local_header_offset = u32::try_from(offset)
                .map_err(|_| ConvertError::Encode("archive exceeds 4 GiB ZIP32 limit".to_string()))?;
            let name_len = item.name_bytes.len() as u16;

            write_u32(&mut writer, SIG_LOCAL_FILE_HEADER)?;
            write_u16(&mut writer, ZIP_VERSION_20)?;
            write_u16(&mut writer, FLAG_UTF8)?;
            write_u16(&mut writer, item.method)?;
            write_u16(&mut writer, DEFAULT_DOS_TIME)?;
            write_u16(&mut writer, DEFAULT_DOS_DATE)?;
            write_u32(&mut writer, item.crc32)?;
            write_u32(&mut writer, item.compressed_size)?;
            write_u32(&mut writer, item.uncompressed_size)?;
            write_u16(&mut writer, name_len)?;
            write_u16(&mut writer, 0)?; // extra field length
            writer.write_all(&item.name_bytes)?;
            writer.write_all(&item.payload)?;

            offset += 30 + item.name_bytes.len() as u64 + item.payload.len() as u64;

            entries.push(CentralDirEntry {
                name_bytes: item.name_bytes,
                method: item.method,
                crc32: item.crc32,
                compressed_size: item.compressed_size,
                uncompressed_size: item.uncompressed_size,
                local_header_offset,
            });
        }
    }

    let cd_offset = u32::try_from(offset)
        .map_err(|_| ConvertError::Encode("archive exceeds 4 GiB ZIP32 limit".to_string()))?;
    let mut cd_size: u64 = 0;

    for entry in &entries {
        let name_len = entry.name_bytes.len() as u16;
        write_u32(&mut writer, SIG_CENTRAL_DIR_HEADER)?;
        write_u16(&mut writer, ZIP_VERSION_20)?; // version made by
        write_u16(&mut writer, ZIP_VERSION_20)?; // version needed
        write_u16(&mut writer, FLAG_UTF8)?;
        write_u16(&mut writer, entry.method)?;
        write_u16(&mut writer, DEFAULT_DOS_TIME)?;
        write_u16(&mut writer, DEFAULT_DOS_DATE)?;
        write_u32(&mut writer, entry.crc32)?;
        write_u32(&mut writer, entry.compressed_size)?;
        write_u32(&mut writer, entry.uncompressed_size)?;
        write_u16(&mut writer, name_len)?;
        write_u16(&mut writer, 0)?; // extra length
        write_u16(&mut writer, 0)?; // comment length
        write_u16(&mut writer, 0)?; // disk number start
        write_u16(&mut writer, 0)?; // internal file attributes
        write_u32(&mut writer, 0)?; // external file attributes
        write_u32(&mut writer, entry.local_header_offset)?;
        writer.write_all(&entry.name_bytes)?;

        cd_size += 46 + entry.name_bytes.len() as u64;
    }

    let entry_count = u16::try_from(entries.len())
        .map_err(|_| ConvertError::Encode("too many files for ZIP32 archive".to_string()))?;
    let cd_size_u32 = u32::try_from(cd_size)
        .map_err(|_| ConvertError::Encode("central directory exceeds 4 GiB limit".to_string()))?;

    write_u32(&mut writer, SIG_END_OF_CENTRAL_DIR)?;
    write_u16(&mut writer, 0)?; // number of this disk
    write_u16(&mut writer, 0)?; // disk where central dir starts
    write_u16(&mut writer, entry_count)?;
    write_u16(&mut writer, entry_count)?;
    write_u32(&mut writer, cd_size_u32)?;
    write_u32(&mut writer, cd_offset)?;
    write_u16(&mut writer, 0)?; // comment length

    writer.flush()?;
    Ok(())
}

fn write_u16<W: Write>(w: &mut W, v: u16) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
}

fn write_u32<W: Write>(w: &mut W, v: u32) -> std::io::Result<()> {
    w.write_all(&v.to_le_bytes())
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
