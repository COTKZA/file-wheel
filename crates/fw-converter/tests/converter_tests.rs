use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::DeflateDecoder;
use fw_converter::{
    convert_batch, convert_file, merge_to_pdf, merge_to_zip, unique_output_path, ImageFormat,
};
use image::{ImageFormat as ImgFormat, Rgba, RgbaImage};

fn create_sample_png(path: &Path, width: u32, height: u32) {
    let mut img = RgbaImage::new(width, height);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let alpha = if x < width / 2 { 0 } else { 255 };
        *pixel = Rgba([
            ((x * 255) / width.max(1)) as u8,
            ((y * 255) / height.max(1)) as u8,
            180,
            alpha,
        ]);
    }
    img.save_with_format(path, ImgFormat::Png).unwrap();
}

/// Minimal ZIP reader used in tests to verify local headers, CRC-32, and entry contents.
fn read_zip_entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut entries = Vec::new();
    let mut pos = 0;

    while pos + 4 <= bytes.len() && &bytes[pos..pos + 4] == b"PK\x03\x04" {
        let method = u16::from_le_bytes([bytes[pos + 8], bytes[pos + 9]]);
        let expected_crc = u32::from_le_bytes(bytes[pos + 14..pos + 18].try_into().unwrap());
        let comp_size = u32::from_le_bytes(bytes[pos + 18..pos + 22].try_into().unwrap()) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 26], bytes[pos + 27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;

        let name_start = pos + 30;
        let name = std::str::from_utf8(&bytes[name_start..name_start + name_len])
            .unwrap()
            .to_string();

        let data_start = name_start + name_len + extra_len;
        let comp_data = &bytes[data_start..data_start + comp_size];

        let content = match method {
            0 => comp_data.to_vec(),
            8 => {
                let mut dec = DeflateDecoder::new(comp_data);
                let mut out = Vec::new();
                dec.read_to_end(&mut out).unwrap();
                out
            }
            other => panic!("unexpected compression method {other}"),
        };

        let mut hasher = crc32fast::Hasher::new();
        hasher.update(&content);
        assert_eq!(hasher.finalize(), expected_crc, "CRC mismatch for {name}");

        entries.push((name, content));
        pos = data_start + comp_size;
    }

    assert!(
        bytes[pos..].starts_with(b"PK\x01\x02"),
        "expected central directory header"
    );
    assert!(
        bytes.windows(4).any(|w| w == b"PK\x05\x06"),
        "expected end-of-central-directory record"
    );
    entries
}

#[test]
fn hides_source_format_from_wheel_targets() {
    let targets = ImageFormat::targets_excluding(Some(ImageFormat::Png));
    assert_eq!(targets.len(), 5);
    assert!(!targets.contains(&ImageFormat::Png));
    assert!(targets.contains(&ImageFormat::Jpg));
    assert!(targets.contains(&ImageFormat::Webp));
    assert!(targets.contains(&ImageFormat::Pdf));
    assert!(targets.contains(&ImageFormat::Ico));
    assert!(targets.contains(&ImageFormat::Bmp));
}

#[test]
fn jpeg_extension_maps_to_jpg_and_pdf_is_not_source_image() {
    assert_eq!(ImageFormat::from_extension("JPEG"), Some(ImageFormat::Jpg));
    assert_eq!(ImageFormat::from_extension(".webp"), Some(ImageFormat::Webp));
    assert_eq!(
        ImageFormat::from_path(Path::new("photo.PNG")),
        Some(ImageFormat::Png)
    );
    assert!(ImageFormat::is_convertible_source(Path::new("photo.png")));
    assert!(ImageFormat::is_convertible_source(Path::new("photo.JPEG")));
    assert!(!ImageFormat::is_convertible_source(Path::new("doc.pdf")));
    assert!(!ImageFormat::is_convertible_source(Path::new("notes.txt")));
}

#[test]
fn unique_output_path_appends_incrementing_suffix_on_collision() {
    let dir = std::env::temp_dir().join("fw_converter_naming_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let source = dir.join("sample.png");
    fs::write(&source, b"fake").unwrap();

    let first = unique_output_path(&source, ImageFormat::Jpg).unwrap();
    assert_eq!(first, dir.join("sample.jpg"));
    fs::write(&first, b"existing").unwrap();

    let second = unique_output_path(&source, ImageFormat::Jpg).unwrap();
    assert_eq!(second, dir.join("sample_1.jpg"));
    fs::write(&second, b"existing_1").unwrap();

    let third = unique_output_path(&source, ImageFormat::Jpg).unwrap();
    assert_eq!(third, dir.join("sample_2.jpg"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn converts_png_to_all_supported_formats_and_preserves_original() {
    let dir = std::env::temp_dir().join("fw_converter_all_formats_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // Larger than 256x256 to exercise ICO thumbnail resizing as well.
    let source = dir.join("banner.png");
    create_sample_png(&source, 320, 200);

    for target in [
        ImageFormat::Jpg,
        ImageFormat::Webp,
        ImageFormat::Ico,
        ImageFormat::Bmp,
        ImageFormat::Pdf,
    ] {
        let out = convert_file(&source, target).expect("conversion should succeed");
        assert!(out.exists(), "output missing for {target:?}");
        assert!(
            fs::metadata(&out).unwrap().len() > 0,
            "output empty for {target:?}"
        );

        if target == ImageFormat::Pdf {
            let bytes = fs::read(&out).unwrap();
            assert!(bytes.starts_with(b"%PDF-1.4"));
            assert!(bytes.ends_with(b"%%EOF\n"));
        } else {
            let decoded = image::open(&out).expect("converted raster should decode");
            if target == ImageFormat::Ico {
                assert!(decoded.width() <= 256 && decoded.height() <= 256);
            } else {
                assert_eq!(decoded.width(), 320);
                assert_eq!(decoded.height(), 200);
            }
        }
    }

    // Verify original file is untouched
    assert!(source.exists());

    // Verify batch conversion creates _1 suffix when target already exists
    let batch_inputs: Vec<PathBuf> = vec![source.clone()];
    let results = convert_batch(&batch_inputs, ImageFormat::Jpg);
    assert_eq!(results.len(), 1);
    let second_jpg = results[0].as_ref().unwrap();
    assert_eq!(second_jpg, &dir.join("banner_1.jpg"));
    assert!(second_jpg.exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn merges_multiple_images_into_multipage_pdf_with_safe_naming() {
    let dir = std::env::temp_dir().join("fw_converter_merge_pdf_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let p1 = dir.join("page1.png");
    let p2 = dir.join("page2.png");
    let p3 = dir.join("page3.png");
    create_sample_png(&p1, 120, 80);
    create_sample_png(&p2, 200, 150);
    create_sample_png(&p3, 90, 90);

    let inputs = vec![p1, p2, p3];
    let first_pdf = merge_to_pdf(&inputs).expect("merge_to_pdf should succeed");
    assert_eq!(first_pdf, dir.join("page1_merged.pdf"));

    let bytes = fs::read(&first_pdf).unwrap();
    assert!(bytes.starts_with(b"%PDF-1.4"));
    assert!(bytes.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/Count 3"), "expected 3 pages in PDF");
    assert!(text.contains("/Kids [3 0 R 6 0 R 9 0 R]"));

    let second_pdf = merge_to_pdf(&inputs).expect("second merge should avoid collision");
    assert_eq!(second_pdf, dir.join("page1_merged_1.pdf"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn merges_multiple_files_into_valid_zip_archive_with_utf8_names() {
    let dir = std::env::temp_dir().join("fw_converter_merge_zip_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let img = dir.join("pic.png");
    let txt = dir.join("บันทึก.txt");
    create_sample_png(&img, 64, 64);
    let text_payload = "hello file wheel — ทดสอบรวมไฟล์ ZIP! ".repeat(20);
    fs::write(&txt, text_payload.as_bytes()).unwrap();

    let inputs = vec![img.clone(), txt.clone()];
    let zip_path = merge_to_zip(&inputs).expect("merge_to_zip should succeed");
    assert_eq!(zip_path, dir.join("pic_merged.zip"));
    assert!(zip_path.exists());

    let entries = read_zip_entries(&fs::read(&zip_path).unwrap());
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].0, "pic.png");
    assert_eq!(entries[0].1, fs::read(&img).unwrap());
    assert_eq!(entries[1].0, "บันทึก.txt");
    assert_eq!(entries[1].1, text_payload.as_bytes());

    let second_zip = merge_to_zip(&inputs).expect("second zip should avoid collision");
    assert_eq!(second_zip, dir.join("pic_merged_1.zip"));

    let _ = fs::remove_dir_all(&dir);
}
