use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, GenericImageView, ImageFormat as ImgFormat};

use crate::imaging::{decode_image, flatten_to_rgb8};
use crate::{ConvertError, ImageFormat};

/// Convert raster image formats (PNG, JPG, WEBP, ICO, BMP) with default quality (`90`).
pub fn convert_raster(
    input: &Path,
    output: &Path,
    target: ImageFormat,
) -> Result<(), ConvertError> {
    convert_raster_with_quality(input, output, target, 90)
}

/// Convert raster image formats with configurable JPEG quality (`50..=100`).
///
/// Pure-Rust WEBP encoding in `image` v0.25 is lossless.
pub fn convert_raster_with_quality(
    input: &Path,
    output: &Path,
    target: ImageFormat,
    quality: u8,
) -> Result<(), ConvertError> {
    let img = decode_image(input)?;
    encode_raster_with_quality(&img, output, target, quality)
}

/// Encode an already-decoded image to `target` raster format with configurable JPEG quality.
pub(crate) fn encode_raster_with_quality(
    img: &DynamicImage,
    output: &Path,
    target: ImageFormat,
    quality: u8,
) -> Result<(), ConvertError> {
    let q = quality.clamp(50, 100);

    match target {
        ImageFormat::Png => {
            img.save_with_format(output, ImgFormat::Png)
                .map_err(|e| ConvertError::Encode(e.to_string()))?;
        }
        ImageFormat::Jpg => {
            let rgb = flatten_to_rgb8(img);
            let file = File::create(output)?;
            let mut writer = BufWriter::new(file);
            let mut encoder = JpegEncoder::new_with_quality(&mut writer, q);
            encoder
                .encode_image(&rgb)
                .map_err(|e| ConvertError::Encode(e.to_string()))?;
        }
        ImageFormat::Webp => {
            img.save_with_format(output, ImgFormat::WebP)
                .map_err(|e| ConvertError::Encode(e.to_string()))?;
        }
        ImageFormat::Ico => {
            let (w, h) = img.dimensions();
            if w > 256 || h > 256 {
                let sized = img.thumbnail(256, 256);
                sized
                    .save_with_format(output, ImgFormat::Ico)
                    .map_err(|e| ConvertError::Encode(e.to_string()))?;
            } else {
                img.save_with_format(output, ImgFormat::Ico)
                    .map_err(|e| ConvertError::Encode(e.to_string()))?;
            }
        }
        ImageFormat::Bmp => {
            let rgb = flatten_to_rgb8(img);
            rgb.save_with_format(output, ImgFormat::Bmp)
                .map_err(|e| ConvertError::Encode(e.to_string()))?;
        }
        ImageFormat::Pdf => {
            return Err(ConvertError::UnsupportedFormat("pdf".to_string()));
        }
    }

    Ok(())
}
