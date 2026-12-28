pub mod pdf;
pub mod zip;

use std::path::PathBuf;

use crate::{unique_merged_output_path, ConvertError};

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
    zip::merge_files_to_zip(inputs, &output)?;
    Ok(output)
}
