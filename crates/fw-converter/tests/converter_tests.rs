use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::DeflateDecoder;
use fw_converter::{
    convert_batch, convert_file, convert_file_with_options, extract_zip_with_options,
    is_zip_archive, merge_to_pdf, merge_to_pdf_with_options, merge_to_zip,
    merge_to_zip_with_options, resize_file_with_options, unique_output_path, ConvertOptions,
    ExtractMode, ImageFormat, ResizePreset,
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

#[test]
fn convert_quality_and_custom_subfolder_options_work_safely() {
    let dir = std::env::temp_dir().join("fw_converter_options_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // High-entropy image so JPEG quality 80 vs 95 produces a measurable size difference.
    let src = dir.join("photo.png");
    let mut img = RgbaImage::new(256, 256);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        let r = (((x * 37) ^ (y * 17)) & 0xff) as u8;
        let g = ((x * 13 + y * 53) & 0xff) as u8;
        let b = ((x.wrapping_mul(y) ^ 0x5a) & 0xff) as u8;
        *pixel = Rgba([r, g, b, 255]);
    }
    img.save_with_format(&src, ImgFormat::Png).unwrap();

    let out_dir = dir.join("Converted");
    let q80 = convert_file_with_options(
        &src,
        ImageFormat::Jpg,
        &ConvertOptions {
            quality: 80,
            output_dir: Some(out_dir.clone()),
        },
    )
    .expect("q80 conversion should succeed");
    assert_eq!(q80, out_dir.join("photo.jpg"));
    assert!(out_dir.is_dir());

    let q100 = convert_file_with_options(
        &src,
        ImageFormat::Jpg,
        &ConvertOptions {
            quality: 100,
            output_dir: Some(out_dir.clone()),
        },
    )
    .expect("q100 conversion should succeed");
    assert_eq!(q100, out_dir.join("photo_1.jpg"));

    let size_80 = fs::metadata(&q80).unwrap().len();
    let size_100 = fs::metadata(&q100).unwrap().len();
    assert!(
        size_100 > size_80,
        "expected quality 100 ({size_100}) > quality 80 ({size_80})"
    );

    let merged_pdf = merge_to_pdf_with_options(
        std::slice::from_ref(&src),
        &ConvertOptions {
            quality: 80,
            output_dir: Some(out_dir.clone()),
        },
    )
    .expect("merge pdf into subfolder should succeed");
    assert_eq!(merged_pdf, out_dir.join("photo.pdf"));

    let merged_zip = merge_to_zip_with_options(
        &[src],
        &ConvertOptions {
            quality: 90,
            output_dir: Some(out_dir.clone()),
        },
    )
    .expect("merge zip into subfolder should succeed");
    assert_eq!(merged_zip, out_dir.join("photo.zip"));

    let _ = fs::remove_dir_all(&dir);
}

/// Build a single-entry synthetic PKZIP archive for security and error-path tests.
fn build_synthetic_zip(entry_name: &str, payload: &[u8], flags: u16, corrupt_crc: bool) -> Vec<u8> {
    let name_bytes = entry_name.as_bytes();
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(payload);
    let mut crc = hasher.finalize();
    if corrupt_crc {
        crc ^= 0xDEAD_BEEF;
    }

    let size = payload.len() as u32;
    let name_len = name_bytes.len() as u16;
    let mut out = Vec::new();

    // Local file header
    out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // STORE
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0x0021u16.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&name_len.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(name_bytes);
    out.extend_from_slice(payload);

    let cd_offset = out.len() as u32;
    // Central directory header
    out.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&20u16.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0x0021u16.to_le_bytes());
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&name_len.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(name_bytes);

    let cd_size = (out.len() as u32) - cd_offset;
    // End of central directory
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[test]
fn resizes_images_with_aspect_ratio_no_upscale_and_collision_safety() {
    let dir = std::env::temp_dir().join("fw_converter_resize_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // Large landscape image (2400x1200) -> 50% (1200x600), 1920px (1920x960), 1080px (1080x540)
    let large = dir.join("wide.jpg");
    let mut img = image::RgbImage::new(2400, 1200);
    for (x, y, pixel) in img.enumerate_pixels_mut() {
        *pixel = image::Rgb([
            ((x * 3) & 0xff) as u8,
            ((y * 5) & 0xff) as u8,
            (((x + y) * 2) & 0xff) as u8,
        ]);
    }
    img.save_with_format(&large, ImgFormat::Jpeg).unwrap();

    let opts = ConvertOptions {
        quality: 80,
        output_dir: Some(dir.join("Resized")),
    };
    let half = resize_file_with_options(&large, ResizePreset::Half, &opts).unwrap();
    assert_eq!(half, dir.join("Resized").join("wide_50pct.jpg"));
    let dec_half = image::open(&half).unwrap();
    assert_eq!((dec_half.width(), dec_half.height()), (1200, 600));

    let max1920 = resize_file_with_options(&large, ResizePreset::Max1920, &opts).unwrap();
    let dec_1920 = image::open(&max1920).unwrap();
    assert_eq!((dec_1920.width(), dec_1920.height()), (1920, 960));

    let max1080 = resize_file_with_options(&large, ResizePreset::Max1080, &opts).unwrap();
    let dec_1080 = image::open(&max1080).unwrap();
    assert_eq!((dec_1080.width(), dec_1080.height()), (1080, 540));

    // Collision increments suffix without overwriting
    let max1080_second = resize_file_with_options(&large, ResizePreset::Max1080, &opts).unwrap();
    assert_eq!(max1080_second, dir.join("Resized").join("wide_1080px_1.jpg"));

    // Small image never upscales for Max1920 / Max1080
    let small = dir.join("icon.png");
    create_sample_png(&small, 400, 300);
    let no_upscale = resize_file_with_options(&small, ResizePreset::Max1920, &ConvertOptions::default()).unwrap();
    assert_eq!(no_upscale, dir.join("icon_1920px.png"));
    let dec_small = image::open(&no_upscale).unwrap();
    assert_eq!((dec_small.width(), dec_small.height()), (400, 300));

    // Quality option produces measurable JPG size difference
    let q100 = resize_file_with_options(
        &large,
        ResizePreset::Max1080,
        &ConvertOptions {
            quality: 100,
            output_dir: Some(dir.join("Resized")),
        },
    )
    .unwrap();
    assert!(
        fs::metadata(&q100).unwrap().len() > fs::metadata(&max1080).unwrap().len(),
        "expected quality 100 resized JPG to be larger than quality 80"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn extracts_zip_round_trip_with_utf8_and_collision_safety() {
    let dir = std::env::temp_dir().join("fw_converter_extract_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let img = dir.join("pic.png");
    let txt = dir.join("บันทึก.txt");
    create_sample_png(&img, 48, 48);
    let text_payload = "สวัสดี File Wheel ZIP extract! ".repeat(15);
    fs::write(&txt, text_payload.as_bytes()).unwrap();

    let zip_path = merge_to_zip(&[img.clone(), txt.clone()]).unwrap();
    assert!(is_zip_archive(&zip_path));
    assert!(!is_zip_archive(&img));

    // ToFolder creates pic_merged/
    let first = extract_zip_with_options(&zip_path, ExtractMode::ToFolder, &ConvertOptions::default()).unwrap();
    assert_eq!(first.output_dir, dir.join("pic_merged"));
    assert_eq!(first.file_count, 2);
    assert_eq!(fs::read(first.output_dir.join("pic.png")).unwrap(), fs::read(&img).unwrap());
    assert_eq!(fs::read(first.output_dir.join("บันทึก.txt")).unwrap(), text_payload.as_bytes());

    // Extracting again ToFolder avoids collision via _1 folder
    let second = extract_zip_with_options(&zip_path, ExtractMode::ToFolder, &ConvertOptions::default()).unwrap();
    assert_eq!(second.output_dir, dir.join("pic_merged_1"));
    assert_eq!(second.file_count, 2);

    // Extract Here avoids overwriting existing pic.png / บันทึก.txt
    let here = extract_zip_with_options(&zip_path, ExtractMode::Here, &ConvertOptions::default()).unwrap();
    assert_eq!(here.output_dir, dir);
    assert_eq!(here.file_count, 2);
    assert!(dir.join("pic_1.png").exists());
    assert!(dir.join("บันทึก_1.txt").exists());

    // Nested directory entry round-trip
    let nested_zip = dir.join("nested.zip");
    fs::write(&nested_zip, build_synthetic_zip("sub/dir/hello.txt", b"nested ok", 1 << 11, false)).unwrap();
    let nested = extract_zip_with_options(&nested_zip, ExtractMode::ToFolder, &ConvertOptions::default()).unwrap();
    assert_eq!(nested.file_count, 1);
    assert_eq!(
        fs::read(nested.output_dir.join("sub").join("dir").join("hello.txt")).unwrap(),
        b"nested ok"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn extract_rejects_zip_slip_crc_mismatch_and_encrypted_entries() {
    let dir = std::env::temp_dir().join("fw_converter_extract_security_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let slip_zip = dir.join("slip.zip");
    fs::write(&slip_zip, build_synthetic_zip("../evil.txt", b"boom", 0, false)).unwrap();
    assert!(extract_zip_with_options(&slip_zip, ExtractMode::ToFolder, &ConvertOptions::default()).is_err());

    let drive_zip = dir.join("drive.zip");
    fs::write(&drive_zip, build_synthetic_zip("C:/evil.txt", b"boom", 0, false)).unwrap();
    assert!(extract_zip_with_options(&drive_zip, ExtractMode::ToFolder, &ConvertOptions::default()).is_err());

    let crc_zip = dir.join("corrupt.zip");
    fs::write(&crc_zip, build_synthetic_zip("bad.txt", b"hello", 0, true)).unwrap();
    assert!(extract_zip_with_options(&crc_zip, ExtractMode::ToFolder, &ConvertOptions::default()).is_err());

    let enc_zip = dir.join("encrypted.zip");
    fs::write(&enc_zip, build_synthetic_zip("secret.txt", b"hidden", 0x0001, false)).unwrap();
    assert!(extract_zip_with_options(&enc_zip, ExtractMode::ToFolder, &ConvertOptions::default()).is_err());

    let _ = fs::remove_dir_all(&dir);
}
