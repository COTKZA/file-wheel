pub mod convert;
pub mod error;
pub(crate) mod imaging;
pub mod merge;
pub mod naming;

pub use convert::{convert_batch, convert_file, ImageFormat};
pub use error::ConvertError;
pub use merge::{merge_to_pdf, merge_to_zip};
pub use naming::{unique_merged_output_path, unique_output_path};
