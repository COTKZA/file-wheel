use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use rayon::prelude::*;

use crate::imaging::{decode_image, flatten_to_rgb8};
use crate::ConvertError;

/// Maximum PDF 1.4 page dimension in points (200 inches * 72 pt/in).
const MAX_PDF_DIMENSION_PT: f64 = 14_400.0;

struct EncodedPdfPage {
    width_px: u32,
    height_px: u32,
    page_w: f64,
    page_h: f64,
    jpeg_bytes: Vec<u8>,
}

/// Wrap a single input image into a one-page PDF 1.4 document with default quality (`90`).
pub fn convert_to_pdf(input: &Path, output: &Path) -> Result<(), ConvertError> {
    convert_to_pdf_with_quality(input, output, 90)
}

/// Wrap a single input image into a one-page PDF 1.4 document with configurable JPEG quality (`50..=100`).
pub fn convert_to_pdf_with_quality(
    input: &Path,
    output: &Path,
    quality: u8,
) -> Result<(), ConvertError> {
    merge_images_to_pdf_with_quality(&[input.to_path_buf()], output, quality)
}

/// Stitch one or more images sequentially into a single multi-page PDF 1.4 document with default quality (`90`).
pub fn merge_images_to_pdf(inputs: &[PathBuf], output: &Path) -> Result<(), ConvertError> {
    merge_images_to_pdf_with_quality(inputs, output, 90)
}

/// Stitch one or more images sequentially into a single multi-page PDF 1.4 document with configurable JPEG quality (`50..=100`).
pub fn merge_images_to_pdf_with_quality(
    inputs: &[PathBuf],
    output: &Path,
    quality: u8,
) -> Result<(), ConvertError> {
    if inputs.is_empty() {
        return Err(ConvertError::EmptyInput);
    }

    let q = quality.clamp(50, 100);
    let pages: Vec<EncodedPdfPage> = inputs
        .par_iter()
        .map(|input| encode_page(input, q))
        .collect::<Result<Vec<_>, _>>()?;

    let pdf_bytes = build_multi_image_pdf(&pages);
    let file = File::create(output)?;
    let mut writer = BufWriter::new(file);
    writer.write_all(&pdf_bytes)?;
    writer.flush()?;
    Ok(())
}

fn encode_page(input: &Path, quality: u8) -> Result<EncodedPdfPage, ConvertError> {
    let img = decode_image(input)?;
    let rgb = flatten_to_rgb8(&img);
    let (width_px, height_px) = rgb.dimensions();

    if width_px == 0 || height_px == 0 {
        return Err(ConvertError::Decode("image has zero dimensions".to_string()));
    }

    let mut jpeg_bytes = Vec::new();
    {
        let mut encoder = JpegEncoder::new_with_quality(&mut jpeg_bytes, quality);
        encoder
            .encode_image(&rgb)
            .map_err(|e| ConvertError::Encode(e.to_string()))?;
    }

    let mut page_w = width_px as f64;
    let mut page_h = height_px as f64;
    let max_side = page_w.max(page_h);
    if max_side > MAX_PDF_DIMENSION_PT {
        let scale = MAX_PDF_DIMENSION_PT / max_side;
        page_w *= scale;
        page_h *= scale;
    }

    Ok(EncodedPdfPage {
        width_px,
        height_px,
        page_w,
        page_h,
        jpeg_bytes,
    })
}

fn build_multi_image_pdf(pages: &[EncodedPdfPage]) -> Vec<u8> {
    let total_jpeg: usize = pages.iter().map(|p| p.jpeg_bytes.len()).sum();
    let mut pdf = Vec::with_capacity(total_jpeg + pages.len() * 512 + 512);
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets: Vec<usize> = Vec::with_capacity(2 + pages.len() * 3);

    // 1: Catalog
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    // 2: Pages root listing all page object IDs (3, 6, 9, ...)
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", 3 + i * 3))
        .collect();
    offsets.push(pdf.len());
    let pages_obj = format!(
        "2 0 obj\n<< /Type /Pages /Kids [{}] /Count {} >>\nendobj\n",
        kids.join(" "),
        pages.len()
    );
    pdf.extend_from_slice(pages_obj.as_bytes());

    // Emit 3 objects per page: Page, Image XObject, Content stream
    for (idx, page) in pages.iter().enumerate() {
        let page_id = 3 + idx * 3;
        let image_id = page_id + 1;
        let content_id = page_id + 2;

        offsets.push(pdf.len());
        let page_obj = format!(
            "{page_id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /XObject << /Im0 {image_id} 0 R >> >> /Contents {content_id} 0 R >>\nendobj\n",
            page.page_w, page.page_h
        );
        pdf.extend_from_slice(page_obj.as_bytes());

        offsets.push(pdf.len());
        let img_header = format!(
            "{image_id} 0 obj\n<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            page.width_px,
            page.height_px,
            page.jpeg_bytes.len()
        );
        pdf.extend_from_slice(img_header.as_bytes());
        pdf.extend_from_slice(&page.jpeg_bytes);
        pdf.extend_from_slice(b"\nendstream\nendobj\n");

        let content = format!(
            "q\n{:.2} 0 0 {:.2} 0 0 cm\n/Im0 Do\nQ\n",
            page.page_w, page.page_h
        );
        offsets.push(pdf.len());
        let content_obj = format!(
            "{content_id} 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n",
            content.len()
        );
        pdf.extend_from_slice(content_obj.as_bytes());
    }

    // Cross-reference table
    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in &offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }

    // Trailer
    let trailer = format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
        offsets.len() + 1
    );
    pdf.extend_from_slice(trailer.as_bytes());

    pdf
}
