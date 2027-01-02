//! What somebody does with a file of their own, as it looks right now. The library does not hold such a picture, and it becomes a new
//! file only when it is closed. If openctrl or the computer breaks before, the next start makes that file out of what lies here.
//!
//! Only finished pictures come here, so nothing is in them that was hidden by then. Each has a folder of its own, so that its file can
//! have the name that the saved one gets.

use super::{files, locked};
use crate::ending;
use openctrl_core::private_file::{make_folder, replace};
use openctrl_core::screen::Trouble;
use openctrl_desktop::keep::Saved;
use openctrl_picture::file;
use openctrl_ui::{Finished, Told};
use std::collections::HashMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FOLDER: &str = "drafts";
const PNG: &str = "png";
/// More at once are a mistake.
const MOST: usize = 1_000;

const NOT_KEPT: &str = "I cannot put aside what you do with this picture, so it would be lost if openctrl breaks.\nSay “save it”.";

pub struct Drafts {
    folder: PathBuf,
    /// Those of this openctrl, each by the number that the editor gave it.
    own: Mutex<HashMap<u64, PathBuf>>,
}

impl Drafts {
    pub fn new(folder: &Path) -> Drafts {
        Drafts {
            folder: folder.join(FOLDER),
            own: Mutex::default(),
        }
    }

    /// In the place of the one before with this number.
    pub fn keep(&self, number: u64, picture: &Finished) -> Result<(), String> {
        let bytes = file::quick_png(&picture.picture, picture.scale).ok_or(NOT_KEPT)?;
        let name = file::name(&files::usual_name(&picture.about));
        let name = name.unwrap_or_else(|| "Picture".into());
        let place = self.place(number).map_err(|_| NOT_KEPT)?;
        let file = place.join(format!("{name}.{PNG}"));
        replace(&file, &bytes).map_err(|_| NOT_KEPT.into())
    }

    fn place(&self, number: u64) -> io::Result<PathBuf> {
        let mut own = locked(&self.own);
        if let Some(place) = own.get(&number) {
            return Ok(place.clone());
        }
        make_folder(&self.folder)?;
        for free in 1..=MOST {
            let place = self.folder.join(free.to_string());
            match fs::create_dir(&place) {
                // One from before, which nobody has saved yet.
                Err(why) if why.kind() == ErrorKind::AlreadyExists => {}
                Err(why) => return Err(why),
                Ok(()) => {
                    own.insert(number, place.clone());
                    return Ok(place);
                }
            }
        }
        Err(ErrorKind::AlreadyExists.into())
    }

    /// Nobody needs it any more.
    pub fn let_go(&self, number: u64) {
        if let Some(place) = locked(&self.own).remove(&number) {
            let _ = fs::remove_dir_all(place); // otherwise the next start makes a file of it
        }
    }

    /// Makes a file of each that an earlier openctrl left behind. Nothing if there is none. What cannot be saved now stays for the next
    /// start.
    pub fn save_all(
        &self,
        save: impl Fn(&[u8], &str, &str) -> Result<Saved, Trouble>,
    ) -> Option<Told> {
        let (mut saved, mut why) = (Vec::new(), None);
        for place in self.left_behind() {
            for (name, bytes) in pictures(&place) {
                match save(&bytes, &name, PNG) {
                    Ok(it) => {
                        saved.push(it.told);
                        let _ = fs::remove_dir_all(&place);
                    }
                    Err(trouble) => why = Some(ending::in_words(trouble)),
                }
            }
        }
        let ended = "openctrl ended while you worked on it, so the last moments may be missing.";
        match (saved.is_empty(), why) {
            (false, _) => Some(Ok(format!("{}\n{ended}", saved.join("\n")))),
            (true, Some(why)) => Some(Err(why)),
            (true, None) => None,
        }
    }

    fn left_behind(&self) -> Vec<PathBuf> {
        let own: Vec<_> = locked(&self.own).values().cloned().collect();
        let all = fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let all = all.map(|it| it.path()).filter(|it| !own.contains(it));
        let mut all: Vec<_> = all.collect();
        all.sort();
        all
    }
}

/// The name and the bytes of what is in there. Only one, unless somebody else put something there.
fn pictures(place: &Path) -> impl Iterator<Item = (String, Vec<u8>)> + use<> {
    let files = fs::read_dir(place).into_iter().flatten().flatten();
    files.filter_map(|it| {
        let path = it.path();
        let is_one = path.extension().is_some_and(|ending| ending == PNG);
        let name = path.file_stem().filter(|_| is_one)?.to_str()?.to_owned();
        Some((name, fs::read(&path).ok()?))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pictures::tests::desk::{Room, finished, names};
    use openctrl_picture::Pixmap;
    use std::cell::RefCell;
    use std::sync::Arc;

    #[test]
    fn a_draft_stays_until_it_is_saved() {
        let room = Room::new("drafts");
        let picture = finished(&Arc::new(Pixmap::new(6, 4).unwrap()));
        let before = Drafts::new(&room.folder);
        for number in [1, 2, 1, 3] {
            before.keep(number, &picture).unwrap();
        }
        before.let_go(3);
        let all = || names(&room.folder.join(FOLDER));
        assert_eq!(all(), ["1", "2"], "each once");

        let drafts = Drafts::new(&room.folder);
        let full = |_: &[u8], _: &str, _: &str| Err(Trouble::Failed("The disk is full.".into()));
        assert!(drafts.save_all(full).unwrap().is_err());
        assert_eq!(all(), ["1", "2"], "for the next start");
        // One that somebody works on now is not done yet, and takes the place of none from before.
        drafts.keep(1, &picture).unwrap();
        let saved = RefCell::new(Vec::new());
        let save = |bytes: &[u8], name: &str, ending: &str| {
            assert!(file::read(bytes).is_some());
            saved.borrow_mut().push(format!("{name}.{ending}"));
            Ok(Saved {
                file: PathBuf::new(),
                told: "Saved".into(),
            })
        };
        let told = drafts.save_all(save).unwrap().unwrap();
        assert!(told.starts_with("Saved\nSaved\nopenctrl ended"), "{told}");
        assert_eq!(saved.borrow().len(), 2);
        assert_eq!(all(), ["3"]);
        assert!(drafts.save_all(save).is_none());
    }
}
