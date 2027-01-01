//! Every picture and video that openctrl took, so that the person finds it again: by day, by app, by own words, and by the words
//! that are written in it.
//!
//! - Each has a small text file of its own in openctrl's folder, which only this person may read. So a damaged file costs one
//!   entry and not all of them, and two starts of openctrl do not get in each other's way.
//! - [`read`] understands what people say about their pictures, and [`Search`] finds them. Neither needs an AI.
//! - The picture itself is where the person wants it. The album only knows its place. If it can go on being edited, the album
//!   also keeps it as it was taken, with its marks, for a while. How long stands in `limit.rs`, and how in `large.rs`.

mod day;
mod disk;
mod large;
mod limit;
mod recordings;
mod said;
mod search;
mod told;

pub use day::{Stretch, Time, When};
pub use limit::{DAYS_KEPT, MOST_BYTES, MOST_ENTRIES, Tidied};
pub use recordings::{DAYS_RECORDED, MOST_RECORDED, SURE_DAYS};
pub use said::{Does, Find, Which, read, typed};
pub use search::Search;

use disk::{Disk, Seen};
use large::Way;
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
    /// How large that is, and when the video was last opened or changed. See `recordings.rs`.
    pub held: Option<Kept>,
    /// As long as it can go on being edited.
    pub original: Option<Kept>,
    /// Two pictures with the same text here look the same. Nothing as long as nobody has changed or saved it.
    pub looks: Option<String>,
    /// How it looked when its file was written.
    pub file_looks: Option<String>,
    /// What a newer version wrote. It is still there after going back to this one and forward again.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

/// What is held of an original, or of a recording.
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
    /// The bytes of a file. They never change.
    pub picture: Vec<u8>,
    /// As the editor writes them. The album does not look into them.
    pub marks: String,
    /// Other pictures that the marks need, each by the name that it has in there.
    pub parts: Vec<(String, Vec<u8>)>,
}

/// What the editor made of it.
#[derive(Clone, Copy, Debug)]
pub struct Changed<'a> {
    /// Only needed if the album has no original of it any more.
    pub picture: Option<&'a [u8]>,
    pub marks: &'a str,
    /// Every picture that these marks need. Without the bytes if [`Album::has_part`]. A name belongs to one picture for ever, and is
    /// made of small letters and digits.
    pub parts: &'a [(String, Option<Vec<u8>>)],
}

/// An entry that was taken out. What is large of it waits in a folder aside until it comes back, or until [`Album::forget`].
#[derive(Clone, Debug, PartialEq)]
pub struct Removed {
    pub id: Id,
    pub entry: Entry,
    aside: PathBuf,
}

impl Removed {
    /// Whatever else is needed to bring it back can lie here, such as a copy of the saved file. Only this person can look into it.
    pub fn folder(&self) -> &Path {
        &self.aside
    }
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

    /// This is how somebody left it in the editor. `change` says what else is different now, such as the words that can still be read.
    /// It is written before the marks: if only one of the two works, no word may be left that a new mark hides.
    pub fn keep_marks(
        &mut self,
        id: &Id,
        new: &Changed,
        now: Time,
        change: impl FnOnce(&mut Entry),
    ) -> Result<(), String> {
        self.still_there(id)?;
        let pictures = self.disk.keep_pictures(id, new);
        pictures.map_err(|it| reason(&it))?;
        let bytes = self.disk.size_with(id, new);
        self.change(id, |entry| {
            change(entry);
            entry.original = Some(Kept { bytes, used: now });
        })?;
        self.disk.keep_marks(id, new).map_err(|it| reason(&it))
    }

    /// Whether it has a picture with this name beside its marks.
    pub fn has_part(&self, id: &Id, name: &str) -> bool {
        self.disk.has_part(id, name)
    }

    /// One of these pictures.
    pub fn part(&self, id: &Id, name: &str) -> Option<Vec<u8>> {
        self.disk.part(id, name)
    }

    pub fn has_original(&self, id: &Id) -> bool {
        self.disk.has_original(id)
    }

    /// To go on editing. Nothing if it was dropped, or if somebody deleted it. An error if it is there and cannot be read now.
    pub fn original(&self, id: &Id) -> Result<Option<Original>, String> {
        self.disk.original(id).map_err(|_| NOT_READ.into())
    }

    /// Only what was saved is left then, with nothing behind what is hidden in it. Not if that is the only picture that there is. Whoever
    /// calls this has looked whether the file shows the same.
    pub fn forget_original(&mut self, id: &Id) -> Result<(), String> {
        let at = self.still_there(id)?;
        if self.all[at].entry.file.is_none() {
            return Err(ONLY_ONE.into());
        }
        self.disk.drop_original(id).map_err(|it| reason(&it))?;
        self.change(id, |entry| {
            entry.original = None;
            entry.looks.clone_from(&entry.file_looks);
        })
    }

    /// How it looks now takes the place of the original, as if it had been taken like that. Nothing of the old one is left.
    pub fn replace_original(&mut self, id: &Id, new: &Original, now: Time) -> Result<(), String> {
        self.still_there(id)?;
        let bytes = self.disk.replace_original(id, new);
        let bytes = bytes.map_err(|it| reason(&it))?;
        self.change(id, |entry| entry.original = Some(Kept { bytes, used: now }))
    }

    /// How it looks now, in the size for a list. Nothing if there is none, and then somebody can make one again.
    pub fn small(&self, id: &Id) -> Option<Vec<u8>> {
        self.disk.small(id)
    }

    /// Instead of the old one. Without a new one, the old one goes: it may show what is hidden now.
    pub fn keep_small(&mut self, id: &Id, picture: Option<&[u8]>) -> Result<(), String> {
        self.still_there(id)?;
        let kept = self.disk.keep_small(id, picture);
        kept.map_err(|it| reason(&it))
    }

    /// Takes it out of the album, with its original. The saved file stays: that one goes to the trash of the system.
    pub fn remove(&mut self, id: &Id) -> Result<Removed, String> {
        let at = self.shelf(id).ok_or(NOT_THERE)?;
        let aside = self.disk.set_aside(id).map_err(|it| reason(&it))?;
        let shelf = self.all.remove(at);
        Ok(Removed {
            id: shelf.id,
            entry: shelf.entry,
            aside,
        })
    }

    /// As if it had never been gone. It gets another id if somebody took its own one meanwhile. If that does not work, it stays where it
    /// is, and can be tried again.
    pub fn put_back(&mut self, removed: &Removed) -> Result<Id, String> {
        if !removed.aside.is_dir() {
            return Err(TOO_LATE.into());
        }
        let failed = |it| reason(&it);
        let id = match self.disk.take(&removed.id) {
            true => removed.id.clone(),
            false => self.disk.new_id(removed.entry.taken).map_err(failed)?,
        };
        let back = self.disk.move_large(&id, &removed.aside, Way::Back);
        let written = back.and_then(|()| {
            let written = self.disk.write(&id, &removed.entry);
            written.inspect_err(|_| {
                let _ = self.disk.move_large(&id, &removed.aside, Way::Out);
            })
        });
        let seen = written.map_err(|why| {
            let _ = disk::gone(&self.disk.file(&id));
            failed(why)
        })?;
        let shelf = Shelf::new(id.clone(), removed.entry.clone(), seen);
        self.all.push(shelf);
        self.sort();
        Ok(id)
    }

    /// Nobody can bring it back after this, and nothing of it is left.
    pub fn forget(&self, removed: Removed) {
        let _ = std::fs::remove_dir_all(removed.aside); // or it is swept a day later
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
    /// Notes where it was saved, and what tells that file from others. `looks` is what the file shows, as in [`Entry::looks`]. Nothing if
    /// openctrl cannot open it again.
    pub fn saved_as(&mut self, file: PathBuf, looks: Option<String>) {
        (self.bytes, self.written) = disk::traits(&file).unwrap_or_default();
        self.file = Some(file);
        self.file_looks = looks;
    }

    /// Whether its file can stand for it. Not if something was changed after that: it may show what is hidden now.
    pub fn file_is_as_it_looks(&self) -> bool {
        let can_change = self.original.is_some() || self.recording.is_some();
        let is_known = self.looks.is_some() || !can_change;
        self.file.is_some() && is_known && self.looks == self.file_looks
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

/// Whoever holds the id of a picture can be too late: another openctrl may have deleted it.
pub const NOT_THERE: &str = "This picture is not in your pictures any more.";
/// Neither this step of deleting nor what belonged to it is there any more.
pub const TOO_LATE: &str = "It was deleted too long ago, so I cannot bring it back.\nSay “open the trash”. If you had saved it, its file can still \
                        be there.";
const NOT_READ: &str = "I cannot read this picture now. Another app may have it open, such as one that makes backups.\nSay it again in a \
                        moment.";
const ONLY_ONE: &str =
    "You never saved this picture, so its original is the only one.\nSay “save it” first.";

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
