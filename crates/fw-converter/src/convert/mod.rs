pub mod format;
pub mod raster;

use std::path::{Path, PathBuf};

pub use format::ImageFormat;

use crate::{unique_output_path, ConvertError};

/// Convert a single image file into `target` format, saving beside the original file.
pub fn convert_file(input: &Path, target: ImageFormat) -> Result<PathBuf, ConvertError> {
    if !input.exists() {
        return Err(ConvertError::FileNotFound(input.to_path_buf()));
    }

    let output = unique_output_path(input, target)?;

    match target {
        ImageFormat::Pdf => crate::merge::pdf::convert_to_pdf(input, &output)?,
        _ => raster::convert_raster(input, &output, target)?,
    }

    Ok(output)
}

/// Convert multiple image files into `target` format.
pub fn convert_batch(
    inputs: &[PathBuf],
    target: ImageFormat,
) -> Vec<Result<PathBuf, ConvertError>> {
    inputs
        .iter()
        .map(|path| convert_file(path, target))
        .collect()
}
