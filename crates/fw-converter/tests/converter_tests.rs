use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::DeflateDecoder;
use fw_converter::{
    compress_with_options, convert_batch, convert_file, convert_file_with_options,
    execute_batch_rename, extract_archive_with_password, extract_zip_with_options, is_7z_archive,
    is_pdf_document, is_svg_file, is_zip_archive, merge_pdfs_with_options, merge_to_pdf,
    merge_to_pdf_with_options, merge_to_zip, merge_to_zip_with_options, preview_batch_rename,
    resize_file_with_options, rotate_image_with_options, rotate_pdf_with_options,
    sanitize_archive_stem, sha256_batch_lines, sha256_file_hex, split_pdf_with_options,
    strip_metadata_with_options, undo_batch_rename, unique_output_path, ArchiveFormat,
    CompressOptions, ConvertError, ConvertOptions, ExtractMode, ImageFormat, NumberPosition,
    NumberingOptions, RenameCase, RenameOptions, ResizePreset, RotateDirection,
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
    let enc_err = extract_zip_with_options(&enc_zip, ExtractMode::ToFolder, &ConvertOptions::default())
        .expect_err("encrypted ZIP without password must fail");
    assert!(matches!(enc_err, ConvertError::PasswordRequired));
    assert!(!dir.join("encrypted").exists(), "must not leave empty folder on PasswordRequired");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn merges_folders_recursively_into_zip_with_empty_dirs_and_extracts() {
    let dir = std::env::temp_dir().join("fw_converter_folder_zip_test");
    let _ = fs::remove_dir_all(&dir);
    let root = dir.join("ProjectA");
    let sub = root.join("nested").join("ไทย");
    let empty = root.join("empty_dir");
    fs::create_dir_all(&sub).unwrap();
    fs::create_dir_all(&empty).unwrap();
    fs::write(root.join("readme.txt"), b"root file").unwrap();
    fs::write(sub.join("note.txt"), "ข้อมูลย่อย".as_bytes()).unwrap();

    let zip_path = merge_to_zip(std::slice::from_ref(&root)).expect("folder zip should succeed");
    assert_eq!(zip_path, dir.join("ProjectA.zip"));
    assert!(zip_path.exists());

    let extract_dir = dir.join("Out");
    let report = extract_zip_with_options(
        &zip_path,
        ExtractMode::ToFolder,
        &ConvertOptions {
            quality: 90,
            output_dir: Some(extract_dir),
        },
    )
    .expect("extract folder zip should succeed");
    assert_eq!(report.file_count, 2);
    assert_eq!(
        fs::read(report.output_dir.join("ProjectA").join("readme.txt")).unwrap(),
        b"root file"
    );
    assert_eq!(
        fs::read(
            report
                .output_dir
                .join("ProjectA")
                .join("nested")
                .join("ไทย")
                .join("note.txt")
        )
        .unwrap(),
        "ข้อมูลย่อย".as_bytes()
    );
    assert!(report.output_dir.join("ProjectA").join("empty_dir").is_dir());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn merges_and_splits_real_pdf_documents() {
    let dir = std::env::temp_dir().join("fw_converter_pdf_tools_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let p1 = dir.join("a.png");
    let p2 = dir.join("b.png");
    let p3 = dir.join("c.png");
    create_sample_png(&p1, 80, 60);
    create_sample_png(&p2, 90, 70);
    create_sample_png(&p3, 100, 80);

    let pdf_two = merge_to_pdf(&[p1.clone(), p2]).unwrap();
    let pdf_one = merge_to_pdf(&[p3]).unwrap();
    assert!(is_pdf_document(&pdf_two));
    assert!(!is_pdf_document(&p1));

    let merged = merge_pdfs_with_options(&[pdf_two, pdf_one], &ConvertOptions::default())
        .expect("merge PDFs should succeed");
    assert!(merged.exists());
    let merged_doc = lopdf::Document::load(&merged).expect("merged PDF must load cleanly");
    assert_eq!(merged_doc.get_pages().len(), 3);

    let split = split_pdf_with_options(&merged, &ConvertOptions::default())
        .expect("split PDF should succeed");
    assert_eq!(split.page_count, 3);
    assert!(split.output_dir.is_dir());
    let files: Vec<_> = fs::read_dir(&split.output_dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(files.len(), 3);
    for file in files {
        let single = lopdf::Document::load(&file).expect("split PDF page must load cleanly");
        assert_eq!(single.get_pages().len(), 1);
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn strips_jpeg_and_png_metadata_and_auto_orients_exif() {
    let dir = std::env::temp_dir().join("fw_converter_privacy_exif_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // 1. Build a valid upright JPEG and inject a fake APP1 (EXIF) segment with Orientation=6 (90° CW).
    let raw_jpg_path = dir.join("base.jpg");
    let mut rgb = image::RgbImage::new(40, 20);
    for p in rgb.pixels_mut() {
        *p = image::Rgb([120, 150, 200]);
    }
    rgb.save_with_format(&raw_jpg_path, ImgFormat::Jpeg).unwrap();
    let base_jpg = fs::read(&raw_jpg_path).unwrap();

    // Minimal TIFF little-endian EXIF APP1 payload with Orientation = 6 (90 deg CW).
    let mut exif_payload = Vec::new();
    exif_payload.extend_from_slice(b"Exif\0\0");
    exif_payload.extend_from_slice(b"II"); // little-endian
    exif_payload.extend_from_slice(&42u16.to_le_bytes());
    exif_payload.extend_from_slice(&8u32.to_le_bytes()); // IFD0 offset
    exif_payload.extend_from_slice(&1u16.to_le_bytes()); // 1 entry
    exif_payload.extend_from_slice(&0x0112u16.to_le_bytes()); // Orientation tag
    exif_payload.extend_from_slice(&3u16.to_le_bytes()); // SHORT
    exif_payload.extend_from_slice(&1u32.to_le_bytes()); // count = 1
    exif_payload.extend_from_slice(&6u16.to_le_bytes()); // Rotate 90 CW
    exif_payload.extend_from_slice(&0u16.to_le_bytes()); // padding
    exif_payload.extend_from_slice(&0u32.to_le_bytes()); // next IFD = 0

    let seg_len = (exif_payload.len() + 2) as u16;
    let mut exif_jpg = Vec::new();
    exif_jpg.extend_from_slice(&base_jpg[0..2]); // SOI
    exif_jpg.extend_from_slice(&[0xFF, 0xE1]); // APP1
    exif_jpg.extend_from_slice(&seg_len.to_be_bytes());
    exif_jpg.extend_from_slice(&exif_payload);
    exif_jpg.extend_from_slice(&base_jpg[2..]);

    let rotated_src = dir.join("phone_shot.jpg");
    fs::write(&rotated_src, &exif_jpg).unwrap();

    // Converting should auto-orient 40x20 -> 20x40.
    let oriented_png = convert_file(&rotated_src, ImageFormat::Png).unwrap();
    let decoded = image::open(&oriented_png).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (20, 40));

    // Stripping rotated JPEG should remove Exif bytes and save 20x40 clean output.
    let clean_rotated = strip_metadata_with_options(&rotated_src, &ConvertOptions::default()).unwrap();
    let clean_rot_bytes = fs::read(&clean_rotated).unwrap();
    assert!(!clean_rot_bytes.windows(6).any(|w| w == b"Exif\0\0"));
    let dec_rot = image::open(&clean_rotated).unwrap();
    assert_eq!((dec_rot.width(), dec_rot.height()), (20, 40));

    // 2. Upright PNG with injected tEXt chunk -> lossless strip removes tEXt chunk.
    let png_path = dir.join("meta.png");
    create_sample_png(&png_path, 32, 32);
    let mut png_bytes = fs::read(&png_path).unwrap();
    let text_data = b"Author\0Secret Camera Info";
    let mut chunk = Vec::new();
    chunk.extend_from_slice(&(text_data.len() as u32).to_be_bytes());
    chunk.extend_from_slice(b"tEXt");
    chunk.extend_from_slice(text_data);
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(b"tEXt");
    hasher.update(text_data);
    chunk.extend_from_slice(&hasher.finalize().to_be_bytes());
    // Insert right before IEND (last 12 bytes).
    let insert_at = png_bytes.len() - 12;
    png_bytes.splice(insert_at..insert_at, chunk);
    fs::write(&png_path, &png_bytes).unwrap();

    let clean_png = strip_metadata_with_options(&png_path, &ConvertOptions::default()).unwrap();
    let clean_png_bytes = fs::read(&clean_png).unwrap();
    assert!(!clean_png_bytes.windows(4).any(|w| w == b"tEXt"));
    let dec_png = image::open(&clean_png).unwrap();
    assert_eq!((dec_png.width(), dec_png.height()), (32, 32));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn converts_and_resizes_svg_vectors_cleanly() {
    let dir = std::env::temp_dir().join("fw_converter_svg_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let svg_path = dir.join("icon.svg");
    fs::write(
        &svg_path,
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><rect x="2" y="2" width="20" height="20" rx="4" fill="#18181b"/><circle cx="12" cy="12" r="5" fill="#fafafa"/></svg>"##,
    )
    .unwrap();
    assert!(is_svg_file(&svg_path));
    assert!(ImageFormat::is_convertible_source(&svg_path));

    let png_out = convert_file(&svg_path, ImageFormat::Png).expect("SVG -> PNG should succeed");
    let dec_png = image::open(&png_out).unwrap();
    assert_eq!((dec_png.width(), dec_png.height()), (512, 512));

    let ico_out = convert_file(&svg_path, ImageFormat::Ico).expect("SVG -> ICO should succeed");
    let dec_ico = image::open(&ico_out).unwrap();
    assert!(dec_ico.width() <= 256 && dec_ico.height() <= 256);

    let resized = resize_file_with_options(&svg_path, ResizePreset::Max1080, &ConvertOptions::default())
        .expect("SVG resize 1080px should succeed");
    let dec_res = image::open(&resized).unwrap();
    assert_eq!((dec_res.width(), dec_res.height()), (1080, 1080));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn pdf_merge_preserves_page_order_and_inherited_mediabox() {
    use lopdf::{dictionary, Document, Object};

    let dir = std::env::temp_dir().join("fw_converter_pdf_order_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // Create a PDF where Page 1 intentionally has a HIGHER ObjectId than Page 2
    // and /MediaBox is inherited from the parent /Pages dictionary only.
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let page2_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
    });
    let page1_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
    });
    assert!(page1_id.0 > page2_id.0, "setup requires page1 ID > page2 ID");
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![page1_id.into(), page2_id.into()],
            "Count" => 2,
            "MediaBox" => vec![0.into(), 0.into(), 300.into(), 400.into()],
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    let pdf1 = dir.join("inverted.pdf");
    doc.save(&pdf1).unwrap();

    // Second PDF with a different page size on its own /Pages root.
    let mut doc2 = Document::with_version("1.5");
    let pages2_id = doc2.new_object_id();
    let p3_id = doc2.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages2_id,
    });
    doc2.objects.insert(
        pages2_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => vec![p3_id.into()],
            "Count" => 1,
            "MediaBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
        }),
    );
    let cat2_id = doc2.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages2_id,
    });
    doc2.trailer.set("Root", cat2_id);
    let pdf2 = dir.join("large.pdf");
    doc2.save(&pdf2).unwrap();

    // Give page 1 of doc1 a distinct CropBox so we can verify visual order (page1 before page2).
    {
        let mut edit = Document::load(&pdf1).unwrap();
        let pids: Vec<_> = edit.get_pages().into_values().collect();
        edit.get_object_mut(pids[0])
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .set("CropBox", vec![0.into(), 0.into(), 111.into(), 222.into()]);
        edit.save(&pdf1).unwrap();
    }

    let merged_path = merge_pdfs_with_options(&[pdf1, pdf2], &ConvertOptions::default()).unwrap();
    let merged = Document::load(&merged_path).unwrap();
    let merged_pages: Vec<_> = merged.get_pages().into_values().collect();
    assert_eq!(merged_pages.len(), 3);

    // Page 1 must still have CropBox [0,0,111,222].
    let p1_dict = merged.get_object(merged_pages[0]).unwrap().as_dict().unwrap();
    assert!(p1_dict.has(b"CropBox"), "Page 1 must stay in position 0");
    assert_eq!(
        p1_dict.get(b"MediaBox").unwrap().as_array().unwrap()[2].as_i64().unwrap(),
        300
    );

    // Page 3 must retain its inherited MediaBox width = 600.
    let p3_dict = merged.get_object(merged_pages[2]).unwrap().as_dict().unwrap();
    assert_eq!(
        p3_dict.get(b"MediaBox").unwrap().as_array().unwrap()[2].as_i64().unwrap(),
        600
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn jpeg_strip_metadata_preserves_icc_profile_while_removing_exif() {
    let dir = std::env::temp_dir().join("fw_converter_jpeg_icc_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let base_path = dir.join("base.jpg");
    let mut rgb = image::RgbImage::new(24, 24);
    for p in rgb.pixels_mut() {
        *p = image::Rgb([10, 120, 220]);
    }
    rgb.save_with_format(&base_path, ImgFormat::Jpeg).unwrap();
    let base = fs::read(&base_path).unwrap();

    let exif_payload = b"Exif\0\0GPS-SECRET-DATA";
    let icc_payload = b"ICC_PROFILE\0\x01\x01FAKE-DISPLAY-P3";

    let mut jpg = Vec::new();
    jpg.extend_from_slice(&base[0..2]); // SOI
    jpg.extend_from_slice(&[0xFF, 0xE1]); // APP1 Exif
    jpg.extend_from_slice(&((exif_payload.len() + 2) as u16).to_be_bytes());
    jpg.extend_from_slice(exif_payload);
    jpg.extend_from_slice(&[0xFF, 0xE2]); // APP2 ICC_PROFILE
    jpg.extend_from_slice(&((icc_payload.len() + 2) as u16).to_be_bytes());
    jpg.extend_from_slice(icc_payload);
    jpg.extend_from_slice(&base[2..]);

    let input = dir.join("photo.jpg");
    fs::write(&input, &jpg).unwrap();

    let clean = strip_metadata_with_options(&input, &ConvertOptions::default()).unwrap();
    let clean_bytes = fs::read(&clean).unwrap();
    assert!(!clean_bytes.windows(6).any(|w| w == b"Exif\0\0"));
    assert!(clean_bytes.windows(12).any(|w| w == b"ICC_PROFILE\0"));
    let dec = image::open(&clean).unwrap();
    assert_eq!((dec.width(), dec.height()), (24, 24));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn parallel_conversions_with_same_filename_never_overwrite() {
    use rayon::prelude::*;

    let dir = std::env::temp_dir().join("fw_converter_parallel_naming_test");
    let _ = fs::remove_dir_all(&dir);
    let out_dir = dir.join("out");
    fs::create_dir_all(dir.join("a")).unwrap();
    fs::create_dir_all(dir.join("b")).unwrap();
    fs::create_dir_all(dir.join("c")).unwrap();

    let inputs = vec![
        dir.join("a").join("dup.png"),
        dir.join("b").join("dup.png"),
        dir.join("c").join("dup.png"),
    ];
    for p in &inputs {
        create_sample_png(p, 32, 32);
    }

    let opts = ConvertOptions {
        quality: 90,
        output_dir: Some(out_dir.clone()),
    };
    let outputs: Vec<PathBuf> = inputs
        .par_iter()
        .map(|p| convert_file_with_options(p, ImageFormat::Jpg, &opts).unwrap())
        .collect();

    let unique: std::collections::HashSet<_> = outputs.iter().collect();
    assert_eq!(unique.len(), 3, "expected 3 distinct output files: {outputs:?}");
    for p in outputs {
        assert!(p.exists());
        assert!(fs::metadata(&p).unwrap().len() > 0);
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compress_zip_with_aes256_password_requires_password_and_extracts() {
    let dir = std::env::temp_dir().join("fw_converter_zip_aes256_test");
    let _ = fs::remove_dir_all(&dir);
    let src_dir = dir.join("SecretFolder");
    let nested = src_dir.join("ไทย");
    let empty_dir = src_dir.join("empty");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(&empty_dir).unwrap();
    fs::write(src_dir.join("top.txt"), b"top secret").unwrap();
    fs::write(nested.join("ข้อความ.txt"), "รหัสผ่านปลอดภัย".as_bytes()).unwrap();

    let out_dir = dir.join("archives");
    let archive_path = compress_with_options(
        std::slice::from_ref(&src_dir),
        &CompressOptions {
            output_dir: out_dir.clone(),
            archive_name: "vault.zip".to_string(),
            format: ArchiveFormat::Zip,
            password: Some("FileWheel#2026".to_string()),
        },
    )
    .expect("AES-256 ZIP compression should succeed");
    assert_eq!(archive_path, out_dir.join("vault.zip"));
    assert!(archive_path.exists());

    // Without password -> PasswordRequired and no empty folder created.
    let err_no_pw = extract_archive_with_password(
        &archive_path,
        ExtractMode::ToFolder,
        &ConvertOptions::default(),
        None,
    )
    .expect_err("locked ZIP must require password");
    assert!(matches!(err_no_pw, ConvertError::PasswordRequired));
    assert!(!out_dir.join("vault").exists());

    // Wrong password -> InvalidPassword and no empty folder created.
    let err_bad_pw = extract_archive_with_password(
        &archive_path,
        ExtractMode::ToFolder,
        &ConvertOptions::default(),
        Some("wrong-pass"),
    )
    .expect_err("wrong password must fail");
    assert!(matches!(err_bad_pw, ConvertError::InvalidPassword));
    assert!(!out_dir.join("vault").exists());

    // Correct password -> extracts nested files, Thai names, and empty folder.
    let report = extract_archive_with_password(
        &archive_path,
        ExtractMode::ToFolder,
        &ConvertOptions::default(),
        Some("FileWheel#2026"),
    )
    .expect("correct password should extract");
    assert_eq!(report.file_count, 2);
    assert_eq!(
        fs::read(report.output_dir.join("SecretFolder").join("top.txt")).unwrap(),
        b"top secret"
    );
    assert_eq!(
        fs::read(
            report
                .output_dir
                .join("SecretFolder")
                .join("ไทย")
                .join("ข้อความ.txt")
        )
        .unwrap(),
        "รหัสผ่านปลอดภัย".as_bytes()
    );
    assert!(report.output_dir.join("SecretFolder").join("empty").is_dir());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compress_7z_plain_and_encrypted_round_trip() {
    let dir = std::env::temp_dir().join("fw_converter_7z_test");
    let _ = fs::remove_dir_all(&dir);
    let src_dir = dir.join("Docs");
    fs::create_dir_all(&src_dir).unwrap();
    let payload = "Compact 7z content! ".repeat(20);
    fs::write(src_dir.join("notes.txt"), payload.as_bytes()).unwrap();

    // Plain 7z
    let plain_7z = compress_with_options(
        std::slice::from_ref(&src_dir),
        &CompressOptions {
            output_dir: dir.join("out"),
            archive_name: "docs_plain".to_string(),
            format: ArchiveFormat::SevenZ,
            password: None,
        },
    )
    .expect("plain 7z compression should succeed");
    assert!(is_7z_archive(&plain_7z));
    let plain_report = extract_archive_with_password(
        &plain_7z,
        ExtractMode::ToFolder,
        &ConvertOptions::default(),
        None,
    )
    .expect("plain 7z extraction should succeed");
    assert_eq!(plain_report.file_count, 1);
    assert_eq!(
        fs::read(plain_report.output_dir.join("Docs").join("notes.txt")).unwrap(),
        payload.as_bytes()
    );

    // AES-256 encrypted 7z
    let enc_7z = compress_with_options(
        std::slice::from_ref(&src_dir),
        &CompressOptions {
            output_dir: dir.join("out"),
            archive_name: "docs_locked".to_string(),
            format: ArchiveFormat::SevenZ,
            password: Some("Secret7z!".to_string()),
        },
    )
    .expect("encrypted 7z compression should succeed");

    let no_pw = extract_archive_with_password(
        &enc_7z,
        ExtractMode::ToFolder,
        &ConvertOptions::default(),
        None,
    )
    .expect_err("encrypted 7z without password must fail");
    assert!(matches!(no_pw, ConvertError::PasswordRequired));
    assert!(!dir.join("out").join("docs_locked").exists());

    let bad_pw = extract_archive_with_password(
        &enc_7z,
        ExtractMode::ToFolder,
        &ConvertOptions::default(),
        Some("wrong"),
    )
    .expect_err("encrypted 7z with wrong password must fail");
    assert!(matches!(bad_pw, ConvertError::InvalidPassword));
    assert!(!dir.join("out").join("docs_locked").exists());

    let ok_report = extract_archive_with_password(
        &enc_7z,
        ExtractMode::ToFolder,
        &ConvertOptions::default(),
        Some("Secret7z!"),
    )
    .expect("encrypted 7z with right password should extract");
    assert_eq!(ok_report.file_count, 1);
    assert_eq!(
        fs::read(ok_report.output_dir.join("Docs").join("notes.txt")).unwrap(),
        payload.as_bytes()
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn extract_to_custom_dir_extracts_directly_without_collisions() {
    let dir = std::env::temp_dir().join("fw_converter_extract_to_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let src = dir.join("hello.txt");
    fs::write(&src, b"custom dest content").unwrap();
    let zip_path = merge_to_zip(std::slice::from_ref(&src)).unwrap();

    let dest = dir.join("CustomDest");
    fs::create_dir_all(&dest).unwrap();
    fs::write(dest.join("hello.txt"), b"existing").unwrap();

    let report = extract_archive_with_password(
        &zip_path,
        ExtractMode::Here,
        &ConvertOptions {
            quality: 90,
            output_dir: Some(dest.clone()),
        },
        None,
    )
    .expect("extract to custom dir should succeed");
    assert_eq!(report.output_dir, dest);
    assert_eq!(report.file_count, 1);
    assert_eq!(fs::read(dest.join("hello.txt")).unwrap(), b"existing");
    assert_eq!(fs::read(dest.join("hello_1.txt")).unwrap(), b"custom dest content");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sanitize_archive_stem_strips_invalid_windows_chars_and_reserved_names() {
    assert_eq!(
        sanitize_archive_stem("my<>:\"/\\|?*archive...  "),
        Some("myarchive".to_string())
    );
    assert_eq!(sanitize_archive_stem("CON"), Some("_CON".to_string()));
    assert_eq!(sanitize_archive_stem("nul.backup"), Some("_nul.backup".to_string()));
    assert_eq!(sanitize_archive_stem("งานออกแบบ 2026"), Some("งานออกแบบ 2026".to_string()));
    assert_eq!(sanitize_archive_stem("   ***...  "), None);
}

#[test]
fn batch_rename_preview_execute_swap_case_and_undo() {
    let dir = std::env::temp_dir().join("fw_converter_batch_rename_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let f1 = dir.join("a.txt");
    let f2 = dir.join("b.txt");
    fs::write(&f1, b"alpha").unwrap();
    fs::write(&f2, b"beta").unwrap();

    // 1. Cyclic swap: a.txt -> b.txt, b.txt -> a.txt using two-phase temp staging.
    let mut swap_preview = preview_batch_rename(&[f1.clone(), f2.clone()], &RenameOptions::default());
    swap_preview[0].new_name = "b.txt".to_string();
    swap_preview[0].new_path = dir.join("b.txt");
    swap_preview[0].changed = true;
    swap_preview[1].new_name = "a.txt".to_string();
    swap_preview[1].new_path = dir.join("a.txt");
    swap_preview[1].changed = true;

    let swap_records = execute_batch_rename(&swap_preview).expect("swap should succeed");
    assert_eq!(swap_records.len(), 2);
    assert_eq!(fs::read(&f1).unwrap(), b"beta");
    assert_eq!(fs::read(&f2).unwrap(), b"alpha");
    assert_eq!(undo_batch_rename(&swap_records).unwrap(), 2);
    assert_eq!(fs::read(&f1).unwrap(), b"alpha");
    assert_eq!(fs::read(&f2).unwrap(), b"beta");

    // 2. Prefix + replace_stem + numbering + Title case check.
    let p_a = dir.join("hello world.txt");
    let p_b = dir.join("second note.txt");
    fs::write(&p_a, b"1").unwrap();
    fs::write(&p_b, b"2").unwrap();

    let num_opts = RenameOptions {
        prefix: "Trip".to_string(),
        numbering: Some(NumberingOptions {
            start: 1,
            padding: 2,
            position: NumberPosition::Suffix,
            separator: "_".to_string(),
            replace_stem: true,
        }),
        ..RenameOptions::default()
    };
    let num_preview = preview_batch_rename(&[p_a.clone(), p_b.clone()], &num_opts);
    assert_eq!(num_preview[0].new_name, "Trip_01.txt");
    assert_eq!(num_preview[1].new_name, "Trip_02.txt");
    assert!(num_preview.iter().all(|e| e.conflict.is_none()));

    let records = execute_batch_rename(&num_preview).unwrap();
    assert!(dir.join("Trip_01.txt").exists());
    assert!(dir.join("Trip_02.txt").exists());
    assert_eq!(undo_batch_rename(&records).unwrap(), 2);
    assert!(p_a.exists() && p_b.exists());

    // 3. Find/Replace + Title case + duplicate conflict detection.
    let dup_opts = RenameOptions {
        find: "hello world".to_string(),
        replace: "second note".to_string(),
        ignore_case: true,
        case_mode: RenameCase::Title,
        ..RenameOptions::default()
    };
    let dup_preview = preview_batch_rename(&[p_a, p_b], &dup_opts);
    assert!(dup_preview.iter().any(|e| e.conflict.is_some()));
    assert!(execute_batch_rename(&dup_preview).is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rotates_raster_svg_and_pdf_90_degrees_cleanly() {
    let dir = std::env::temp_dir().join("fw_converter_rotate_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let png = dir.join("wide.png");
    create_sample_png(&png, 40, 20);
    let rot_png = rotate_image_with_options(&png, RotateDirection::Cw90, &ConvertOptions::default())
        .expect("rotate PNG should succeed");
    let dec = image::open(&rot_png).unwrap();
    assert_eq!((dec.width(), dec.height()), (20, 40));

    let svg = dir.join("rect.svg");
    fs::write(
        &svg,
        br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50" width="100" height="50"><rect width="100" height="50" fill="#18181b"/></svg>"##,
    )
    .unwrap();
    let rot_svg = rotate_image_with_options(&svg, RotateDirection::Cw90, &ConvertOptions::default())
        .expect("rotate SVG should succeed");
    let dec_svg = image::open(&rot_svg).unwrap();
    assert!(dec_svg.height() > dec_svg.width());

    let pdf = merge_to_pdf(std::slice::from_ref(&png)).unwrap();
    let rot_pdf1 = rotate_pdf_with_options(&pdf, 90, &ConvertOptions::default())
        .expect("rotate PDF 90 should succeed");
    let doc1 = lopdf::Document::load(&rot_pdf1).unwrap();
    let p1_id = *doc1.get_pages().values().next().unwrap();
    assert_eq!(doc1.get_object(p1_id).unwrap().as_dict().unwrap().get(b"Rotate").unwrap().as_i64().unwrap(), 90);

    let rot_pdf2 = rotate_pdf_with_options(&rot_pdf1, 90, &ConvertOptions::default())
        .expect("rotate PDF 180 should succeed");
    let doc2 = lopdf::Document::load(&rot_pdf2).unwrap();
    let p2_id = *doc2.get_pages().values().next().unwrap();
    assert_eq!(doc2.get_object(p2_id).unwrap().as_dict().unwrap().get(b"Rotate").unwrap().as_i64().unwrap(), 180);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn computes_standard_sha256_file_hex_and_batch() {
    let dir = std::env::temp_dir().join("fw_converter_sha256_test");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let hello = dir.join("hello.txt");
    let empty = dir.join("empty.txt");
    fs::write(&hello, b"hello").unwrap();
    fs::write(&empty, b"").unwrap();

    assert_eq!(
        sha256_file_hex(&hello).unwrap(),
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );
    assert_eq!(
        sha256_file_hex(&empty).unwrap(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );

    let batch = sha256_batch_lines(&[hello, empty]).unwrap();
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].1, "hello.txt");
    assert_eq!(batch[1].1, "empty.txt");

    let _ = fs::remove_dir_all(&dir);
}
