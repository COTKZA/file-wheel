use std::path::Path;

/// Supported target image formats displayed on the radial wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Png,
    Jpg,
    Webp,
    Pdf,
    Ico,
    Bmp,
}

impl ImageFormat {
    pub const ALL: [ImageFormat; 6] = [
        ImageFormat::Png,
        ImageFormat::Jpg,
        ImageFormat::Webp,
        ImageFormat::Pdf,
        ImageFormat::Ico,
        ImageFormat::Bmp,
    ];

    /// Primary lowercase file extension without leading dot.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpg => "jpg",
            Self::Webp => "webp",
            Self::Pdf => "pdf",
            Self::Ico => "ico",
            Self::Bmp => "bmp",
        }
    }

    /// Uppercase display label for the wheel slice.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpg => "JPG",
            Self::Webp => "WEBP",
            Self::Pdf => "PDF",
            Self::Ico => "ICO",
            Self::Bmp => "BMP",
        }
    }

    /// Parse a file extension (case-insensitive, with or without leading dot).
    pub fn from_extension(ext: &str) -> Option<Self> {
        let normalized = ext.trim().trim_start_matches('.').to_ascii_lowercase();
        match normalized.as_str() {
            "png" => Some(Self::Png),
            "jpg" | "jpeg" => Some(Self::Jpg),
            "webp" => Some(Self::Webp),
            "pdf" => Some(Self::Pdf),
            "ico" => Some(Self::Ico),
            "bmp" => Some(Self::Bmp),
            _ => None,
        }
    }

    /// Detect format from a file path's extension.
    pub fn from_path(path: &Path) -> Option<Self> {
        path.extension()
            .and_then(|e| e.to_str())
            .and_then(Self::from_extension)
    }

    /// Check whether `path` is a supported raster or SVG source image that File Wheel can convert.
    pub fn is_convertible_source(path: &Path) -> bool {
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            return false;
        };
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "webp" | "ico" | "bmp" | "gif" | "tif" | "tiff" | "svg"
        )
    }

    /// Return all target formats, hiding `source` format when provided.
    pub fn targets_excluding(source: Option<Self>) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|fmt| Some(*fmt) != source)
            .collect()
    }
}

/// Check whether `path` has a `.svg` extension (case-insensitive).
pub fn is_svg_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("svg"))
        .unwrap_or(false)
}
