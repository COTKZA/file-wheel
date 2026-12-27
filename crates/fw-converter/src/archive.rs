use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crc32fast::Hasher;
use flate2::write::DeflateEncoder;
use flate2::Compression;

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

struct CentralDirEntry {
    name_bytes: Vec<u8>,
    method: u16,
    crc32: u32,
    compressed_size: u32,
    uncompressed_size: u32,
    local_header_offset: u32,
}

/// Pack one or more files into a single PKZIP 2.0 archive (DEFLATE/STORE with UTF-8 filenames).
pub fn merge_files_to_zip(inputs: &[PathBuf], output: &Path) -> Result<(), ConvertError> {
    if inputs.is_empty() {
        return Err(ConvertError::EmptyInput);
    }

    let out_file = File::create(output)?;
    let mut writer = BufWriter::new(out_file);
    let mut used_names: HashSet<String> = HashSet::with_capacity(inputs.len());
    let mut entries: Vec<CentralDirEntry> = Vec::with_capacity(inputs.len());
    let mut offset: u64 = 0;

    for input in inputs {
        if !input.exists() {
            return Err(ConvertError::FileNotFound(input.clone()));
        }

        let entry_name = unique_entry_name(input, &mut used_names)?;
        let name_bytes = entry_name.into_bytes();
        let raw_bytes = fs::read(input)?;

        let uncompressed_size = u32::try_from(raw_bytes.len())
            .map_err(|_| ConvertError::Encode("file exceeds 4 GiB ZIP32 limit".to_string()))?;

        let mut hasher = Hasher::new();
        hasher.update(&raw_bytes);
        let crc32 = hasher.finalize();

        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&raw_bytes)?;
        let deflated = encoder.finish()?;

        let (method, payload): (u16, &[u8]) = if deflated.len() < raw_bytes.len() {
            (METHOD_DEFLATE, &deflated)
        } else {
            (METHOD_STORE, &raw_bytes)
        };

        let compressed_size = u32::try_from(payload.len())
            .map_err(|_| ConvertError::Encode("compressed file exceeds 4 GiB limit".to_string()))?;
        let local_header_offset = u32::try_from(offset)
            .map_err(|_| ConvertError::Encode("archive exceeds 4 GiB ZIP32 limit".to_string()))?;
        let name_len = u16::try_from(name_bytes.len())
            .map_err(|_| ConvertError::InvalidFileName(input.clone()))?;

        // Local file header (30 bytes + filename + payload)
        write_u32(&mut writer, SIG_LOCAL_FILE_HEADER)?;
        write_u16(&mut writer, ZIP_VERSION_20)?;
        write_u16(&mut writer, FLAG_UTF8)?;
        write_u16(&mut writer, method)?;
        write_u16(&mut writer, DEFAULT_DOS_TIME)?;
        write_u16(&mut writer, DEFAULT_DOS_DATE)?;
        write_u32(&mut writer, crc32)?;
        write_u32(&mut writer, compressed_size)?;
        write_u32(&mut writer, uncompressed_size)?;
        write_u16(&mut writer, name_len)?;
        write_u16(&mut writer, 0)?; // extra field length
        writer.write_all(&name_bytes)?;
        writer.write_all(payload)?;

        offset += 30 + name_bytes.len() as u64 + payload.len() as u64;

        entries.push(CentralDirEntry {
            name_bytes,
            method,
            crc32,
            compressed_size,
            uncompressed_size,
            local_header_offset,
        });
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

    // End of central directory record (22 bytes)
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

fn unique_entry_name(
    input: &Path,
    used_names: &mut HashSet<String>,
) -> Result<String, ConvertError> {
    let raw_name = input
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| ConvertError::InvalidFileName(input.to_path_buf()))?;

    if used_names.insert(raw_name.to_ascii_lowercase()) {
        return Ok(raw_name.to_string());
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
