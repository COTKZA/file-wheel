pub mod format;
pub mod raster;

use std::fs;
use std::path::{Path, PathBuf};

pub use format::ImageFormat;

use crate::naming::reserve_unique_output_path_in_dir;
use crate::ConvertError;

/// Configurable output options for conversion and PDF merging.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertOptions {
    /// JPEG compression quality (`50..=100`) used for JPG outputs and JPEG-backed PDF pages.
    pub quality: u8,
    /// Optional explicit output directory. When `None`, outputs are saved beside each source file.
    pub output_dir: Option<PathBuf>,
}

impl Default for ConvertOptions {
    fn default() -> Self {
        Self {
            quality: 90,
            output_dir: None,
        }
    }
}

/// Convert a single image file into `target` format, saving beside the original file.
pub fn convert_file(input: &Path, target: ImageFormat) -> Result<PathBuf, ConvertError> {
    convert_file_with_options(input, target, &ConvertOptions::default())
}

/// Convert a single image file into `target` format using `options`.
pub fn convert_file_with_options(
    input: &Path,
    target: ImageFormat,
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    if !input.exists() {
        return Err(ConvertError::FileNotFound(input.to_path_buf()));
    }

    let output = reserve_unique_output_path_in_dir(input, target, options.output_dir.as_deref())?;

    let result = match target {
        ImageFormat::Pdf => {
            crate::merge::pdf::convert_to_pdf_with_quality(input, &output, options.quality)
        }
        _ => raster::convert_raster_with_quality(input, &output, target, options.quality),
    };

    if let Err(err) = result {
        let _ = fs::remove_file(&output);
        return Err(err);
    }

    Ok(output)
}

/// Convert multiple image files into `target` format.
pub fn convert_batch(
    inputs: &[PathBuf],
    target: ImageFormat,
) -> Vec<Result<PathBuf, ConvertError>> {
    convert_batch_with_options(inputs, target, &ConvertOptions::default())
}

/// Convert multiple image files into `target` format using `options`.
pub fn convert_batch_with_options(
    inputs: &[PathBuf],
    target: ImageFormat,
    options: &ConvertOptions,
) -> Vec<Result<PathBuf, ConvertError>> {
    inputs
        .iter()
        .map(|path| convert_file_with_options(path, target, options))
        .collect()
}
