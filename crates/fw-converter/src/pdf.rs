use std::path::Path;

use crate::ConvertError;

/// Wrap an input image into a single-page PDF document.
pub fn convert_to_pdf(_input: &Path, _output: &Path) -> Result<(), ConvertError> {
    Err(ConvertError::NotImplemented("image-to-PDF engine"))
}
