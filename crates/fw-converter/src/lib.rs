pub mod archive;
pub mod convert;
pub mod error;
pub mod extract;
pub(crate) mod imaging;
pub mod merge;
pub mod naming;
pub mod pdf_tools;
pub mod privacy;
pub mod resize;

pub use archive::{
    compress_with_options,
    rar::{
        detect_rar_exe, detect_unrar_exe, is_rar_creation_available, is_rar_extraction_available,
    },
    ArchiveFormat, CompressOptions,
};
pub use convert::{
    convert_batch, convert_batch_with_options, convert_file, convert_file_with_options,
    format::is_svg_file, ConvertOptions, ImageFormat,
};
pub use error::ConvertError;
pub use extract::{
    extract_archive_with_password, extract_zip_with_options, is_7z_archive, is_rar_archive,
    is_supported_archive, is_zip_archive, ExtractMode, ExtractReport,
};
pub use merge::{
    merge_to_pdf, merge_to_pdf_with_options, merge_to_zip, merge_to_zip_with_options,
};
pub use naming::{
    sanitize_archive_stem, unique_dir_in_dir, unique_file_path, unique_merged_output_path,
    unique_merged_output_path_in_dir, unique_named_output_path, unique_output_path,
    unique_output_path_in_dir, unique_suffixed_output_path_in_dir,
};
pub use pdf_tools::{
    is_pdf_document, merge_pdfs_with_options, split_pdf_with_options, SplitPdfReport,
};
pub use privacy::strip_metadata_with_options;
pub use resize::{resize_file_with_options, ResizePreset};
