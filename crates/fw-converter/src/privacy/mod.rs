use std::fs;
use std::path::{Path, PathBuf};

use image::metadata::Orientation;
use image::{ImageDecoder, ImageReader};

use crate::convert::raster::encode_raster_with_quality;
use crate::imaging::decode_image;
use crate::naming::reserve_unique_suffixed_output_path_in_dir;
use crate::{ConvertError, ConvertOptions, ImageFormat};

const PNG_SIG: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];

/// Remove EXIF, GPS, camera, XMP, and text metadata from an image, saving `<name>_clean.<ext>`.
///
/// Uses lossless binary chunk/segment stripping for upright JPEG and PNG files so pixel quality
/// never degrades; rotated images (with EXIF orientation) or other formats are auto-oriented
/// and cleanly re-encoded.
pub fn strip_metadata_with_options(
    input: &Path,
    options: &ConvertOptions,
) -> Result<PathBuf, ConvertError> {
    if !input.exists() {
        return Err(ConvertError::FileNotFound(input.to_path_buf()));
    }

    let orientation = read_orientation(input);
    let out_fmt = match ImageFormat::from_path(input) {
        Some(
            fmt @ (ImageFormat::Png
            | ImageFormat::Jpg
            | ImageFormat::Webp
            | ImageFormat::Ico
            | ImageFormat::Bmp),
        ) => fmt,
        _ => ImageFormat::Png,
    };

    let output = reserve_unique_suffixed_output_path_in_dir(
        input,
        "_clean",
        out_fmt,
        options.output_dir.as_deref(),
    )?;

    if orientation == Orientation::NoTransforms {
        if out_fmt == ImageFormat::Jpg {
            if let Ok(raw) = fs::read(input) {
                if let Ok(cleaned) = strip_jpeg_metadata(&raw) {
                    if let Err(err) = fs::write(&output, cleaned) {
                        let _ = fs::remove_file(&output);
                        return Err(err.into());
                    }
                    return Ok(output);
                }
            }
        } else if out_fmt == ImageFormat::Png {
            if let Ok(raw) = fs::read(input) {
                if let Ok(cleaned) = strip_png_metadata(&raw) {
                    if let Err(err) = fs::write(&output, cleaned) {
                        let _ = fs::remove_file(&output);
                        return Err(err.into());
                    }
                    return Ok(output);
                }
            }
        }
    }

    let img = match decode_image(input) {
        Ok(img) => img,
        Err(err) => {
            let _ = fs::remove_file(&output);
            return Err(err);
        }
    };
    if let Err(err) = encode_raster_with_quality(&img, &output, out_fmt, options.quality) {
        let _ = fs::remove_file(&output);
        return Err(err);
    }
    Ok(output)
}

fn read_orientation(input: &Path) -> Orientation {
    ImageReader::open(input)
        .ok()
        .and_then(|r| r.with_guessed_format().ok())
        .and_then(|r| r.into_decoder().ok())
        .and_then(|mut d| d.orientation().ok())
        .unwrap_or(Orientation::NoTransforms)
}

/// Losslessly strip `APP1`–`APP15` (EXIF/GPS/XMP/IPTC) and `COM` segments from a JPEG stream.
fn strip_jpeg_metadata(data: &[u8]) -> Result<Vec<u8>, ConvertError> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(ConvertError::Decode("not a valid JPEG stream".to_string()));
    }

    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&[0xFF, 0xD8]); // SOI

    let mut pos = 2usize;
    while pos < data.len() {
        if data[pos] != 0xFF {
            return Err(ConvertError::Decode("corrupt JPEG marker stream".to_string()));
        }
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            break;
        }
        let marker = data[pos];
        pos += 1;

        // End of Image
        if marker == 0xD9 {
            out.extend_from_slice(&[0xFF, 0xD9]);
            return Ok(out);
        }

        // Start of Scan: copy remaining entropy-coded image data verbatim.
        if marker == 0xDA {
            out.extend_from_slice(&[0xFF, 0xDA]);
            out.extend_from_slice(&data[pos..]);
            return Ok(out);
        }

        // Standalone markers without length field (TEM / RST0..RST7)
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) {
            out.extend_from_slice(&[0xFF, marker]);
            continue;
        }

        if pos + 2 > data.len() {
            return Err(ConvertError::Decode("truncated JPEG segment".to_string()));
        }
        let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > data.len() {
            return Err(ConvertError::Decode("invalid JPEG segment length".to_string()));
        }

        // Strip APP1..APP15 (0xE1..=0xEF) and COM (0xFE), except APP2 color profiles (`ICC_PROFILE\0`).
        // Keep APP0 (JFIF) and image quantization/Huffman tables intact.
        let is_icc_profile =
            marker == 0xE2 && data[pos + 2..pos + seg_len].starts_with(b"ICC_PROFILE\0");
        let should_strip = ((0xE1..=0xEF).contains(&marker) && !is_icc_profile) || marker == 0xFE;
        if !should_strip {
            out.extend_from_slice(&[0xFF, marker]);
            out.extend_from_slice(&data[pos..pos + seg_len]);
        }
        pos += seg_len;
    }

    Ok(out)
}

/// Losslessly strip `eXIf`, `tEXt`, `iTXt`, `zTXt`, and `tIME` chunks from a PNG stream.
fn strip_png_metadata(data: &[u8]) -> Result<Vec<u8>, ConvertError> {
    if data.len() < 8 || data[0..8] != PNG_SIG {
        return Err(ConvertError::Decode("not a valid PNG stream".to_string()));
    }

    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&PNG_SIG);

    let mut pos = 8usize;
    while pos + 12 <= data.len() {
        let length = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]])
            as usize;
        let chunk_end = pos
            .checked_add(12)
            .and_then(|n| n.checked_add(length))
            .filter(|&end| end <= data.len())
            .ok_or_else(|| ConvertError::Decode("truncated PNG chunk".to_string()))?;

        let chunk_type = &data[pos + 4..pos + 8];
        let should_strip = matches!(
            chunk_type,
            b"eXIf" | b"tEXt" | b"iTXt" | b"zTXt" | b"tIME"
        );
        if !should_strip {
            out.extend_from_slice(&data[pos..chunk_end]);
        }

        pos = chunk_end;
        if chunk_type == b"IEND" {
            break;
        }
    }

    Ok(out)
}

