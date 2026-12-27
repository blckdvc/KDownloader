//! KDownloader: the names a torrent's files go by on disk. With
//! `SessionOptions::mark_incomplete_files`, a file carries an extra extension until
//! all its pieces are there, so that it doesn't pass for a complete one.

use std::{
    collections::HashSet,
    ffi::OsString,
    path::{Path, PathBuf},
};

use crate::type_aliases::FileInfos;

/// Added to the name of an incomplete file.
pub const INCOMPLETE_SUFFIX: &str = ".kdpart";

/// The longest file name that macOS, Windows and Linux file systems all take.
const MAX_NAME_LEN: usize = 255;

pub(crate) struct FileNames {
    pub finished: PathBuf,
    /// None for a file that can't be marked: its marked name would be too long, or is
    /// the name of another file of the torrent.
    pub incomplete: Option<PathBuf>,
}

fn has_data(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() > 0)
}

impl FileNames {
    /// The names of all of a torrent's files, in order.
    pub fn of_torrent(folder: &Path, infos: &FileInfos) -> Vec<Self> {
        let taken: HashSet<&Path> = infos
            .iter()
            .map(|fi| fi.relative_filename.as_path())
            .collect();
        infos
            .iter()
            .map(|fi| {
                let name = fi.relative_filename.file_name().unwrap_or_default();
                let mut marked = OsString::from(name);
                marked.push(INCOMPLETE_SUFFIX);
                let fits = marked.len() <= MAX_NAME_LEN;
                let marked = fi.relative_filename.with_file_name(marked);
                Self {
                    finished: folder.join(&fi.relative_filename),
                    incomplete: (fits && !taken.contains(marked.as_path()))
                        .then(|| folder.join(marked)),
                }
            })
            .collect()
    }

    /// Both names, whether or not they exist.
    pub fn all(&self) -> impl Iterator<Item = &Path> {
        std::iter::once(self.finished.as_path()).chain(self.incomplete.as_deref())
    }

    /// The name to open the file under: the one it has, or the one to create it with.
    pub fn to_open(&self, mark_incomplete: bool) -> &Path {
        match &self.incomplete {
            Some(marked) if !has_data(&self.finished) && marked.exists() => marked,
            Some(marked) if mark_incomplete && !self.finished.exists() => marked,
            _ => &self.finished,
        }
    }

    /// Whether the file is there with something in it, under either name.
    pub fn has_data(&self) -> bool {
        self.all().any(has_data)
    }
}
