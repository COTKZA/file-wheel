use std::fs;
use std::path::Path;

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage, Rgba, RgbaImage};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};

use crate::convert::format::is_svg_file;
use crate::ConvertError;

const SVG_MIN_CONVERT_LONG_SIDE: f32 = 512.0;
const SVG_MAX_SIDE: f32 = 8192.0;

/// Decode a source raster image (applying EXIF orientation) or rasterize an SVG vector.
pub(crate) fn decode_image(input: &Path) -> Result<DynamicImage, ConvertError> {
    if is_svg_file(input) {
        return decode_svg(input, None);
    }

    let reader = ImageReader::open(input)?
        .with_guessed_format()
        .map_err(|e| ConvertError::Decode(e.to_string()))?;

    let mut decoder = reader
        .into_decoder()
        .map_err(|e| ConvertError::Decode(e.to_string()))?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);

    let mut img =
        DynamicImage::from_decoder(decoder).map_err(|e| ConvertError::Decode(e.to_string()))?;
    if orientation != Orientation::NoTransforms {
        img.apply_orientation(orientation);
    }
    Ok(img)
}

/// Rasterize an SVG file cleanly into RGBA8.
///
/// When `target_max_side` is `Some(max)`, scales proportionally so the longest side equals `max`.
/// When `None`, upscales tiny icons (e.g. `24x24`) so the longest side is at least `512 px`.
pub(crate) fn decode_svg(
    input: &Path,
    target_max_side: Option<u32>,
) -> Result<DynamicImage, ConvertError> {
    let svg_bytes = fs::read(input)?;
    let tree = Tree::from_data(&svg_bytes, &Options::default())
        .map_err(|e| ConvertError::Decode(format!("invalid SVG: {e}")))?;

    let size = tree.size();
    let src_w = size.width().max(1.0);
    let src_h = size.height().max(1.0);
    let longest = src_w.max(src_h);

    let scale = match target_max_side {
        Some(max) => (max as f32).clamp(1.0, SVG_MAX_SIDE) / longest,
        None => {
            if longest < SVG_MIN_CONVERT_LONG_SIDE {
                SVG_MIN_CONVERT_LONG_SIDE / longest
            } else if longest > SVG_MAX_SIDE {
                SVG_MAX_SIDE / longest
            } else {
                1.0
            }
        }
    };

    let out_w = (src_w * scale).round().clamp(1.0, SVG_MAX_SIDE) as u32;
    let out_h = (src_h * scale).round().clamp(1.0, SVG_MAX_SIDE) as u32;

    let mut pixmap = Pixmap::new(out_w, out_h)
        .ok_or_else(|| ConvertError::Decode("failed to allocate SVG pixmap".to_string()))?;

    let transform = Transform::from_scale(out_w as f32 / src_w, out_h as f32 / src_h);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // tiny-skia outputs premultiplied RGBA; un-premultiply cleanly for standard RGBA8 encoders.
    let mut rgba = RgbaImage::new(out_w, out_h);
    for (dst, src) in rgba.pixels_mut().zip(pixmap.pixels()) {
        let a = src.alpha();
        if a == 0 {
            *dst = Rgba([0, 0, 0, 0]);
        } else if a == 255 {
            *dst = Rgba([src.red(), src.green(), src.blue(), 255]);
        } else {
            let af = a as f32 / 255.0;
            let r = (src.red() as f32 / af).round().clamp(0.0, 255.0) as u8;
            let g = (src.green() as f32 / af).round().clamp(0.0, 255.0) as u8;
            let b = (src.blue() as f32 / af).round().clamp(0.0, 255.0) as u8;
            *dst = Rgba([r, g, b, a]);
        }
    }

    Ok(DynamicImage::ImageRgba8(rgba))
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

/// Decode a raster image (applying EXIF orientation) or SVG vector into `(width, height, rgba, png_bytes)`
/// for lossless Windows clipboard copy (`PNG` + `CF_DIB`).
pub fn decode_image_for_clipboard(input: &Path) -> Result<(u32, u32, Vec<u8>, Vec<u8>), ConvertError> {
    if !input.exists() {
        return Err(ConvertError::FileNotFound(input.to_path_buf()));
    }
    let img = decode_image(input)?;
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();

    let mut png_bytes = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
    image::ImageEncoder::write_image(
        encoder,
        rgba.as_raw(),
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| ConvertError::Encode(format!("failed to encode clipboard PNG: {e}")))?;

    Ok((width, height, rgba.into_raw(), png_bytes))
}
