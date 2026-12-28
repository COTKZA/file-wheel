use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use sha2::{Digest, Sha256};

use crate::ConvertError;

const HASH_CHUNK_BYTES: usize = 64 * 1024;

/// Stream a file through SHA-256 in 64 KiB chunks and return its 64-character lowercase hex digest.
pub fn sha256_file_hex(path: &Path) -> Result<String, ConvertError> {
    if !path.is_file() {
        return Err(ConvertError::FileNotFound(path.to_path_buf()));
    }

    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; HASH_CHUNK_BYTES];

    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }

    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

/// Compute `(sha256_hex, file_name)` pairs for all regular files in `paths` using all CPU cores.
pub fn sha256_batch_lines(paths: &[PathBuf]) -> Result<Vec<(String, String)>, ConvertError> {
    let files: Vec<&PathBuf> = paths.iter().filter(|p| p.is_file()).collect();
    if files.is_empty() {
        return Err(ConvertError::EmptyInput);
    }

    files
        .par_iter()
        .map(|path| {
            let hex = sha256_file_hex(path)?;
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
                .to_string();
            Ok((hex, name))
        })
        .collect()
}
