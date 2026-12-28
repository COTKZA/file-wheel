use std::fmt;
use std::path::PathBuf;

#[derive(Debug)]
pub enum ConvertError {
    EmptyInput,
    FileNotFound(PathBuf),
    InvalidFileName(PathBuf),
    UnsupportedFormat(String),
    Decode(String),
    Encode(String),
    PasswordRequired,
    InvalidPassword,
    NotImplemented(&'static str),
    Io(std::io::Error),
}

impl fmt::Display for ConvertError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "no input files provided"),
            Self::FileNotFound(p) => write!(f, "source file not found: {}", p.display()),
            Self::InvalidFileName(p) => write!(f, "invalid file name: {}", p.display()),
            Self::UnsupportedFormat(ext) => write!(f, "unsupported format: {ext}"),
            Self::Decode(msg) => write!(f, "failed to decode: {msg}"),
            Self::Encode(msg) => write!(f, "failed to encode output: {msg}"),
            Self::PasswordRequired => write!(f, "archive is password-protected"),
            Self::InvalidPassword => write!(f, "incorrect archive password"),
            Self::NotImplemented(msg) => write!(f, "not yet implemented: {msg}"),
            Self::Io(err) => write!(f, "I/O error: {err}"),
        }
    }
}

impl std::error::Error for ConvertError {}

impl From<std::io::Error> for ConvertError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}
