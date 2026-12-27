use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;

use crate::raster::{decode_image, flatten_to_rgb8};
use crate::ConvertError;

/// Maximum PDF 1.4 page dimension in points (200 inches * 72 pt/in).
const MAX_PDF_DIMENSION_PT: f64 = 14_400.0;

/// Wrap an input image into a single-page PDF 1.4 document with embedded JPEG stream.
pub fn convert_to_pdf(input: &Path, output: &Path) -> Result<(), ConvertError> {
    let img = decode_image(input)?;
    let rgb = flatten_to_rgb8(&img);
    let (width_px, height_px) = rgb.dimensions();

    if width_px == 0 || height_px == 0 {
        return Err(ConvertError::Decode("image has zero dimensions".to_string()));
    }

    let mut jpeg_bytes = Vec::new();
    {
        let mut encoder = JpegEncoder::new_with_quality(&mut jpeg_bytes, 92);
        encoder
            .encode_image(&rgb)
            .map_err(|e| ConvertError::Encode(e.to_string()))?;
    }

    // Map pixels to PDF points, scaling down only if exceeding PDF 1.4 page bounds.
    let mut page_w = width_px as f64;
    let mut page_h = height_px as f64;
    let max_side = page_w.max(page_h);
    if max_side > MAX_PDF_DIMENSION_PT {
        let scale = MAX_PDF_DIMENSION_PT / max_side;
        page_w *= scale;
        page_h *= scale;
    }

    let pdf_bytes = build_single_image_pdf(width_px, height_px, page_w, page_h, &jpeg_bytes);
    let file = File::create(output)?;
    let mut writer = BufWriter::new(file);
    writer.write_all(&pdf_bytes)?;
    writer.flush()?;
    Ok(())
}

fn build_single_image_pdf(
    width_px: u32,
    height_px: u32,
    page_w: f64,
    page_h: f64,
    jpeg_bytes: &[u8],
) -> Vec<u8> {
    let mut pdf = Vec::with_capacity(jpeg_bytes.len() + 1024);
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets: Vec<usize> = Vec::with_capacity(5);

    // 1: Catalog
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n");

    // 2: Pages
    offsets.push(pdf.len());
    pdf.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n");

    // 3: Page
    offsets.push(pdf.len());
    let page_obj = format!(
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w:.2} {page_h:.2}] /Resources << /XObject << /Im0 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
    );
    pdf.extend_from_slice(page_obj.as_bytes());

    // 4: Image XObject (DCTDecode JPEG)
    offsets.push(pdf.len());
    let img_header = format!(
        "4 0 obj\n<< /Type /XObject /Subtype /Image /Width {width_px} /Height {height_px} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
        jpeg_bytes.len()
    );
    pdf.extend_from_slice(img_header.as_bytes());
    pdf.extend_from_slice(jpeg_bytes);
    pdf.extend_from_slice(b"\nendstream\nendobj\n");

    // 5: Page content stream drawing the image across the full page
    let content = format!("q\n{page_w:.2} 0 0 {page_h:.2} 0 0 cm\n/Im0 Do\nQ\n");
    offsets.push(pdf.len());
    let content_obj = format!(
        "5 0 obj\n<< /Length {} >>\nstream\n{content}endstream\nendobj\n",
        content.len()
    );
    pdf.extend_from_slice(content_obj.as_bytes());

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
