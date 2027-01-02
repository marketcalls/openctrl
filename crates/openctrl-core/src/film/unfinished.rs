//! What was not finished when openctrl ended. As long as a file is made of a recording, a note lies beside the recording that says
//! where its half is. Nobody could ever find that one: its name begins with a dot, it lies in a folder of the person, and it can have
//! many gigabytes.
//!
//! Whoever makes the file holds the note closed for everybody else, and the system lets go of it also after a crash. So a second
//! openctrl never takes a half away that somebody still writes.

use super::Recording;
use crate::private_file::remove_file;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const FIRST: &str = "saving-";
const LAST: &str = ".json";

/// A file that was being made when openctrl or the computer ended. There is nothing left of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unfinished {
    /// The folder of the recording. Everything in it is as it was.
    pub recording: PathBuf,
    /// As the person wanted to call the file.
    pub name: String,
}

#[derive(Serialize, Deserialize)]
struct Note {
    half: PathBuf,
    name: String,
}

/// Somebody makes a file of the recording until this is dropped. Then the note goes.
#[derive(Debug)]
pub struct Making {
    note: PathBuf,
    /// Nothing once it is let go.
    file: Option<File>,
    stays: bool,
}

impl Making {
    /// openctrl ends before the file is finished, so the next start has to hear of it.
    pub fn stays(mut self) {
        self.stays = true;
    }
}

impl Drop for Making {
    fn drop(&mut self) {
        self.file = None;
        if !self.stays {
            let _ = remove_file(&self.note); // the next start does it
        }
    }
}

impl Recording {
    /// Writes down where the half of a new file lies. `name` is how the person wants to call it.
    pub fn begin_file(&self, half: &Path, name: &str) -> io::Result<Making> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let note = format!("{FIRST}{}-{number}{LAST}", std::process::id());
        let note = self.folder().join(note);
        let text = Note {
            half: half.into(),
            name: name.into(),
        };
        let text = serde_json::to_vec(&text).map_err(io::Error::other)?;
        let mut file = File::create(&note)?;
        // Nobody else knows it yet, so nobody has to wait for anybody.
        let written = file.try_lock().map_err(io::Error::from);
        let written = written.and_then(|()| file.write_all(&text));
        let making = Making {
            note,
            file: Some(file),
            stays: false,
        };
        written.map(|()| making)
    }

    /// Everything that was not finished when openctrl ended the last time, in all recordings of this folder. `take_away` deletes a half
    /// file. Each is said only once, and again the next time if its half could not be deleted.
    pub fn unfinished(
        among: &Path,
        take_away: impl Fn(&Path) -> io::Result<()>,
    ) -> Vec<Unfinished> {
        let mut all = Vec::new();
        for recording in folders(among).filter(|it| Recording::is_one(it)) {
            for note in files(&recording).filter(|it| is_note(it)) {
                let Some(what) = left_alone(&note) else {
                    continue;
                };
                // Half a note: then there was no file yet.
                let Ok(what) = serde_json::from_slice::<Note>(&what) else {
                    let _ = remove_file(&note);
                    continue;
                };
                if take_away(&what.half).is_ok() {
                    let _ = remove_file(&note); // then it is said twice
                }
                all.push(Unfinished {
                    recording: recording.clone(),
                    name: what.name,
                });
            }
        }
        all
    }
}

/// What is in the note, if nobody makes this file any more.
fn left_alone(note: &Path) -> Option<Vec<u8>> {
    let mut file = File::open(note).ok()?;
    file.try_lock().ok()?;
    // By this one, because Windows lets nobody else read it now.
    let mut text = Vec::new();
    file.read_to_end(&mut text).ok()?;
    Some(text)
}

fn is_note(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    name.starts_with(FIRST) && name.ends_with(LAST)
}

fn folders(among: &Path) -> impl Iterator<Item = PathBuf> {
    files(among).filter(|it| it.is_dir())
}

fn files(folder: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let all = fs::read_dir(folder).into_iter().flatten().flatten();
    all.map(|it| it.path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::Recorded;
    use crate::film::folder::tests::Place;
    use std::cell::RefCell;

    fn recording(place: &Place) -> Recording {
        let recorded = Recorded {
            began: [2027, 1, 2, 9, 5, 7],
            ..Recorded::default()
        };
        Recording::create(&place.0, recorded).unwrap()
    }

    /// As a crash leaves it: the note is there, and nobody holds it.
    fn crashed(recording: &Recording, half: &Path, name: &str) {
        recording.begin_file(half, name).unwrap().stays();
    }

    #[test]
    fn what_a_crash_left_is_taken_away_and_told_once() {
        let place = Place::new();
        let recording = recording(&place);
        let half = place.0.join(".half");
        fs::write(&half, "pictures").unwrap();
        crashed(&recording, &half, "My \u{201c}trip\u{201d}");
        let told = Recording::unfinished(&place.0, |half| fs::remove_file(half));
        let wanted = Unfinished {
            recording: recording.folder().into(),
            name: "My \u{201c}trip\u{201d}".into(),
        };
        assert_eq!(told, [wanted]);
        assert!(!half.exists());
        let nothing = |_: &Path| panic!("there is no half any more");
        assert!(Recording::unfinished(&place.0, nothing).is_empty());
    }

    #[test]
    fn what_somebody_still_makes_is_left_alone() {
        let place = Place::new();
        let recording = recording(&place);
        let nothing = |_: &Path| panic!("somebody writes it");
        let making = recording.begin_file(&place.0.join(".half"), "a").unwrap();
        let other = recording.begin_file(&place.0.join(".half"), "b").unwrap();
        assert!(Recording::unfinished(&place.0, nothing).is_empty());
        drop((making, other));
        assert!(!files(recording.folder()).any(|it| is_note(&it)));
        assert!(Recording::unfinished(&place.0, nothing).is_empty());
    }

    /// The disk may be a stick that is not connected now, or another program looks into the file.
    #[test]
    fn a_half_that_cannot_be_deleted_is_tried_again() {
        let place = Place::new();
        let recording = recording(&place);
        crashed(&recording, Path::new("half"), "a");
        let tried = RefCell::new(0);
        let fails = |_: &Path| {
            *tried.borrow_mut() += 1;
            Err(io::ErrorKind::PermissionDenied.into())
        };
        for _ in 0..2 {
            assert_eq!(Recording::unfinished(&place.0, fails).len(), 1);
        }
        assert_eq!(tried.into_inner(), 2);
        assert_eq!(Recording::unfinished(&place.0, |_| Ok(())).len(), 1);
    }

    #[test]
    fn whatever_else_lies_there_is_no_note() {
        let place = Place::new();
        let recording = recording(&place);
        let damaged = recording.folder().join("saving-1-2.json");
        fs::write(&damaged, "{ \"half\": \"/a").unwrap();
        fs::write(place.0.join("saving-1-2.json"), "mine").unwrap();
        fs::create_dir(place.0.join("Holidays")).unwrap();
        fs::write(place.0.join("Holidays").join("saving-1-2.json"), "mine").unwrap();
        let nothing = |_: &Path| panic!("nobody knows where it is");
        assert!(Recording::unfinished(&place.0, nothing).is_empty());
        assert!(!damaged.exists());
        assert!(place.0.join("Holidays").join("saving-1-2.json").exists());
        assert!(place.0.join("saving-1-2.json").exists());
    }
}
