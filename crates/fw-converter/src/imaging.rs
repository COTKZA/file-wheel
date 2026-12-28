use std::path::Path;

use image::{DynamicImage, ImageReader, Rgb, RgbImage};

use crate::ConvertError;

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
