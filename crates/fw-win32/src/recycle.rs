use std::ffi::OsStr;
use std::path::PathBuf;

use crate::Win32Error;

/// Encode one or more file paths as a double-NUL-terminated UTF-16 buffer for `SHFileOperationW`.
///
/// Strips Windows `\\?\` verbatim prefixes so Shell Recycle Bin handling resolves paths reliably.
pub fn encode_double_nul_paths(paths: &[PathBuf]) -> Vec<u16> {
    if paths.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    for path in paths {
        let raw = path.to_string_lossy();
        let cleaned = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            out.extend(OsStr::new(cleaned).encode_wide());
        }
        #[cfg(not(windows))]
        {
            out.extend(OsStr::new(cleaned).to_string_lossy().encode_utf16());
        }
        out.push(0);
    }
    out.push(0);
    out
}

/// Move one or more files to the Windows Recycle Bin silently (`FOF_ALLOWUNDO`).
///
/// Missing paths are ignored so callers can safely pass converted source lists.
pub fn move_to_recycle_bin(paths: &[PathBuf]) -> Result<(), Win32Error> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::{
            SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT,
            FO_DELETE, SHFILEOPSTRUCTW,
        };

        let existing: Vec<PathBuf> = paths.iter().filter(|p| p.exists()).cloned().collect();
        if existing.is_empty() {
            return Ok(());
        }

        let buffer = encode_double_nul_paths(&existing);
        let flags = (FOF_ALLOWUNDO.0 | FOF_NOCONFIRMATION.0 | FOF_NOERRORUI.0 | FOF_SILENT.0) as u16;
        let mut op = SHFILEOPSTRUCTW {
            wFunc: FO_DELETE,
            pFrom: PCWSTR(buffer.as_ptr()),
            fFlags: flags,
            ..Default::default()
        };

        let code = unsafe { SHFileOperationW(&mut op) };
        if code != 0 {
            return Err(Win32Error::RecycleFailed(format!(
                "SHFileOperationW returned code {code}"
            )));
        }
        if op.fAnyOperationsAborted.as_bool() {
            return Err(Win32Error::RecycleFailed(
                "Recycle Bin operation was aborted".to_string(),
            ));
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = paths;
        Err(Win32Error::UnsupportedPlatform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_double_nul_paths_handles_empty_and_unicode() {
        assert!(encode_double_nul_paths(&[]).is_empty());

        let paths = vec![
            PathBuf::from(r"\\?\C:\Photos\cat.png"),
            PathBuf::from(r"D:\งาน\รูปภาพ.jpg"),
        ];
        let encoded = encode_double_nul_paths(&paths);
        assert!(encoded.ends_with(&[0, 0]));

        let decoded = String::from_utf16_lossy(&encoded[..encoded.len() - 2]);
        let parts: Vec<&str> = decoded.split('\0').collect();
        assert_eq!(parts, vec![r"C:\Photos\cat.png", r"D:\งาน\รูปภาพ.jpg"]);
    }
}
