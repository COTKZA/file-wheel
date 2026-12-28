use std::path::Path;

use crate::Win32Error;

#[cfg(windows)]
const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
#[cfg(windows)]
const STARTUP_APPROVED_SUBKEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
#[cfg(windows)]
const APP_VALUE_NAME: &str = "File Wheel";

/// Format the quoted command line written to `HKCU\...\Run`, stripping any Windows `\\?\` prefix.
pub fn format_startup_command(exe_path: &Path) -> String {
    let raw = exe_path.to_string_lossy();
    let cleaned = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let trimmed = cleaned.trim().trim_matches('"');
    format!("\"{trimmed}\"")
}

/// Return `true` when Windows `StartupApproved\Run` binary data marks an entry disabled.
///
/// Windows stores a 12-byte blob where an odd first byte (commonly `0x03`) means disabled
/// in Task Manager / Settings → Apps → Startup, while an even first byte (`0x02` / `0x06`)
/// means enabled.
pub fn is_startup_approved_disabled(data: &[u8]) -> bool {
    !data.is_empty() && (data[0] & 1) == 1
}

#[cfg(windows)]
mod platform {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE,
        REG_SZ, REG_VALUE_TYPE,
    };

    use super::{
        format_startup_command, is_startup_approved_disabled, APP_VALUE_NAME,
        RUN_SUBKEY, STARTUP_APPROVED_SUBKEY,
    };
    use crate::Win32Error;

    struct RegKeyGuard(HKEY);

    impl Drop for RegKeyGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn to_wide_nul(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn open_key(subkey: &str, access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Result<Option<RegKeyGuard>, Win32Error> {
        let wide_subkey = to_wide_nul(subkey);
        let mut hkey = HKEY::default();
        let err = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wide_subkey.as_ptr()),
                0,
                access,
                &mut hkey,
            )
        };
        if err == ERROR_SUCCESS {
            Ok(Some(RegKeyGuard(hkey)))
        } else if err == ERROR_FILE_NOT_FOUND {
            Ok(None)
        } else {
            Err(Win32Error::RegistryFailed(format!(
                "RegOpenKeyExW({subkey}) failed with code {}",
                err.0
            )))
        }
    }

    fn create_key(subkey: &str, access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Result<RegKeyGuard, Win32Error> {
        let wide_subkey = to_wide_nul(subkey);
        let mut hkey = HKEY::default();
        let err = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(wide_subkey.as_ptr()),
                0,
                None,
                REG_OPTION_NON_VOLATILE,
                access,
                None,
                &mut hkey,
                None,
            )
        };
        if err == ERROR_SUCCESS {
            Ok(RegKeyGuard(hkey))
        } else {
            Err(Win32Error::RegistryFailed(format!(
                "RegCreateKeyExW({subkey}) failed with code {}",
                err.0
            )))
        }
    }

    fn read_value_bytes(key: HKEY, value_name: &str) -> Result<Option<(REG_VALUE_TYPE, Vec<u8>)>, Win32Error> {
        let wide_name = to_wide_nul(value_name);
        let mut value_type = REG_VALUE_TYPE::default();
        let mut len: u32 = 0;

        let err = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(wide_name.as_ptr()),
                None,
                Some(&mut value_type),
                None,
                Some(&mut len),
            )
        };
        if err == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if err != ERROR_SUCCESS && err != ERROR_MORE_DATA {
            return Err(Win32Error::RegistryFailed(format!(
                "RegQueryValueExW({value_name}) size query failed with code {}",
                err.0
            )));
        }

        let mut buf = vec![0u8; len as usize];
        let err = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(wide_name.as_ptr()),
                None,
                Some(&mut value_type),
                if buf.is_empty() {
                    Some(ptr::null_mut())
                } else {
                    Some(buf.as_mut_ptr())
                },
                Some(&mut len),
            )
        };
        if err == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if err != ERROR_SUCCESS {
            return Err(Win32Error::RegistryFailed(format!(
                "RegQueryValueExW({value_name}) read failed with code {}",
                err.0
            )));
        }

        buf.truncate(len as usize);
        Ok(Some((value_type, buf)))
    }

    fn delete_value_if_present(subkey: &str, value_name: &str) -> Result<(), Win32Error> {
        let Some(key) = open_key(subkey, KEY_SET_VALUE)? else {
            return Ok(());
        };
        let wide_name = to_wide_nul(value_name);
        let err = unsafe { RegDeleteValueW(key.0, PCWSTR(wide_name.as_ptr())) };
        if err == ERROR_SUCCESS || err == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(Win32Error::RegistryFailed(format!(
                "RegDeleteValueW({subkey}\\{value_name}) failed with code {}",
                err.0
            )))
        }
    }

    pub fn is_launch_at_startup_enabled() -> Result<bool, Win32Error> {
        let Some(run_key) = open_key(RUN_SUBKEY, KEY_READ)? else {
            return Ok(false);
        };
        let Some((value_type, bytes)) = read_value_bytes(run_key.0, APP_VALUE_NAME)? else {
            return Ok(false);
        };
        if value_type != REG_SZ {
            return Ok(false);
        }
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|&u| u != 0)
            .collect();
        let text = String::from_utf16_lossy(&units);
        if text.trim().is_empty() {
            return Ok(false);
        }

        if let Some(approved_key) = open_key(STARTUP_APPROVED_SUBKEY, KEY_READ)? {
            if let Some((_, approved_bytes)) = read_value_bytes(approved_key.0, APP_VALUE_NAME)? {
                if is_startup_approved_disabled(&approved_bytes) {
                    return Ok(false);
                }
            }
        }

        Ok(true)
    }

    pub fn set_launch_at_startup(enabled: bool) -> Result<(), Win32Error> {
        if enabled {
            let exe_path = std::env::current_exe().map_err(|err| {
                Win32Error::RegistryFailed(format!("could not locate executable: {err}"))
            })?;
            let command = format_startup_command(&exe_path);
            let wide_value = to_wide_nul(&command);
            let value_bytes: Vec<u8> = wide_value
                .into_iter()
                .flat_map(u16::to_le_bytes)
                .collect();

            let key = create_key(RUN_SUBKEY, KEY_SET_VALUE)?;
            let wide_name = to_wide_nul(APP_VALUE_NAME);
            let err = unsafe {
                RegSetValueExW(
                    key.0,
                    PCWSTR(wide_name.as_ptr()),
                    0,
                    REG_SZ,
                    Some(&value_bytes),
                )
            };
            if err != ERROR_SUCCESS {
                return Err(Win32Error::RegistryFailed(format!(
                    "RegSetValueExW({APP_VALUE_NAME}) failed with code {}",
                    err.0
                )));
            }

            // Clear any stale Task Manager "Disabled" state so startup actually takes effect.
            delete_value_if_present(STARTUP_APPROVED_SUBKEY, APP_VALUE_NAME)?;
            Ok(())
        } else {
            delete_value_if_present(RUN_SUBKEY, APP_VALUE_NAME)
        }
    }
}

/// Check whether File Wheel is configured to launch automatically when Windows signs in.
pub fn is_launch_at_startup_enabled() -> Result<bool, Win32Error> {
    #[cfg(windows)]
    {
        platform::is_launch_at_startup_enabled()
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

/// Enable or disable automatic launch on Windows sign-in via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
pub fn set_launch_at_startup(enabled: bool) -> Result<(), Win32Error> {
    #[cfg(windows)]
    {
        platform::set_launch_at_startup(enabled)
    }
    #[cfg(not(windows))]
    {
        let _ = enabled;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn format_startup_command_quotes_paths_and_strips_verbatim_prefix() {
        let normal = PathBuf::from(r"C:\Users\Test\AppData\Local\File Wheel\fw-app.exe");
        assert_eq!(
            format_startup_command(&normal),
            r#""C:\Users\Test\AppData\Local\File Wheel\fw-app.exe""#
        );

        let verbatim = PathBuf::from(r"\\?\D:\Apps\FileWheel.exe");
        assert_eq!(
            format_startup_command(&verbatim),
            r#""D:\Apps\FileWheel.exe""#
        );

        let simple = PathBuf::from(r"D:\FileWheel.exe");
        assert_eq!(format_startup_command(&simple), r#""D:\FileWheel.exe""#);
    }

    #[test]
    fn startup_approved_disabled_checks_odd_first_byte() {
        assert!(!is_startup_approved_disabled(&[]));
        assert!(!is_startup_approved_disabled(&[0x02, 0x00, 0x00, 0x00]));
        assert!(!is_startup_approved_disabled(&[0x06, 0x00, 0x00, 0x00]));
        assert!(is_startup_approved_disabled(&[0x03, 0x00, 0x00, 0x00]));
        assert!(is_startup_approved_disabled(&[0x01, 0x00, 0x00, 0x00]));
    }
}
