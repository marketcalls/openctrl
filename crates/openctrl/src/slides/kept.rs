//! What openctrl has written, so that "add a slide" still works tomorrow: the content of the last presentations, where their files are, and
//! the pictures on them. It lies in the folder of openctrl, and only the person may read it. It goes when their file goes.

use super::version::{LARGEST, Version, sum};
use openctrl_core::private_file::{self, UNFINISHED};
use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind::NotFound;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

/// So many presentations.
pub const MOST: usize = 20;
/// A picture is put aside before the slide with it is written, perhaps by another openctrl at this moment. Later nobody needs one that is on
/// no slide.
const UNUSED: Duration = Duration::from_secs(24 * 3_600);

pub struct Kept {
    folder: PathBuf,
    /// Each with its number, the newest first. Nothing before somebody has asked. If the disk does not take one, it is known at least until
    /// openctrl ends.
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

    /// The newest first. Without those whose file is gone: whoever has deleted it does not want its content to stay here.
    pub fn all(&self) -> Vec<Version> {
        self.with(|known| known.iter().map(|(_, it)| it.clone()).collect())
    }

    /// What openctrl wrote into this file last.
    pub fn of(&self, file: &Path) -> Option<Version> {
        self.all().into_iter().find(|it| it.file == file)
    }

    /// From now on it is the newest one, and in the place of what was known about its file.
    pub fn put(&self, version: Version) {
        self.with(|known| {
            // Also behind those that a newer openctrl has written.
            let files = entries(&self.folder).filter_map(|it| number_of(&it.path()));
            let number = known.iter().map(|it| it.0).chain(files).max();
            let number = number.unwrap_or_default() + 1;
            let is_same = |it: &(u64, Version)| it.1.file == version.file;
            let same: Vec<u64> = known
                .iter()
                .filter(|it| is_same(it))
                .map(|it| it.0)
                .collect();
            // First the new one, so that a crash in between loses nothing.
            if let Some(text) = version.as_text() {
                let _ = private_file::replace(&self.file(number), &text); // then it is known until openctrl ends
            }
            same.iter().for_each(|it| self.forget_file(*it));
            known.retain(|(number, _)| !same.contains(number));
            known.insert(0, (number, version));
            let old = known.split_off(known.len().min(MOST));
            old.iter().for_each(|(number, _)| self.forget_file(*number));
        });
    }

    pub fn remove(&self, file: &Path) {
        self.with(|known| {
            known.retain(|(number, it)| {
                let stays = it.file != file;
                if !stays {
                    self.forget_file(*number);
                }
                stays
            });
        });
    }

    fn with<T>(&self, work: impl FnOnce(&mut Vec<(u64, Version)>) -> T) -> T {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let known = known.get_or_insert_with(|| {
            let known = self.read();
            self.sweep(&known);
            known
        });
        known.retain(|(number, it)| {
            let is_gone = fs::metadata(&it.file).is_err_and(|why| why.kind() == NotFound);
            if is_gone {
                self.forget_file(*number);
            }
            !is_gone
        });
        work(known)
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

    fn forget_file(&self, number: u64) {
        let _ = fs::remove_file(self.file(number)); // the next start reads it, and finds the newer one or no file
    }

    /// The bytes of a picture that was put aside.
    pub fn picture(&self, name: &str) -> Option<Vec<u8>> {
        fs::read(self.picture_file(name)?).ok()
    }

    /// Puts a picture aside and gives back its name. The same picture has the same one.
    pub fn put_picture(&self, bytes: &[u8]) -> Option<String> {
        let name = sum(bytes).get(..32)?.to_owned();
        private_file::replace(&self.picture_file(&name)?, bytes).ok()?;
        Some(name)
    }

    /// A name can come from the AI. So it never leads anywhere else.
    fn picture_file(&self, name: &str) -> Option<PathBuf> {
        let is_name = !name.is_empty() && name.chars().all(|it| it.is_ascii_hexdigit());
        is_name.then(|| self.folder.join(PICTURES).join(name))
    }

    /// Takes away what belongs to nothing any more: pictures that are on no slide, and half a file after a crash. Only once after every
    /// start, because the person can take back what was written since.
    fn sweep(&self, known: &[(u64, Version)]) {
        let used: HashSet<&str> = known.iter().flat_map(|(_, it)| it.pictures()).collect();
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
