use std::fs;
use std::path::{Path, PathBuf};

use fw_converter::{convert_batch, convert_file, unique_output_path, ImageFormat};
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
