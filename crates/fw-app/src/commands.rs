use std::path::PathBuf;

use fw_converter::{convert_batch, ConvertError, ImageFormat};

/// Compute wheel slice targets for the currently selected files.
pub fn available_targets_for_files(files: &[PathBuf]) -> Vec<ImageFormat> {
    let first_ext = files
        .first()
        .and_then(|p| ImageFormat::from_path(p));

    // If all selected files share the same source format, hide that format from the wheel.
    let uniform_source = match first_ext {
        Some(fmt)
            if files
                .iter()
                .all(|p| ImageFormat::from_path(p) == Some(fmt)) =>
        {
            Some(fmt)
        }
        _ => None,
    };

    ImageFormat::targets_excluding(uniform_source)
}

/// Trigger batch conversion for selected files.
pub fn convert_selected_files(
    files: &[PathBuf],
    target: ImageFormat,
) -> Vec<Result<PathBuf, ConvertError>> {
    convert_batch(files, target)
}
