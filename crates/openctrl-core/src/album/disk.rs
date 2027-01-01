//! The files of the album. Each entry is one, and nothing else holds what is in it.

use super::{Entry, Id, Original, Shelf, Time};
use crate::private_file::{UNFINISHED, make_folder, replace};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ENTRY: &str = "json";
/// In a folder of their own, so that listing the entries stays quick.
const ORIGINALS: &str = "originals";
const PICTURE: &str = "picture";
const MARKS: &str = "marks";
/// In bytes. No entry of openctrl is that large, and reading something else would only take time.
const LARGEST: u64 = 1_000_000;
/// Opening a file takes longer than reading it, most of all on Windows. So several do it at the same time.
const MOST_THREADS: usize = 8;
/// More pictures within one second are a mistake.
const MOST_IN_A_SECOND: usize = 1_000;
/// Somebody may still be writing one that is younger.
const LEFT_BEHIND: Duration = Duration::from_secs(24 * 60 * 60);

pub(super) struct Disk {
    folder: PathBuf,
}

/// Whether a file was changed since it was read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Seen {
    length: u64,
    modified: Option<SystemTime>,
}

impl Seen {
    fn of(about: &fs::Metadata) -> Seen {
        Seen {
            length: about.len(),
            modified: about.modified().ok(),
        }
    }
}

impl Id {
    /// As it was written with [`ToString`]. The person can put any file into the folder, and a name leads to other files later. So
    /// only what openctrl writes counts.
    pub fn read(name: &str) -> Option<Id> {
        let is_own = |c: char| c.is_ascii_alphanumeric() || c == '-';
        let is_one = !name.is_empty() && name.len() <= 64 && name.chars().all(is_own);
        is_one.then(|| Id(name.into()))
    }
}

impl Disk {
    pub fn new(folder: &Path) -> Disk {
        Disk {
            folder: folder.into(),
        }
    }

    fn file(&self, id: &Id) -> PathBuf {
        self.folder.join(&id.0).with_extension(ENTRY)
    }

    fn of_original(&self, id: &Id, ending: &str) -> PathBuf {
        let folder = self.folder.join(ORIGINALS);
        folder.join(&id.0).with_extension(ending)
    }

    /// All entries that there are, without reading them.
    pub fn list(&self) -> Vec<(Id, Seen)> {
        let entry = |it: fs::DirEntry| {
            let path = it.path();
            let is_entry = path.extension().is_some_and(|ending| ending == ENTRY);
            let id = Id::read(path.file_stem().filter(|_| is_entry)?.to_str()?)?;
            let about = it.metadata().ok().filter(fs::Metadata::is_file)?;
            Some((id, Seen::of(&about)))
        };
        entries(&self.folder).filter_map(entry).collect()
    }

    /// In any order. What nobody can read is missing.
    pub fn read_all(&self, ids: Vec<Id>) -> Vec<Shelf> {
        let read = |ids: &[Id]| -> Vec<Shelf> {
            let shelf = |id: &Id| {
                let (entry, seen) = self.read(id)?;
                Some(Shelf::new(id.clone(), entry, seen))
            };
            ids.iter().filter_map(shelf).collect()
        };
        let threads = thread::available_parallelism().map_or(1, |it| it.get().min(MOST_THREADS));
        let part = ids.len().div_ceil(threads).max(1);
        if threads == 1 || ids.len() < MOST_THREADS {
            return read(&ids);
        }
        thread::scope(|scope| {
            let parts: Vec<_> = ids
                .chunks(part)
                .map(|ids| scope.spawn(move || read(ids)))
                .collect();
            let all = parts.into_iter().filter_map(|part| part.join().ok());
            all.flatten().collect()
        })
    }

    pub fn read(&self, id: &Id) -> Option<(Entry, Seen)> {
        let mut file = File::open(self.file(id)).ok()?;
        let seen = Seen::of(&file.metadata().ok()?);
        if seen.length > LARGEST {
            return None;
        }
        let mut bytes = Vec::with_capacity(usize::try_from(seen.length).ok()? + 1);
        file.read_to_end(&mut bytes).ok()?;
        let entry = serde_json::from_slice::<Entry>(&bytes).ok()?;
        // Somebody may have written an empty list of things into it.
        (entry.taken != Time::default()).then_some((entry, seen))
    }

    pub fn has(&self, id: &Id) -> bool {
        self.file(id).exists()
    }

    pub fn write(&self, id: &Id, entry: &Entry) -> io::Result<Seen> {
        let text = serde_json::to_string(entry).map_err(io::Error::other)?;
        let file = self.file(id);
        replace(&file, text.as_bytes())?;
        fs::metadata(&file).map(|about| Seen::of(&about))
    }

    /// The time, and a number if there are several of it. The empty file holds the name for whoever asked first.
    pub fn new_id(&self, [year, month, day, hour, minute, second]: Time) -> io::Result<Id> {
        make_folder(&self.folder)?;
        let name = format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}");
        let mut names = (1..=MOST_IN_A_SECOND).map(|number| match number {
            1 => name.clone(),
            number => format!("{name}-{number}"),
        });
        let free = names.find_map(|name| {
            let id = Id::read(&name)?;
            match File::create_new(self.file(&id)) {
                Ok(_) => Some(Ok(id)),
                Err(why) if why.kind() == io::ErrorKind::AlreadyExists => None,
                Err(why) => Some(Err(why)),
            }
        });
        free.unwrap_or_else(|| Err(io::Error::other("no name is free")))
    }

    /// Whether nobody else has this id now.
    pub fn take(&self, id: &Id) -> bool {
        make_folder(&self.folder).is_ok() && File::create_new(self.file(id)).is_ok()
    }

    /// Gives back how many bytes it needs.
    pub fn keep(&self, id: &Id, original: &Original) -> io::Result<u64> {
        let marks = original.marks.as_bytes();
        replace(&self.of_original(id, PICTURE), &original.picture)?;
        replace(&self.of_original(id, MARKS), marks)?;
        Ok((original.picture.len() + marks.len()) as u64)
    }

    pub fn original(&self, id: &Id) -> Option<Original> {
        Some(Original {
            picture: fs::read(self.of_original(id, PICTURE)).ok()?,
            // Without its marks it is still the picture as it was taken.
            marks: fs::read_to_string(self.of_original(id, MARKS)).unwrap_or_default(),
        })
    }

    pub fn drop_original(&self, id: &Id) -> io::Result<()> {
        gone(&self.of_original(id, PICTURE))?;
        gone(&self.of_original(id, MARKS))
    }

    /// First the large part, so that nothing stays behind that no entry knows.
    pub fn delete(&self, id: &Id) -> io::Result<()> {
        self.drop_original(id)?;
        gone(&self.file(id))
    }

    /// After something went wrong in the middle.
    pub fn forget(&self, id: &Id) {
        let _ = self.delete(id);
    }

    /// Deletes what was left behind when openctrl ended in the middle: files that were never finished, and originals of entries
    /// that are not there. What somebody may still be writing stays.
    pub fn sweep(&self, now: SystemTime) {
        let originals = self.folder.join(ORIGINALS);
        for (folder, holds_originals) in [(&self.folder, false), (&originals, true)] {
            for file in entries(folder) {
                let path = file.path();
                let is_of = |ending: &str| path.extension().is_some_and(|it| it == ending);
                let id = || Id::read(path.file_stem()?.to_str()?);
                let has_entry = || id().is_none_or(|id| self.has(&id));
                let Ok(about) = file.metadata() else { continue };
                let is_lost = is_of(UNFINISHED)
                    // The name was taken, and nothing came of it.
                    || is_of(ENTRY) && about.len() == 0
                    || holds_originals && (is_of(PICTURE) || is_of(MARKS)) && !has_entry();
                let age = about.modified().ok();
                let age = age.and_then(|it| now.duration_since(it).ok());
                if is_lost && age.is_some_and(|age| age > LEFT_BEHIND) {
                    let _ = fs::remove_file(&path);
                }
            }
        }
    }
}

fn entries(folder: &Path) -> impl Iterator<Item = fs::DirEntry> {
    fs::read_dir(folder).into_iter().flatten().flatten()
}

fn gone(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => Err(why),
        _ => Ok(()),
    }
}

/// How long it is, and when it was written.
pub(super) fn traits(file: &Path) -> Option<(u64, u64)> {
    let about = fs::metadata(file).ok().filter(fs::Metadata::is_file)?;
    Some((about.len(), millis(about.modified().ok()?)))
}

fn millis(time: SystemTime) -> u64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or_default()
}

/// The one file beside it that is as long and was written at the same moment. Another name changes neither.
pub(super) fn same_file(file: &Path, bytes: u64, written: u64) -> Option<PathBuf> {
    if (bytes, written) == (0, 0) {
        return None;
    }
    let ending = file.extension()?.to_ascii_lowercase();
    let same = entries(file.parent()?).map(|it| it.path()).filter(|path| {
        let other = path.extension().map(|it| it.to_ascii_lowercase());
        other.as_ref() == Some(&ending) && traits(path) == Some((bytes, written))
    });
    let same: Vec<_> = same.take(2).collect();
    let [one] = <[PathBuf; 1]>::try_from(same).ok()?;
    Some(one)
}
