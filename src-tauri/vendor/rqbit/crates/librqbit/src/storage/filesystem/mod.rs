mod fs;
mod names;
mod opened_file;
mod sparse;

pub use fs::{FilesystemStorage, FilesystemStorageFactory};
pub(crate) use names::FileNames;
pub use names::INCOMPLETE_SUFFIX;
pub use opened_file::OurFileExt;
