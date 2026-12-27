pub mod archive;
pub mod error;
pub mod format;
pub mod naming;
pub mod pdf;
pub mod raster;

use std::path::{Path, PathBuf};

pub use error::ConvertError;
pub use format::ImageFormat;
pub use naming::{unique_merged_output_path, unique_output_path};

/// Convert a single image file into `target` format, saving beside the original file.
pub fn convert_file(input: &Path, target: ImageFormat) -> Result<PathBuf, ConvertError> {
    if !input.exists() {
        return Err(ConvertError::FileNotFound(input.to_path_buf()));
    }

    let output = unique_output_path(input, target)?;

    match target {
        ImageFormat::Pdf => pdf::convert_to_pdf(input, &output)?,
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

/// Merge multiple image files sequentially into one multi-page PDF saved beside the first file.
pub fn merge_to_pdf(inputs: &[PathBuf]) -> Result<PathBuf, ConvertError> {
    if inputs.is_empty() {
        return Err(ConvertError::EmptyInput);
    }
    for path in inputs {
        if !path.exists() {
            return Err(ConvertError::FileNotFound(path.clone()));
        }
    }

    let output = unique_merged_output_path(inputs, "pdf")?;
    pdf::merge_images_to_pdf(inputs, &output)?;
    Ok(output)
}

/// Combine one or more files into a single `.zip` archive saved beside the first file.
pub fn merge_to_zip(inputs: &[PathBuf]) -> Result<PathBuf, ConvertError> {
    if inputs.is_empty() {
        return Err(ConvertError::EmptyInput);
    }
    for path in inputs {
        if !path.exists() {
            return Err(ConvertError::FileNotFound(path.clone()));
        }
    }

    let output = unique_merged_output_path(inputs, "zip")?;
    archive::merge_files_to_zip(inputs, &output)?;
    Ok(output)
}
