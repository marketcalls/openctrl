//! What the library needs of the computer around it. A test has one of its own, so that it never touches the clipboard, the trash or the
//! printer of whoever runs it.

use openctrl_core::album::{SavedFile, Time, Whereabouts};
use openctrl_core::folder::Folder;
use openctrl_core::screen::{Picture, Signal, Trouble, Word};
use openctrl_core::taking::Shown;
use openctrl_desktop::keep::{self, NotTrashed, Saved, Trashed, Where};
use openctrl_desktop::{film, taking};
use std::path::Path;
use std::thread;

pub trait Desk: Send + Sync {
    /// By the clock of the person.
    fn now(&self) -> Time;

    /// The bytes of a PNG.
    fn copy(&self, png: &[u8]) -> Result<(), Trouble>;

    fn copy_words(&self, words: &str) -> Result<(), Trouble>;

    /// Where the system puts its own screenshots. Never in the place of another file.
    fn save(&self, bytes: &[u8], name: &str, ending: &str) -> Result<Saved, Trouble>;

    fn print(&self, png: &[u8], title: &str, signal: &Signal) -> Result<String, Trouble>;

    /// See [`keep::to_trash`].
    fn to_trash(&self, file: &Path, beside: &Path) -> Result<Trashed, NotTrashed>;

    /// Where the file of a picture is now. This can take for ever, see `disks`.
    fn look(&self, saved: &SavedFile) -> Whereabouts {
        saved.look()
    }

    /// The whole folder of a recording, see [`film::to_trash`].
    fn recording_to_trash(&self, folder: &Path) -> Result<(), film::Trouble>;

    fn show_in_folder(&self, file: &Path) -> Result<(), Trouble>;

    /// What could be taken from the screen now. Without a picture of it.
    fn shown(&self) -> Result<Shown, Trouble>;

    /// What the system recognizes in a part of a picture, line by line.
    fn words(&self, picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble>;

    /// Why it recognizes nothing at all on this computer.
    fn cannot_read(&self) -> Option<&'static str>;

    /// What was lent to the clipboard.
    fn give_back_now(&self);

    /// For what nobody waits for.
    fn aside(&self, work: Box<dyn FnOnce() + Send>);
}

/// The real one.
pub struct System;

impl Desk for System {
    fn now(&self) -> Time {
        keep::now()
    }

    fn copy(&self, png: &[u8]) -> Result<(), Trouble> {
        keep::copy_picture(png)
    }

    fn copy_words(&self, words: &str) -> Result<(), Trouble> {
        keep::copy_words(words)
    }

    fn save(&self, bytes: &[u8], name: &str, ending: &str) -> Result<Saved, Trouble> {
        in_first(
            &[Where::Screenshots, Where::Folder(Folder::Pictures)],
            |place| keep::save(bytes, name, ending, place, false),
        )
    }

    fn print(&self, png: &[u8], title: &str, signal: &Signal) -> Result<String, Trouble> {
        keep::print(png, title, signal)
    }

    fn to_trash(&self, file: &Path, beside: &Path) -> Result<Trashed, NotTrashed> {
        keep::to_trash(file, beside)
    }

    fn recording_to_trash(&self, folder: &Path) -> Result<(), film::Trouble> {
        film::to_trash(folder).map(drop)
    }

    fn show_in_folder(&self, file: &Path) -> Result<(), Trouble> {
        keep::show_in_folder(file)
    }

    fn shown(&self) -> Result<Shown, Trouble> {
        taking::shown()
    }

    fn words(&self, picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        taking::words(picture)
    }

    fn cannot_read(&self) -> Option<&'static str> {
        taking::cannot_read()
    }

    fn give_back_now(&self) {
        keep::give_back_now();
    }

    fn aside(&self, work: Box<dyn FnOnce() + Send>) {
        // If the system has no thread left, it happens the next time.
        let _ = thread::Builder::new().spawn(work);
    }
}

/// The folder for screenshots can be on a disk that is not connected, or closed to openctrl. Then it goes to the next place, and the
/// person hears where it is. If nobody takes it, they hear what is wrong with the first one.
pub fn in_first(
    places: &[Where],
    mut save: impl FnMut(&Where) -> Result<Saved, Trouble>,
) -> Result<Saved, Trouble> {
    let mut first = None;
    for place in places {
        match (save(place), &first) {
            (Ok(saved), None) => return Ok(saved),
            (Ok(mut saved), Some(_)) => {
                saved.told += "\nThe folder for screenshots did not take it.";
                return Ok(saved);
            }
            (Err(why), None) => first = Some(why),
            (Err(_), Some(_)) => {}
        }
    }
    Err(first.unwrap_or(Trouble::NoAnswer))
}
