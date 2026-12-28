use std::fs;
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use image::GenericImageView;

use crate::convert::format::is_svg_file;
use crate::convert::raster::encode_raster_with_quality;
use crate::imaging::{decode_image, decode_svg};
use crate::naming::reserve_unique_suffixed_output_path_in_dir;
use crate::{ConvertError, ConvertOptions, ImageFormat};

/// Built-in image downscaling presets exposed on the radial wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResizePreset {
    Half,
    Max1920,
    Max1080,
}

impl ResizePreset {
    pub const ALL: [ResizePreset; 3] = [
        ResizePreset::Half,
        ResizePreset::Max1920,
        ResizePreset::Max1080,
    ];

    /// Stable identifier used by wheel IPC payloads and icons.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Half => "resize-50",
            Self::Max1920 => "resize-1920",
            Self::Max1080 => "resize-1080",
        }
    }

    /// Concise display label shown on the radial wheel slice.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Half => "50%",
            Self::Max1920 => "1920 px",
            Self::Max1080 => "1080 px",
        }
    }

    /// Filename suffix appended before the output extension.
    pub const fn suffix(self) -> &'static str {
        match self {
            Self::Half => "_50pct",
            Self::Max1920 => "_1920px",
            Self::Max1080 => "_1080px",
        }
    }

    /// Compute target dimensions while preserving aspect ratio.
    ///
    /// `Max1920` and `Max1080` never upscale images that already fit within the limit.
    pub fn target_dimensions(self, width: u32, height: u32) -> (u32, u32) {
        let w = width.max(1);
        let h = height.max(1);
        match self {
            Self::Half => ((w / 2).max(1), (h / 2).max(1)),
            Self::Max1920 => fit_longest_side(w, h, 1920),
            Self::Max1080 => fit_longest_side(w, h, 1080),
        }
    }
}

fn fit_longest_side(width: u32, height: u32, max_side: u32) -> (u32, u32) {
    if width <= max_side && height <= max_side {
        return (width, height);
    }
    let scale = max_side as f64 / width.max(height) as f64;
    let new_w = (width as f64 * scale).round().max(1.0) as u32;
    let new_h = (height as f64 * scale).round().max(1.0) as u32;
    (new_w, new_h)
}

fn output_format_for_source(input: &Path) -> ImageFormat {
    match ImageFormat::from_path(input) {
        Some(fmt @ (ImageFormat::Png | ImageFormat::Jpg | ImageFormat::Webp | ImageFormat::Ico | ImageFormat::Bmp)) => fmt,
        _ => ImageFormat::Png,
    }
}

/// Resize a single image using `preset`, saving to a non-colliding suffixed filename.
///
/// Preserves the source format (falling back to PNG for GIF/TIFF) and applies `options.quality`
/// for JPEG outputs. Never overwrites or deletes the original file.
pub fn resize_file_with_options(
    input: &Path,
    preset: ResizePreset,
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    if !input.exists() {
        return Err(ConvertError::FileNotFound(input.to_path_buf()));
    }

    let out_fmt = output_format_for_source(input);
    let resized = if is_svg_file(input) {
        let max_side = match preset {
            ResizePreset::Half => None,
            ResizePreset::Max1920 => Some(1920),
            ResizePreset::Max1080 => Some(1080),
        };
        let img = decode_svg(input, max_side)?;
        if preset == ResizePreset::Half {
            let (orig_w, orig_h) = img.dimensions();
            let (new_w, new_h) = preset.target_dimensions(orig_w, orig_h);
            img.resize_exact(new_w, new_h, FilterType::Lanczos3)
        } else {
            img
        }
    } else {
        let img = decode_image(input)?;
        let (orig_w, orig_h) = img.dimensions();
        let (new_w, new_h) = preset.target_dimensions(orig_w, orig_h);

        if (new_w, new_h) != (orig_w, orig_h) {
            img.resize_exact(new_w, new_h, FilterType::Lanczos3)
        } else {
            img
        }
    };

    let output = reserve_unique_suffixed_output_path_in_dir(
        input,
        preset.suffix(),
        out_fmt,
        options.output_dir.as_deref(),
    )?;

    if let Err(err) = encode_raster_with_quality(&resized, &output, out_fmt, options.quality) {
        let _ = fs::remove_file(&output);
        return Err(err);
    }
    Ok(output)
}
