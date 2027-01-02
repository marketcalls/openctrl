//! What openctrl has written, so that "add a slide" still works tomorrow: the content of the last presentations, where their files are,
//! and the pictures on them. It lies in the folder of openctrl, and only the person may read it.
//!
//! It goes when their file goes. But a file can also be away for a moment, or have another name. So openctrl waits a while before it
//! forgets one, and looks for it in the same folder.

use super::version::{LARGEST, Version, sum};
use openctrl_core::private_file::{self, UNFINISHED};
use openctrl_desktop::slides::ENDING;
use std::collections::HashSet;
use std::fs;
use std::io::{
    self,
    ErrorKind::{InvalidFilename, NotFound},
};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// So many presentations.
pub const MOST: usize = 20;
/// A picture is put aside before the slide with it is written, perhaps by another openctrl at this moment. Later nobody needs one that
/// is on no slide.
const UNUSED: Duration = Duration::from_secs(24 * 3_600);
/// Somebody has deleted the file, and not only put it aside for a moment.
const IS_GONE: Duration = Duration::from_secs(3_600);
/// Its whole folder is away: a stick, a disk in the network, or a cloud that has not started. That can take days.
const IS_AWAY: Duration = Duration::from_secs(30 * 24 * 3_600);

pub struct Kept {
    folder: PathBuf,
    /// Each with its number, the newest first. Nothing before somebody has asked. If the disk does not take one, it is known at least
    /// until openctrl ends.
    known: Mutex<Option<Vec<(u64, Version)>>>,
}

impl Kept {
    /// Reads nothing yet. Nobody else may put anything into this folder.
    pub fn new(folder: PathBuf) -> Kept {
        Kept {
            folder,
            known: Mutex::default(),
        }
    }

    /// The newest first, and only those whose file is there at this moment.
    pub fn all(&self) -> Vec<Version> {
        self.with(SystemTime::now(), |known| {
            let there = known.iter().filter(|(_, it)| it.missing.is_none());
            there.map(|(_, it)| it.clone()).collect()
        })
    }

    /// Forgets those whose file is gone. Whoever has deleted it does not want its content to stay here. See
    /// [`Slides::keeps_tidy`](super::Slides::keeps_tidy).
    pub fn looks_around(&self, now: SystemTime) {
        self.with(now, |known| {
            let is_over = |(_, it): &(u64, Version)| {
                let missing = it.missing.and_then(|since| now.duration_since(since).ok());
                let its_folder_is_there = it.file.parent().is_some_and(Path::is_dir);
                let patience = if its_folder_is_there {
                    IS_GONE
                } else {
                    IS_AWAY
                };
                missing.is_some_and(|it| it > patience)
            };
            let (over, rest): (Vec<_>, Vec<_>) = known.drain(..).partition(is_over);
            *known = rest;
            let used = pictures_of(known);
            for (number, version) in &over {
                self.forget_file(*number);
                for picture in version.pictures().filter(|it| !used.contains(it)) {
                    let _ = self.picture_file(picture).map(fs::remove_file); // or at the next start
                }
            }
        });
    }

    /// What openctrl wrote into this file last.
    pub fn of(&self, file: &Path) -> Option<Version> {
        self.all().into_iter().find(|it| it.file == file)
    }

    /// From now on it is the newest one, and in the place of what was known about its file. Says whether the disk has taken it. If not,
    /// it is known until openctrl ends, and what was kept before stays.
    pub fn put(&self, version: Version) -> bool {
        self.with(SystemTime::now(), |known| {
            // Also behind those that a newer openctrl has written.
            let files = entries(&self.folder).filter_map(|it| number_of(&it.path()));
            let number = known.iter().map(|it| it.0).chain(files).max();
            let number = number.unwrap_or_default() + 1;
            // First the new one, so that a crash in between loses nothing.
            let is_kept = self.writes(number, &version);
            known.retain(|(number, it)| {
                let stays = it.file != version.file;
                if !stays && is_kept {
                    self.forget_file(*number);
                }
                stays
            });
            known.insert(0, (number, version));
            let old = known.split_off(known.len().min(MOST));
            old.iter().for_each(|(number, _)| self.forget_file(*number));
            is_kept
        })
    }

    pub fn remove(&self, file: &Path) {
        self.with(SystemTime::now(), |known| {
            known.retain(|(number, it)| {
                let stays = it.file != file;
                if !stays {
                    self.forget_file(*number);
                }
                stays
            });
        });
    }

    fn with<T>(&self, now: SystemTime, work: impl FnOnce(&mut Vec<(u64, Version)>) -> T) -> T {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let known = known.get_or_insert_with(|| {
            let known = self.read();
            self.sweep(&known);
            known
        });
        self.looks_for_files(known, now);
        work(known)
    }

    /// Somebody may have given one another name, or put it away.
    fn looks_for_files(&self, known: &mut [(u64, Version)], now: SystemTime) {
        for at in 0..known.len() {
            let (number, version) = &known[at];
            let is_missing = fs::metadata(&version.file).is_err_and(|why| why.kind() == NotFound);
            let found = is_missing.then(|| renamed(version, known)).flatten();
            let missing = match (is_missing && found.is_none(), version.missing) {
                (false, _) => None,
                (true, since) => since.or(Some(now)),
            };
            if found.is_none() && missing == version.missing {
                continue;
            }
            let (number, file) = (*number, found.unwrap_or_else(|| version.file.clone()));
            let version = &mut known[at].1;
            (version.file, version.missing) = (file, missing);
            self.writes(number, version); // if the disk does not take it, the next start looks for it once more
        }
    }

    fn read(&self) -> Vec<(u64, Version)> {
        let read = |file: fs::DirEntry| {
            let path = file.path();
            let number = number_of(&path)?;
            let is_sound = file
                .metadata()
                .is_ok_and(|it| it.is_file() && it.len() <= LARGEST);
            let text = is_sound.then(|| fs::read(&path).ok())??;
            Some((number, Version::from_text(&text)?))
        };
        let mut known: Vec<_> = entries(&self.folder).filter_map(read).collect();
        known.sort_by_key(|(number, _)| std::cmp::Reverse(*number));
        // A crash can leave two about the same file, or one too many. The newest count.
        let (mut files, mut count) = (HashSet::new(), 0);
        known.retain(|(number, it)| {
            let stays = count < MOST && files.insert(it.file.clone());
            match stays {
                true => count += 1,
                false => self.forget_file(*number),
            }
            stays
        });
        known
    }

    fn file(&self, number: u64) -> PathBuf {
        self.folder.join(format!("{number}.json"))
    }

    /// Says whether it is on the disk now.
    fn writes(&self, number: u64, version: &Version) -> bool {
        let text = version.as_text();
        text.is_some_and(|it| private_file::replace(&self.file(number), &it).is_ok())
    }

    fn forget_file(&self, number: u64) {
        let _ = fs::remove_file(self.file(number)); // the next start reads it, and finds the newer one or no file
    }

    /// The bytes of a picture that was put aside.
    pub fn picture(&self, name: &str) -> Option<Vec<u8>> {
        fs::read(self.picture_file(name)?).ok()
    }

    /// Puts a picture aside and gives back its name. The same picture has the same one.
    pub fn put_picture(&self, bytes: &[u8]) -> io::Result<String> {
        let mut name = sum(bytes);
        name.truncate(32);
        let file = self.picture_file(&name).ok_or(InvalidFilename)?;
        private_file::replace(&file, bytes)?;
        Ok(name)
    }

    /// A name can come from the AI. So it never leads anywhere else.
    fn picture_file(&self, name: &str) -> Option<PathBuf> {
        let is_name = !name.is_empty() && name.chars().all(|it| it.is_ascii_hexdigit());
        is_name.then(|| self.folder.join(PICTURES).join(name))
    }

    /// Takes away what belongs to nothing any more: pictures that are on no slide, and half a file after a crash. Only once after every
    /// start, because the person can take back what was written since.
    fn sweep(&self, known: &[(u64, Version)]) {
        let used = pictures_of(known);
        let pictures = self.folder.join(PICTURES);
        let is_used = |file: &fs::DirEntry| {
            let name = file.file_name();
            name.to_str().is_some_and(|it| used.contains(it))
        };
        let is_half =
            |file: &fs::DirEntry| file.path().extension().is_some_and(|it| it == UNFINISHED);
        let unused = entries(&pictures).filter(|it| !is_used(it));
        let halves = entries(&self.folder).filter(is_half);
        for file in unused.chain(halves).filter(is_old) {
            let _ = fs::remove_file(file.path()); // the next start tries it again
        }
    }
}

const PICTURES: &str = "pictures";

fn pictures_of(known: &[(u64, Version)]) -> HashSet<&str> {
    known.iter().flat_map(|(_, it)| it.pictures()).collect()
}

/// The same file under another name in the same folder. Nothing if it is one that openctrl knows already.
fn renamed(version: &Version, known: &[(u64, Version)]) -> Option<PathBuf> {
    let files = entries(version.file.parent()?).map(|it| it.path());
    let mut files = files.filter(|file| {
        let ending = file.extension().unwrap_or_default();
        ending.eq_ignore_ascii_case(ENDING) && !known.iter().any(|(_, it)| it.file == *file)
    });
    files.find(|file| version.is_in(file))
}

fn entries(folder: &Path) -> impl Iterator<Item = fs::DirEntry> {
    fs::read_dir(folder).into_iter().flatten().flatten()
}

fn is_old(file: &fs::DirEntry) -> bool {
    let written = || file.metadata().ok()?.modified().ok();
    let age = written().and_then(|it| SystemTime::now().duration_since(it).ok());
    age.is_some_and(|it| it > UNUSED)
}

fn number_of(file: &Path) -> Option<u64> {
    let name = file.file_name()?.to_str()?;
    name.strip_suffix(".json")?.parse().ok()
}
