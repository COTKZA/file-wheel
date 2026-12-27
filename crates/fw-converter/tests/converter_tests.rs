use std::fs;
use std::path::Path;

use fw_converter::{unique_output_path, ImageFormat};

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
fn jpeg_extension_maps_to_jpg() {
    assert_eq!(ImageFormat::from_extension("JPEG"), Some(ImageFormat::Jpg));
    assert_eq!(ImageFormat::from_extension(".webp"), Some(ImageFormat::Webp));
    assert_eq!(ImageFormat::from_path(Path::new("photo.PNG")), Some(ImageFormat::Png));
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
