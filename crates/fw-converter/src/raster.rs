use std::path::Path;

use crate::{ConvertError, ImageFormat};

/// Convert raster image formats (PNG, JPG, WEBP, ICO, BMP).
pub fn convert_raster(
    _input: &Path,
    _output: &Path,
    _target: ImageFormat,
) -> Result<(), ConvertError> {
    Err(ConvertError::NotImplemented("raster conversion engine"))
}
