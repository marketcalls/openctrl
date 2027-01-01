//! Every picture and video that openctrl took, so that the person finds it again: by day, by app, by own words, and by the words
//! that are written in it.
//!
//! - Each has a small text file of its own in openctrl's folder, which only this person may read. So a damaged file costs one
//!   entry and not all of them, and two starts of openctrl do not get in each other's way.
//! - [`read`] understands what people say about their pictures, and [`Search`] finds them. Neither needs an AI.
//! - The picture itself is where the person wants it. The album only knows its place. If it can go on being edited, the album
//!   also keeps it as it was taken, with its marks, for a while. How long stands in `limit.rs`.

mod day;
mod disk;
mod limit;
mod said;
mod search;

pub use day::{Stretch, Time, When};
pub use limit::{DAYS_KEPT, MOST_BYTES, MOST_ENTRIES, Tidied};
pub use said::{Does, Find, Which, read, typed};
pub use search::Search;

use disk::{Disk, Seen};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Picture,
    Video,
    /// A moving GIF.
    Moving,
}

/// The name of its file, without the ending. It begins with the time, and two are never the same.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(String);

impl fmt::Display for Id {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        to.write_str(&self.0)
    }
}

/// What is known about a picture or a video.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub kind: Kind,
    /// Where it was saved. Nothing if it never was.
    pub file: Option<PathBuf>,
    /// Of that file. With the next one it tells whether a file with another name is the same one.
    pub bytes: u64,
    /// When that file was written, in milliseconds since 1970.
    pub written: u64,
    pub taken: Time,
    pub app: String,
    /// Of the window.
    pub title: String,
    /// What the person calls it. Each can have several words in it.
    pub own_words: Vec<String>,
    /// Those that can be read in the finished picture. Never those of the original, because something may be hidden now.
    pub words: String,
    /// In pixels.
    pub width: u32,
    pub height: u32,
    /// Of a video.
    pub seconds: f32,
    /// The name of its folder among the recordings, as long as it can go on being cut. See [`crate::film::Recording`].
    pub recording: Option<String>,
    /// As long as it can go on being edited.
    pub original: Option<Kept>,
    /// What a newer version wrote. It is still there after going back to this one and forward again.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

/// What the album holds of an original.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub bytes: u64,
    /// When it was last opened or changed.
    pub used: Time,
}

/// A picture as it was taken, and what was put on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Original {
    /// The bytes of a file.
    pub picture: Vec<u8>,
    /// As the editor writes them. The album does not look into them.
    pub marks: String,
}

/// An entry that was taken out, with all that is needed to bring it back. It is nowhere else any more.
#[derive(Clone, Debug, PartialEq)]
pub struct Removed {
    pub id: Id,
    pub entry: Entry,
    original: Option<Original>,
}

/// Where the file of an entry is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whereabouts {
    There(PathBuf),
    /// The person gave it another name, and the album knows that now.
    Renamed(PathBuf),
    /// They deleted it or put it elsewhere.
    Gone,
    /// It was never saved.
    Never,
}

/// Read once, and then kept in memory as long as somebody looks at it. 10,000 entries need some megabytes, so let go of it when
/// the person closes their pictures.
pub struct Album {
    disk: Disk,
    /// The newest first.
    all: Vec<Shelf>,
    unreadable: usize,
}

/// An entry, and what makes finding it quick.
#[derive(Debug)]
struct Shelf {
    id: Id,
    entry: Entry,
    /// All words of it, as they are compared.
    text: String,
    seen: Seen,
}

impl Shelf {
    fn new(id: Id, entry: Entry, seen: Seen) -> Shelf {
        let text = search::text(&entry);
        Shelf {
            id,
            entry,
            text,
            seen,
        }
    }
}

impl Album {
    /// `folder` is one of openctrl's own. It comes into being with the first entry. Takes a moment, so never on the UI thread.
    pub fn open(folder: &Path) -> Album {
        let mut album = Album {
            disk: Disk::new(folder),
            all: Vec::new(),
            unreadable: 0,
        };
        album.refresh();
        album
    }

    /// Takes in what another openctrl or the person changed in the folder meanwhile.
    pub fn refresh(&mut self) {
        let now = self.disk.list();
        let mut known: HashMap<Id, Shelf> = self
            .all
            .drain(..)
            .map(|shelf| (shelf.id.clone(), shelf))
            .collect();
        let mut others = Vec::new();
        for (id, seen) in now {
            match known.remove(&id).filter(|shelf| shelf.seen == seen) {
                Some(shelf) => self.all.push(shelf),
                None => others.push(id),
            }
        }
        let asked = others.len();
        let read = self.disk.read_all(others);
        self.unreadable = asked - read.len();
        self.all.extend(read);
        self.sort();
    }

    fn sort(&mut self) {
        self.all.sort_by(|one, other| {
            (&other.entry.taken, &other.id).cmp(&(&one.entry.taken, &one.id))
        });
    }

    /// The newest first.
    pub fn entries(&self) -> impl ExactSizeIterator<Item = (&Id, &Entry)> {
        self.all.iter().map(|shelf| (&shelf.id, &shelf.entry))
    }

    pub fn get(&self, id: &Id) -> Option<&Entry> {
        self.shelf(id).map(|at| &self.all[at].entry)
    }

    fn shelf(&self, id: &Id) -> Option<usize> {
        self.all.iter().position(|shelf| shelf.id == *id)
    }

    /// How many files nobody could read. They stay where they are, and do no harm.
    pub fn unreadable(&self) -> usize {
        self.unreadable
    }

    /// The names of the apps, and how many pictures there are of each. The most first.
    pub fn apps(&self) -> Vec<(String, usize)> {
        counted(self.all.iter().map(|shelf| shelf.entry.app.as_str()))
    }

    /// The same for the own words of the person.
    pub fn own_words(&self) -> Vec<(String, usize)> {
        let words = self.all.iter().flat_map(|shelf| &shelf.entry.own_words);
        counted(words.map(String::as_str))
    }

    /// Right after it was taken. An original goes with it if it can go on being edited.
    pub fn add(&mut self, entry: Entry, original: Option<&Original>) -> Result<Id, String> {
        let id = self.disk.new_id(entry.taken).map_err(|it| reason(&it))?;
        self.write_all(id.clone(), entry, original)?;
        Ok(id)
    }

    fn write_all(
        &mut self,
        id: Id,
        mut entry: Entry,
        original: Option<&Original>,
    ) -> Result<(), String> {
        if let Some(original) = original {
            let bytes = self.disk.keep(&id, original);
            let bytes = bytes.map_err(|why| {
                self.disk.forget(&id);
                reason(&why)
            })?;
            let used = entry.original.map_or(entry.taken, |it| it.used);
            entry.original = Some(Kept { bytes, used });
        } else {
            entry.original = None;
        }
        entry.make_fit();
        let seen = self.disk.write(&id, &entry).map_err(|why| {
            self.disk.forget(&id);
            reason(&why)
        })?;
        self.all.push(Shelf::new(id, entry, seen));
        self.sort();
        Ok(())
    }

    /// Another openctrl may have deleted it meanwhile, and then no change may bring it back.
    fn still_there(&mut self, id: &Id) -> Result<usize, String> {
        let at = self.shelf(id).ok_or(NOT_THERE)?;
        if !self.disk.has(id) {
            self.all.remove(at);
            return Err(NOT_THERE.into());
        }
        Ok(at)
    }

    /// Changes what is on the disk now, so nothing is lost that another openctrl wrote meanwhile.
    pub fn change(&mut self, id: &Id, change: impl FnOnce(&mut Entry)) -> Result<(), String> {
        let at = self.still_there(id)?;
        let mut entry = match self.disk.read(id) {
            Some((entry, _)) => entry,
            None => self.all[at].entry.clone(),
        };
        change(&mut entry);
        entry.make_fit();
        let seen = self.disk.write(id, &entry).map_err(|it| reason(&it))?;
        self.all[at] = Shelf::new(id.clone(), entry, seen);
        self.sort();
        Ok(())
    }

    /// Own words that are there already are not there twice.
    pub fn add_words(&mut self, id: &Id, words: &[String]) -> Result<(), String> {
        self.change(id, |entry| {
            for word in words.iter().map(|word| word.trim()) {
                let is_same = |it: &String| it.to_lowercase() == word.to_lowercase();
                if !word.is_empty() && !entry.own_words.iter().any(is_same) {
                    entry.own_words.push(word.into());
                }
            }
        })
    }

    pub fn take_words_off(&mut self, id: &Id, words: &[String]) -> Result<(), String> {
        let words: Vec<_> = words.iter().map(|it| it.trim().to_lowercase()).collect();
        self.change(id, |entry| {
            entry
                .own_words
                .retain(|it| !words.contains(&it.to_lowercase()));
        })
    }

    /// After every change in the editor that was saved, and when somebody opens it again.
    pub fn keep_original(&mut self, id: &Id, original: &Original, now: Time) -> Result<(), String> {
        self.still_there(id)?;
        let bytes = self.disk.keep(id, original).map_err(|it| reason(&it))?;
        self.change(id, |entry| {
            entry.original = Some(Kept { bytes, used: now });
        })
    }

    /// To go on editing. Nothing if it was dropped, or if somebody deleted it.
    pub fn original(&self, id: &Id) -> Option<Original> {
        self.disk.original(id)
    }

    /// Takes it out of the album, with its original. The saved file stays: that one goes to the trash of the system.
    pub fn remove(&mut self, id: &Id) -> Result<Removed, String> {
        let at = self.shelf(id).ok_or(NOT_THERE)?;
        let original = self.disk.original(id);
        self.disk.delete(id).map_err(|it| reason(&it))?;
        let shelf = self.all.remove(at);
        Ok(Removed {
            id: shelf.id,
            entry: shelf.entry,
            original,
        })
    }

    /// As if it had never been gone. It gets another id if somebody took its own one meanwhile.
    pub fn put_back(&mut self, removed: &Removed) -> Result<Id, String> {
        let id = match self.disk.take(&removed.id) {
            true => removed.id.clone(),
            false => self
                .disk
                .new_id(removed.entry.taken)
                .map_err(|it| reason(&it))?,
        };
        let entry = removed.entry.clone();
        self.write_all(id.clone(), entry, removed.original.as_ref())?;
        Ok(id)
    }

    /// Looks for the file of this entry. If it is not there any more, this goes through its folder, and a Mac may ask the person
    /// whether openctrl may do that. So ask only when they want to see this one.
    pub fn whereabouts(&mut self, id: &Id) -> Whereabouts {
        let Some(entry) = self.get(id) else {
            return Whereabouts::Gone;
        };
        let Some(file) = entry.file.clone() else {
            return Whereabouts::Never;
        };
        if file.is_file() {
            return Whereabouts::There(file);
        }
        let Some(other) = disk::same_file(&file, entry.bytes, entry.written) else {
            return Whereabouts::Gone;
        };
        // If that cannot be written down, it is found again the next time.
        let _ = self.change(id, |entry| entry.file = Some(other.clone()));
        Whereabouts::Renamed(other)
    }
}

impl Entry {
    /// Notes where it was saved, and what tells that file from others.
    pub fn saved_as(&mut self, file: PathBuf) {
        (self.bytes, self.written) = disk::traits(&file).unwrap_or_default();
        self.file = Some(file);
    }

    /// So that it can be read again, and quickly: a long page has more words than anybody looks for.
    fn make_fit(&mut self) {
        const MOST_LETTERS: usize = 20_000;
        const LONGEST_NAME: usize = 500;
        self.own_words.truncate(MOST_OWN_WORDS);
        let names = [&mut self.app, &mut self.title];
        let names = names.into_iter().chain(&mut self.own_words);
        for name in names {
            cut(name, LONGEST_NAME);
        }
        cut(&mut self.words, MOST_LETTERS);
        if !self.seconds.is_finite() || self.seconds < 0.0 {
            self.seconds = 0.0;
        }
        // A clock that shows nothing. An entry without a time counts as damaged.
        if self.taken == Time::default() {
            self.taken = [1970, 1, 1, 0, 0, 0];
        }
    }
}

/// Of one picture.
const MOST_OWN_WORDS: usize = 100;

fn cut(text: &mut String, most: usize) {
    if let Some((end, _)) = text.char_indices().nth(most) {
        text.truncate(end);
    }
}

fn counted<'a>(names: impl Iterator<Item = &'a str>) -> Vec<(String, usize)> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for name in names.filter(|name| !name.trim().is_empty()) {
        *counts.entry(name).or_default() += 1;
    }
    let mut counts: Vec<_> = counts
        .into_iter()
        .map(|(name, count)| (name.to_owned(), count))
        .collect();
    counts.sort_by(|one, other| (other.1, &one.0).cmp(&(one.1, &other.0)));
    counts
}

const NOT_THERE: &str = "This picture is not in your pictures any more.";

/// Without the path, because it has the name of the person in it.
fn reason(error: &std::io::Error) -> String {
    use std::io::ErrorKind::{PermissionDenied, QuotaExceeded, ReadOnlyFilesystem, StorageFull};
    let why = match error.kind() {
        StorageFull | QuotaExceeded => {
            "the disk is full. Delete something that you do not need, and say it again"
        }
        PermissionDenied | ReadOnlyFilesystem => {
            "openctrl may not write into its own folder. Starting the computer again can help"
        }
        _ => "its own folder did not take it. Say it again in a moment",
    };
    format!("I could not note that about your pictures, because {why}.")
}

#[cfg(test)]
mod tests;
