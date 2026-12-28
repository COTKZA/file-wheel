use std::fmt;

#[derive(Debug)]
pub enum Win32Error {
    UnsupportedPlatform,
    HookInstallFailed(String),
    ShellQueryFailed(String),
    RegistryFailed(String),
    SingleInstanceFailed(String),
    RecycleFailed(String),
    ClipboardFailed(String),
    NotImplemented(&'static str),
}

impl fmt::Display for Win32Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPlatform => write!(f, "fw-win32 is only supported on Windows"),
            Self::HookInstallFailed(msg) => write!(f, "failed to install mouse hook: {msg}"),
            Self::ShellQueryFailed(msg) => write!(f, "failed to query Explorer selection: {msg}"),
            Self::RegistryFailed(msg) => write!(f, "failed to access Windows startup registry: {msg}"),
            Self::SingleInstanceFailed(msg) => {
                write!(f, "failed to initialize single-instance lock: {msg}")
            }
            Self::RecycleFailed(msg) => {
                write!(f, "failed to move file(s) to Recycle Bin: {msg}")
            }
            Self::ClipboardFailed(msg) => {
                write!(f, "failed to update Windows clipboard: {msg}")
            }
            Self::NotImplemented(msg) => write!(f, "not yet implemented: {msg}"),
        }
    }
}

impl std::error::Error for Win32Error {}
