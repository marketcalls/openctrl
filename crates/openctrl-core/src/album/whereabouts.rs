//! Where the saved file of an entry is now. People move and rename their files, and take their disks with them.
//!
//! Only the disk knows, and one on the network can take as long as it likes to answer. So nobody holds the album meanwhile: it hands out
//! a [`SavedFile`], and hears afterwards what somebody found.

use super::disk::traits;
use super::{Album, Id};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// The file of an entry, and what tells it from others.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedFile {
    pub file: PathBuf,
    bytes: u64,
    written: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whereabouts {
    There(PathBuf),
    /// The person gave it another name. Tell [`Album::was_renamed`].
    Renamed(PathBuf),
    /// They deleted it or put it elsewhere.
    Gone,
    /// Nobody can say: its folder is not there either, such as on a disk that is not connected, or it does not answer.
    OutOfReach,
}

impl SavedFile {
    /// If it is not there any more, this goes through its folder, and a Mac may ask the person whether openctrl may do that. So ask only
    /// when they want to see this one.
    pub fn look(&self) -> Whereabouts {
        let is_missing =
            |why: &io::Error| matches!(why.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory);
        match fs::metadata(&self.file) {
            Ok(about) if about.is_file() => return Whereabouts::There(self.file.clone()),
            Err(why) if !is_missing(&why) => return Whereabouts::OutOfReach,
            _ => {}
        }
        match self.same_file() {
            Ok(Some(other)) => Whereabouts::Renamed(other),
            Ok(None) => Whereabouts::Gone,
            Err(_) => Whereabouts::OutOfReach,
        }
    }

    /// The one file beside it that is as long and was written at the same moment. Another name changes neither.
    fn same_file(&self) -> io::Result<Option<PathBuf>> {
        let folder = self.file.parent().ok_or(ErrorKind::NotFound)?;
        let files = fs::read_dir(folder)?;
        let Some(ending) = self.file.extension().map(|it| it.to_ascii_lowercase()) else {
            return Ok(None);
        };
        if (self.bytes, self.written) == (0, 0) {
            return Ok(None);
        }
        let paths = files.flatten().map(|it| it.path());
        let same = paths.filter(|path| {
            let other = path.extension().map(|it| it.to_ascii_lowercase());
            other.as_ref() == Some(&ending) && traits(path) == Some((self.bytes, self.written))
        });
        let same: Vec<_> = same.take(2).collect();
        Ok(<[PathBuf; 1]>::try_from(same).ok().map(|[one]| one))
    }
}

impl Album {
    /// Nothing if this one was never saved, or is not here.
    pub fn saved_file(&self, id: &Id) -> Option<SavedFile> {
        let entry = self.get(id)?;
        Some(SavedFile {
            file: entry.file.clone()?,
            bytes: entry.bytes,
            written: entry.written,
        })
    }

    /// Unless it was saved once more meanwhile. If that cannot be written down, somebody finds it again the next time.
    pub fn was_renamed(&mut self, id: &Id, before: &SavedFile, now: &Path) {
        if self.saved_file(id).as_ref() == Some(before) {
            let _ = self.change(id, |entry| entry.file = Some(now.into()));
        }
    }
}
