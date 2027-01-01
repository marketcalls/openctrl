//! What openctrl has written, so that "add a slide" still works tomorrow: the content of the last presentations, where their files are, and
//! the pictures on them. It lies in the folder of openctrl, and only the person may read it. It goes when their file goes.

use openctrl_core::private_file::{self, UNFINISHED};
use openctrl_core::slides::{MOST_SLIDES, Picture, Presentation};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, Metadata};
use std::io::ErrorKind::NotFound;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// So many presentations.
pub const MOST: usize = 20;
/// Of one of them, in bytes. Two hundred slides that are as full as they can be stay below that in every language.
const LARGEST: u64 = 16_000_000;
/// A picture is put aside before the slide with it is written, perhaps by another openctrl at this moment. Later nobody needs one that is on
/// no slide.
const UNUSED: Duration = Duration::from_secs(24 * 3_600);

/// Of the files here. One with another number is left alone.
const VERSION: u64 = 1;

/// A presentation as openctrl wrote it.
#[derive(Clone)]
pub struct Version {
    pub file: PathBuf,
    pub presentation: Presentation,
    /// More slides were announced.
    pub goes_on: bool,
    print: Print,
}

/// Tells whether a file is still the same one.
#[derive(Clone, PartialEq)]
struct Print {
    bytes: u64,
    /// In milliseconds since 1970. With the same time and the same size, nobody has to read the file, which may be in the cloud.
    written: u64,
    sum: String,
}

impl Version {
    /// `bytes` is what was written there a moment ago.
    pub fn new(file: PathBuf, bytes: &[u8], presentation: Presentation, goes_on: bool) -> Version {
        let written = fs::metadata(&file).ok().and_then(|it| written(&it));
        let print = Print {
            bytes: bytes.len() as u64,
            written: written.unwrap_or_default(),
            sum: sum(bytes),
        };
        Version {
            file,
            presentation,
            goes_on,
            print,
        }
    }

    /// The same one at another place.
    pub fn at(self, file: PathBuf) -> Version {
        Version { file, ..self }
    }

    /// As far as one can see it without reading the file.
    pub fn seems_untouched(&self) -> bool {
        let about = fs::metadata(&self.file).ok();
        let is_same_size = about
            .as_ref()
            .is_some_and(|it| it.len() == self.print.bytes);
        let is_same_time = || about.as_ref().and_then(written) == Some(self.print.written);
        is_same_size && (is_same_time() || self.is_untouched())
    }

    /// Whether every byte is still what openctrl wrote. Before something takes the place of the file, only this counts.
    pub fn is_untouched(&self) -> bool {
        fs::read(&self.file).is_ok_and(|bytes| sum(&bytes) == self.print.sum)
    }

    fn pictures(&self) -> impl Iterator<Item = &str> {
        let pictures = self.presentation.slides.iter();
        pictures.filter_map(|slide| match &slide.picture {
            Some(Picture::Kept(name)) => Some(name.as_str()),
            _ => None,
        })
    }

    fn as_text(&self) -> Option<Vec<u8>> {
        let all = json!({
            "version": VERSION,
            "file": self.file.to_str()?,
            "bytes": self.print.bytes,
            "written": self.print.written,
            "sum": self.print.sum,
            "goes_on": self.goes_on,
            "presentation": self.presentation,
        });
        let text = serde_json::to_vec(&all).ok()?;
        (text.len() as u64 <= LARGEST).then_some(text)
    }

    /// Nothing if a newer openctrl has written it, or if it is damaged.
    fn from_text(text: &[u8]) -> Option<Version> {
        let mut all: Value = serde_json::from_slice(text).ok()?;
        if all["version"] != VERSION {
            return None;
        }
        let presentation: Presentation = serde_json::from_value(all["presentation"].take()).ok()?;
        let file = PathBuf::from(all["file"].as_str()?);
        let can_be = (1..=MOST_SLIDES).contains(&presentation.slides.len()) && file.is_absolute();
        can_be.then_some(Version {
            file,
            presentation,
            goes_on: all["goes_on"].as_bool()?,
            print: Print {
                bytes: all["bytes"].as_u64()?,
                written: all["written"].as_u64()?,
                sum: all["sum"].as_str()?.into(),
            },
        })
    }
}

fn sum(bytes: &[u8]) -> String {
    let sum = Sha256::digest(bytes);
    sum.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn written(about: &Metadata) -> Option<u64> {
    let since = about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    since.as_millis().try_into().ok()
}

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
