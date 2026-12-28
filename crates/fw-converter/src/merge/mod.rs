pub mod pdf;
pub mod zip;

use std::path::PathBuf;

use crate::{unique_merged_output_path_in_dir, ConvertError, ConvertOptions};

/// Merge multiple image files sequentially into one multi-page PDF saved beside the first file.
pub fn merge_to_pdf(inputs: &[PathBuf]) -> Result<PathBuf, ConvertError> {
    merge_to_pdf_with_options(inputs, &ConvertOptions::default())
}

/// Merge multiple image files sequentially into one multi-page PDF using `options`.
pub fn merge_to_pdf_with_options(
    inputs: &[PathBuf],
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    if inputs.is_empty() {
        return Err(ConvertError::EmptyInput);
    }
    for path in inputs {
        if !path.exists() {
            return Err(ConvertError::FileNotFound(path.clone()));
        }
    }

    let output = unique_merged_output_path_in_dir(inputs, "pdf", options.output_dir.as_deref())?;
    pdf::merge_images_to_pdf_with_quality(inputs, &output, options.quality)?;
    Ok(output)
}

/// Combine one or more files into a single `.zip` archive saved beside the first file.
pub fn merge_to_zip(inputs: &[PathBuf]) -> Result<PathBuf, ConvertError> {
    merge_to_zip_with_options(inputs, &ConvertOptions::default())
}

/// Combine one or more files into a single `.zip` archive using `options`.
pub fn merge_to_zip_with_options(
    inputs: &[PathBuf],
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    if inputs.is_empty() {
        return Err(ConvertError::EmptyInput);
    }
    for path in inputs {
        if !path.exists() {
            return Err(ConvertError::FileNotFound(path.clone()));
        }
    }

    let output = unique_merged_output_path_in_dir(inputs, "zip", options.output_dir.as_deref())?;
    zip::merge_files_to_zip(inputs, &output)?;
    Ok(output)
}
