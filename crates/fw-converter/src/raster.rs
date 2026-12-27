use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, GenericImageView, ImageFormat as ImgFormat, ImageReader, Rgb, RgbImage};

use crate::{ConvertError, ImageFormat};

/// Decode a source image from disk, guessing format from content when needed.
pub(crate) fn decode_image(input: &Path) -> Result<DynamicImage, ConvertError> {
    let reader = ImageReader::open(input)?
        .with_guessed_format()
        .map_err(|e| ConvertError::Decode(e.to_string()))?;

    reader
        .decode()
        .map_err(|e| ConvertError::Decode(e.to_string()))
}

/// Flatten an RGBA image onto a solid white background for formats without transparency (JPG/PDF).
pub(crate) fn flatten_to_rgb8(img: &DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut rgb = RgbImage::new(width, height);

    for (x, y, pixel) in rgba.enumerate_pixels() {
        let [r, g, b, a] = pixel.0;
        let alpha = a as u16;
        let inv_alpha = 255 - alpha;
        let out_r = ((r as u16 * alpha + 255 * inv_alpha + 127) / 255) as u8;
        let out_g = ((g as u16 * alpha + 255 * inv_alpha + 127) / 255) as u8;
        let out_b = ((b as u16 * alpha + 255 * inv_alpha + 127) / 255) as u8;
        rgb.put_pixel(x, y, Rgb([out_r, out_g, out_b]));
    }

    rgb
}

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
