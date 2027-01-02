//! What is large, apart from the entries, so that listing those stays quick:
//!
//! - `originals/ID/picture` is what was taken, and never changes, unless nothing of it should be left. `marks` beside it is what was
//!   put on it, and each `NAME.part` is a picture that the marks need. A part never changes either: another picture gets another name.
//! - `small/ID` is how the picture looks now, for a list of many.
//! - `deleted/NUMBER` holds all of this of one entry that was taken out, as long as it can come back. Nothing is copied for that, so
//!   it also works on a full disk.

use super::disk::{Disk, entries, gone, is_left_behind};
use super::{Changed, Id, Original};
use crate::private_file::{UNFINISHED, make_folder, rename, replace};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::SystemTime;

const ORIGINALS: &str = "originals";
const PICTURE: &str = "picture";
const MARKS: &str = "marks";
const PART: &str = "part";
const SMALL: &str = "small";
const DELETED: &str = "deleted";

impl Disk {
    fn original_of(&self, id: &Id) -> PathBuf {
        self.folder.join(ORIGINALS).join(&id.0)
    }

    fn small_of(&self, id: &Id) -> PathBuf {
        self.folder.join(SMALL).join(&id.0)
    }

    /// Nothing for a name that openctrl never gives. It stands in a file, and could lead elsewhere.
    fn part_of(&self, id: &Id, name: &str) -> Option<PathBuf> {
        let is_own = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
        let is_one = (1..=40).contains(&name.len()) && name.chars().all(is_own);
        is_one.then(|| self.original_of(id).join(name).with_extension(PART))
    }

    pub fn has_part(&self, id: &Id, name: &str) -> bool {
        self.part_of(id, name).is_some_and(|file| file.is_file())
    }

    pub fn part(&self, id: &Id, name: &str) -> Option<Vec<u8>> {
        fs::read(self.part_of(id, name)?).ok()
    }

    pub fn has_original(&self, id: &Id) -> bool {
        self.original_of(id).join(PICTURE).is_file()
    }

    /// Right after it was taken. Gives back how many bytes it needs.
    pub fn keep(&self, id: &Id, original: &Original) -> io::Result<u64> {
        let parts = original.parts.iter();
        let parts: Vec<_> = parts
            .map(|(name, bytes)| (name.clone(), Some(bytes.clone())))
            .collect();
        let new = Changed {
            picture: Some(&original.picture),
            marks: &original.marks,
            parts: &parts,
        };
        self.keep_pictures(id, &new)?;
        self.keep_marks(id, &new)?;
        self.size_of(id)
    }

    /// What the new marks will need. Until they are written, nobody knows of it, so the old ones stay whole whatever happens here.
    pub fn keep_pictures(&self, id: &Id, new: &Changed) -> io::Result<()> {
        if !self.has_original(id) {
            let picture = self.original_of(id).join(PICTURE);
            replace(&picture, new.picture.ok_or(io::ErrorKind::NotFound)?)?;
        }
        for (name, bytes) in new.parts {
            let file = self.part_of(id, name);
            let file = file.ok_or(io::ErrorKind::InvalidFilename)?;
            match bytes {
                _ if file.is_file() => {}
                Some(bytes) => replace(&file, bytes)?,
                None => return Err(io::ErrorKind::NotFound.into()),
            }
        }
        Ok(())
    }

    /// Everything of it at once is not possible, so what was taken goes first. Whatever ends this in the middle, no more of it can be
    /// seen than before. What cannot be deleted is an error here, because nobody would know of it.
    pub fn replace_original(&self, id: &Id, new: &Original) -> io::Result<u64> {
        let folder = self.original_of(id);
        replace(&folder.join(PICTURE), &new.picture)?;
        let mut stays = vec![folder.join(PICTURE), folder.join(MARKS)];
        for (name, bytes) in &new.parts {
            let file = self.part_of(id, name);
            let file = file.ok_or(io::ErrorKind::InvalidFilename)?;
            replace(&file, bytes)?;
            stays.push(file);
        }
        replace(&folder.join(MARKS), new.marks.as_bytes())?;
        for file in entries(&folder) {
            if !stays.contains(&file.path()) {
                gone(&file.path())?;
            }
        }
        self.size_of(id)
    }

    /// And then the pictures go that no mark needs any more.
    pub fn keep_marks(&self, id: &Id, new: &Changed) -> io::Result<()> {
        let folder = self.original_of(id);
        replace(&folder.join(MARKS), new.marks.as_bytes())?;
        for file in entries(&folder) {
            let path = file.path();
            let is_of = |ending: &str| path.extension().is_some_and(|it| it == ending);
            let is_needed = || {
                let name = path.file_stem();
                new.parts.iter().any(|it| Some(it.0.as_ref()) == name)
            };
            let was_lost = || is_of(UNFINISHED) && is_left_behind(&file, SystemTime::now());
            if is_of(PART) && !is_needed() || was_lost() {
                let _ = fs::remove_file(&path); // the next change tries it again
            }
        }
        Ok(())
    }

    fn size_of(&self, id: &Id) -> io::Result<u64> {
        let sizes = entries(&self.original_of(id)).map(|file| Ok(file.metadata()?.len()));
        sizes.sum()
    }

    /// What it will need with these.
    pub fn size_with(&self, id: &Id, new: &Changed) -> u64 {
        let of = |file: &Path| fs::metadata(file).map_or(0, |about| about.len());
        let parts = new.parts.iter().filter_map(|it| self.part_of(id, &it.0));
        let parts: u64 = parts.map(|file| of(&file)).sum();
        of(&self.original_of(id).join(PICTURE)) + parts + new.marks.len() as u64
    }

    /// Nothing if there is none. What is there and cannot be read now is an error: whoever took it for gone would use another picture,
    /// in which nothing is hidden.
    pub fn original(&self, id: &Id) -> io::Result<Option<Original>> {
        let folder = self.original_of(id);
        let Some(picture) = read(&folder.join(PICTURE))? else {
            return Ok(None);
        };
        let mut parts = Vec::new();
        for file in entries(&folder) {
            let path = file.path();
            let is_part = path.extension().is_some_and(|it| it == PART);
            let name = path.file_stem().filter(|_| is_part);
            if let Some(name) = name.and_then(|it| it.to_str())
                && let Some(bytes) = read(&path)?
            {
                parts.push((name.to_owned(), bytes));
            }
        }
        parts.sort_unstable_by(|one, other| one.0.cmp(&other.0));
        // Without its marks it is still the picture as it was taken. Damaged ones are for whoever understands them.
        let marks = read(&folder.join(MARKS))?.unwrap_or_default();
        Ok(Some(Original {
            picture,
            marks: String::from_utf8(marks).unwrap_or_default(),
            parts,
        }))
    }

    pub fn small(&self, id: &Id) -> Option<Vec<u8>> {
        fs::read(self.small_of(id)).ok()
    }

    pub fn keep_small(&self, id: &Id, picture: Option<&[u8]>) -> io::Result<()> {
        let file = self.small_of(id);
        match picture {
            Some(bytes) => replace(&file, bytes),
            None => gone(&file),
        }
    }

    /// All at once or not at all, so a file that another program has open cannot leave half of it.
    pub fn drop_original(&self, id: &Id) -> io::Result<()> {
        let original = self.original_of(id);
        if !original.exists() {
            return Ok(());
        }
        let aside = self.new_aside()?;
        let moved = rename(&original, &aside.join(ORIGINALS));
        let _ = fs::remove_dir_all(&aside); // or it is swept a day later
        moved
    }

    /// What is aside can come back until [`Disk::sweep`] finds it a day later.
    fn new_aside(&self) -> io::Result<PathBuf> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let deleted = self.folder.join(DELETED);
        make_folder(&deleted)?;
        loop {
            let number = COUNT.fetch_add(1, Ordering::Relaxed);
            let folder = deleted.join(format!("{}-{number}", std::process::id()));
            match fs::create_dir(&folder) {
                // An earlier openctrl had the same number.
                Err(why) if why.kind() == io::ErrorKind::AlreadyExists => {}
                made => return made.map(|()| folder),
            }
        }
    }

    /// Takes everything out that belongs to it, and says where it is now.
    pub fn set_aside(&self, id: &Id) -> io::Result<PathBuf> {
        let aside = self.new_aside()?;
        let out = || {
            self.move_large(id, &aside, Way::Out)?;
            gone(&self.file(id)).inspect_err(|_| drop(self.move_large(id, &aside, Way::Back)))
        };
        out().inspect_err(|_| drop(fs::remove_dir(&aside)))?;
        Ok(aside)
    }

    /// Both or none.
    pub fn move_large(&self, id: &Id, aside: &Path, way: Way) -> io::Result<()> {
        let pairs = [
            (self.original_of(id), aside.join(ORIGINALS)),
            (self.small_of(id), aside.join(SMALL)),
        ];
        let pairs = pairs.map(|(here, there)| match way {
            Way::Out => (here, there),
            Way::Back => (there, here),
        });
        let mut done: Vec<&(PathBuf, PathBuf)> = Vec::new();
        for pair in &pairs {
            let (from, to) = pair;
            if !from.exists() {
                continue;
            }
            let moved = make_folder(to.parent().unwrap_or(&self.folder));
            if let Err(why) = moved.and_then(|()| rename(from, to)) {
                for (from, to) in done {
                    let _ = rename(to, from);
                }
                return Err(why);
            }
            done.push(pair);
        }
        Ok(())
    }

    /// After something went wrong in the middle of adding it.
    pub fn forget(&self, id: &Id) {
        let _ = fs::remove_dir_all(self.original_of(id));
        let _ = gone(&self.small_of(id));
        let _ = gone(&self.file(id));
    }

    pub(super) fn sweep_large(&self, now: SystemTime) {
        let delete = |path: &Path| match path.is_dir() {
            true => fs::remove_dir_all(path),
            false => fs::remove_file(path),
        };
        for folder in [ORIGINALS, SMALL, DELETED] {
            for file in entries(&self.folder.join(folder)) {
                let path = file.path();
                let is_unfinished = path.extension().is_some_and(|it| it == UNFINISHED);
                let id = path.file_name().and_then(|name| Id::read(name.to_str()?));
                let has_no_entry = id.is_some_and(|id| !self.has(&id));
                if (is_unfinished || has_no_entry) && is_left_behind(&file, now) {
                    let _ = delete(&path);
                }
            }
        }
    }
}

fn read(file: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(file) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(None),
        read => read.map(Some),
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Way {
    Out,
    Back,
}
