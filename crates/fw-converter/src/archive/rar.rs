use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::ConvertError;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn winrar_candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Some(val) = env::var_os(var) {
            dirs.push(PathBuf::from(val).join("WinRAR"));
        }
    }
    for fixed in [r"C:\Program Files\WinRAR", r"C:\Program Files (x86)\WinRAR"] {
        let p = PathBuf::from(fixed);
        if !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    dirs
}

fn find_exe_on_system(names: &[&str]) -> Option<PathBuf> {
    for dir in winrar_candidate_dirs() {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    if let Some(path_var) = env::var_os("PATH") {
        for dir in env::split_paths(&path_var) {
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    None
}

/// Locate an installed `Rar.exe` executable from WinRAR installation directories or `PATH`.
pub fn detect_rar_exe() -> Option<PathBuf> {
    find_exe_on_system(&["Rar.exe", "rar.exe", "rar"])
}

/// Locate an installed `UnRAR.exe` executable, falling back to `Rar.exe` when available.
pub fn detect_unrar_exe() -> Option<PathBuf> {
    find_exe_on_system(&["UnRAR.exe", "unrar.exe", "unrar"]).or_else(detect_rar_exe)
}

/// Return `true` when `.rar` archive creation is available via an installed `Rar.exe`.
pub fn is_rar_creation_available() -> bool {
    detect_rar_exe().is_some()
}

/// Return `true` when `.rar` archive extraction is available via `UnRAR.exe` or `Rar.exe`.
pub fn is_rar_extraction_available() -> bool {
    detect_unrar_exe().is_some()
}

fn common_parent_dir(inputs: &[PathBuf]) -> Option<PathBuf> {
    let first_parent = inputs.first()?.parent()?;
    if inputs.iter().all(|p| p.parent() == Some(first_parent)) {
        Some(first_parent.to_path_buf())
    } else {
        None
    }
}

fn configure_hidden(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Create a `.rar` archive by invoking an installed `WinRAR\Rar.exe` silently.
///
/// Uses `-hp<password>` when a password is provided so both contents and file headers are encrypted,
/// and `-p-` when unencrypted so `Rar.exe` never blocks waiting for interactive stdin.
pub fn compress_to_rar(
    inputs: &[PathBuf],
    output: &Path,
    password: Option<&str>,
) -> Result<(), ConvertError> {
    let rar_exe = detect_rar_exe().ok_or_else(|| {
        ConvertError::UnsupportedFormat(
            "WinRAR (Rar.exe) is required to create .rar archives".to_string(),
        )
    })?;

    let output_abs = if output.is_absolute() {
        output.to_path_buf()
    } else {
        env::current_dir()?.join(output)
    };

    let mut cmd = Command::new(rar_exe);
    configure_hidden(&mut cmd);

    let shared_parent = common_parent_dir(inputs);
    cmd.args(["a", "-r", "-y", "-idq", "-inul"]);

    if let Some(pwd) = password.filter(|p| !p.is_empty()) {
        cmd.arg(format!("-hp{pwd}"));
    } else {
        cmd.arg("-p-");
    }

    if let Some(ref parent) = shared_parent {
        cmd.current_dir(parent);
        cmd.arg("--");
        cmd.arg(&output_abs);
        for input in inputs {
            let name = input
                .file_name()
                .ok_or_else(|| ConvertError::InvalidFileName(input.clone()))?;
            cmd.arg(name);
        }
    } else {
        cmd.arg("-ep1");
        cmd.arg("--");
        cmd.arg(&output_abs);
        for input in inputs {
            cmd.arg(input);
        }
    }

    let result = cmd.output()?;
    if !result.status.success() {
        let _ = fs::remove_file(&output_abs);
        let code = result.status.code().unwrap_or(-1);
        let stderr = String::from_utf8_lossy(&result.stderr).trim().to_string();
        let detail = if stderr.is_empty() {
            format!("Rar.exe exited with code {code}")
        } else {
            stderr
        };
        return Err(ConvertError::Encode(detail));
    }

    Ok(())
}

fn collect_files_snapshot(root: &Path, out: &mut HashSet<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files_snapshot(&path, out);
        } else if path.is_file() {
            out.insert(path);
        }
    }
}

/// Extract a `.rar` archive using an installed `UnRAR.exe` (or `Rar.exe`).
pub fn extract_rar(
    archive: &Path,
    dest_root: &Path,
    password: Option<&str>,
    rename_on_collision: bool,
) -> Result<usize, ConvertError> {
    let unrar_exe = detect_unrar_exe().ok_or_else(|| {
        ConvertError::UnsupportedFormat(
            "WinRAR or UnRAR is required to extract .rar archives".to_string(),
        )
    })?;

    fs::create_dir_all(dest_root)?;
    let mut before = HashSet::new();
    collect_files_snapshot(dest_root, &mut before);

    let dest_str = {
        let raw = dest_root.to_string_lossy();
        let sep = std::path::MAIN_SEPARATOR;
        if raw.ends_with(['\\', '/']) {
            raw.into_owned()
        } else {
            format!("{raw}{sep}")
        }
    };

    let mut cmd = Command::new(unrar_exe);
    configure_hidden(&mut cmd);
    cmd.args(["x", "-y", if rename_on_collision { "-or" } else { "-o+" }, "-idq"]);

    if let Some(pwd) = password.filter(|p| !p.is_empty()) {
        cmd.arg(format!("-p{pwd}"));
    } else {
        cmd.arg("-p-");
    }

    cmd.arg("--");
    cmd.arg(archive);
    cmd.arg(dest_str);

    let result = cmd.output()?;
    if !result.status.success() {
        let code = result.status.code().unwrap_or(-1);
        let stderr = String::from_utf8_lossy(&result.stderr);
        let stdout = String::from_utf8_lossy(&result.stdout);
        let combined = format!("{stderr} {stdout}").to_ascii_lowercase();

        let looks_like_password = code == 11
            || combined.contains("password")
            || combined.contains("encrypted")
            || combined.contains("wrong password");

        if looks_like_password {
            return if password.filter(|p| !p.is_empty()).is_some() {
                Err(ConvertError::InvalidPassword)
            } else {
                Err(ConvertError::PasswordRequired)
            };
        }

        let detail = stderr.trim();
        let msg = if detail.is_empty() {
            format!("UnRAR exited with code {code}")
        } else {
            detail.to_string()
        };
        return Err(ConvertError::Decode(msg));
    }

    let mut after = HashSet::new();
    collect_files_snapshot(dest_root, &mut after);
    let new_files = after.difference(&before).count();
    Ok(new_files.max(after.len()).max(1))
}
