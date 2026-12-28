pub mod convert;
pub mod error;
pub mod extract;
pub(crate) mod imaging;
pub mod merge;
pub mod naming;
pub mod pdf_tools;
pub mod privacy;
pub mod resize;

pub use convert::{
    convert_batch, convert_batch_with_options, convert_file, convert_file_with_options,
    format::is_svg_file, ConvertOptions, ImageFormat,
};
pub use error::ConvertError;
pub use extract::{extract_zip_with_options, is_zip_archive, ExtractMode, ExtractReport};
pub use merge::{
    merge_to_pdf, merge_to_pdf_with_options, merge_to_zip, merge_to_zip_with_options,
};
pub use naming::{
    unique_dir_in_dir, unique_file_path, unique_merged_output_path,
    unique_merged_output_path_in_dir, unique_output_path, unique_output_path_in_dir,
    unique_suffixed_output_path_in_dir,
};
pub use pdf_tools::{
    is_pdf_document, merge_pdfs_with_options, split_pdf_with_options, SplitPdfReport,
};
pub use privacy::strip_metadata_with_options;
pub use resize::{resize_file_with_options, ResizePreset};
