use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::{GenericImageView, ImageFormat as ImgFormat};

use crate::imaging::{decode_image, flatten_to_rgb8};
use crate::{ConvertError, ImageFormat};

/// Convert raster image formats (PNG, JPG, WEBP, ICO, BMP).
pub fn convert_raster(
    input: &Path,
    output: &Path,
    target: ImageFormat,
) -> Result<(), ConvertError> {
    let img = decode_image(input)?;

    match target {
        ImageFormat::Png => {
            img.save_with_format(output, ImgFormat::Png)
                .map_err(|e| ConvertError::Encode(e.to_string()))?;
        }
        ImageFormat::Jpg => {
            let rgb = flatten_to_rgb8(&img);
            let file = File::create(output)?;
            let mut writer = BufWriter::new(file);
            let mut encoder = JpegEncoder::new_with_quality(&mut writer, 92);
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
            let sized = if w > 256 || h > 256 {
                img.thumbnail(256, 256)
            } else {
                img
            };
            sized
                .save_with_format(output, ImgFormat::Ico)
                .map_err(|e| ConvertError::Encode(e.to_string()))?;
        }
        ImageFormat::Bmp => {
            let rgb = flatten_to_rgb8(&img);
            rgb.save_with_format(output, ImgFormat::Bmp)
                .map_err(|e| ConvertError::Encode(e.to_string()))?;
        }
        ImageFormat::Pdf => {
            return Err(ConvertError::UnsupportedFormat("pdf".to_string()));
        }
    }

    Ok(())
}
