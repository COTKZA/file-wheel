use std::fs;
use std::path::{Path, PathBuf};

use crate::convert::format::is_svg_file;
use crate::convert::raster::encode_raster_with_quality;
use crate::imaging::{decode_image, decode_svg};
use crate::naming::reserve_unique_suffixed_output_path_in_dir;
use crate::{ConvertError, ConvertOptions, ImageFormat};

/// Supported orthogonal image rotation / flip operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotateDirection {
    Cw90,
    Ccw90,
    FlipH,
}

impl RotateDirection {
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Cw90 => "_rot90",
            Self::Ccw90 => "_rot270",
            Self::FlipH => "_fliph",
        }
    }
}

fn output_format_for_source(input: &Path) -> ImageFormat {
    match ImageFormat::from_path(input) {
        Some(fmt @ (ImageFormat::Png | ImageFormat::Jpg | ImageFormat::Webp | ImageFormat::Ico | ImageFormat::Bmp)) => fmt,
        _ => ImageFormat::Png,
    }
}

/// Auto-orient (EXIF) and rotate/flip a raster or SVG image, saving to a non-colliding suffixed copy.
pub fn rotate_image_with_options(
    input: &Path,
    direction: RotateDirection,
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    if !input.exists() {
        return Err(ConvertError::FileNotFound(input.to_path_buf()));
    }

    let out_fmt = output_format_for_source(input);
    let img = if is_svg_file(input) {
        decode_svg(input, None)?
    } else {
        decode_image(input)?
    };

    let transformed = match direction {
        RotateDirection::Cw90 => img.rotate90(),
        RotateDirection::Ccw90 => img.rotate270(),
        RotateDirection::FlipH => img.fliph(),
    };

    let output = reserve_unique_suffixed_output_path_in_dir(
        input,
        direction.suffix(),
        out_fmt,
        options.output_dir.as_deref(),
    )?;

    if let Err(err) = encode_raster_with_quality(&transformed, &output, out_fmt, options.quality) {
        let _ = fs::remove_file(&output);
        return Err(err);
    }

    Ok(output)
}
