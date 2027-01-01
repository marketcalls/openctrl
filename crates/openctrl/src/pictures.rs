//! The pictures of the person: the library in the folder of openctrl, and everything that they do with one outside of the editor,
//! such as the clipboard, files and the printer.
//!
//! So far only the clock, the displays and the letters are real. For the rest the person hears that it does not work yet.
//!
//! What this part may rely on:
//!
//! - The windows call it only in the background, and the engine on the thread of its task. So it may block, but two can call at the
//!   same time.
//! - `openctrl_core::album` says what the library knows and how it finds something, and `openctrl_core::private_file` writes a file that
//!   nobody else on the computer can read. The pictures of the person are private, so each goes that way.
//! - `openctrl_desktop::keep` has the clipboard, the files, the trash and the printer, and `openctrl_picture::file` reads and writes
//!   the formats.
//! - `Sheet::of` makes a sheet of what was taken, and [`Left::of`] draws one that nobody has opened.
//! - [`RealTools`](crate::tools::RealTools) makes the one [`Store`] of the app. Making it is free: nothing is read before somebody
//!   asks for it.
//!
//! What the others rely on:
//!
//! - After [`Pictures::keep`] the picture survives everything, also a crash.
//! - What a mark hides is in no file, no small picture and no words of the library any more, as soon as [`Pictures::leave`] is back. Only the
//!   original still has it, so that the mark can be taken off, and that one never leaves the folder.
//! - Errors, also those of `openctrl_desktop` through [`ending::in_words`], are whole sentences that say what the person can do. They can come from a file of anybody, so none of them names more
//!   than its name.

mod saved;
#[cfg(test)]
mod tests;

use crate::ending;
use openctrl_core::album::{Album, Id, Search, Time};
use openctrl_core::screen::Signal;
use openctrl_core::taking::{Shown, Taken};
use openctrl_desktop::{keep, taking};
use openctrl_picture::{Letters, Pixmap, Sheet};
use openctrl_ui::{Card, Counts, Finished, Left, Pictures, SaveAs, Told};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Store {
    /// Of the app. The library has one of its own in it.
    folder: PathBuf,
}

impl Store {
    pub fn new(folder: &Path) -> Store {
        Store {
            folder: folder.into(),
        }
    }
}

const NOT_YET: &str = "This does not work yet. Say “take a screenshot” to save one.";

fn not_yet<T>() -> Result<T, String> {
    Err(NOT_YET.into())
}

impl Pictures for Store {
    fn shown(&self) -> Result<Shown, String> {
        taking::shown().map_err(ending::in_words)
    }

    fn now(&self) -> Time {
        keep::now()
    }

    fn keep(&self, _: &Taken) -> Result<Id, String> {
        not_yet()
    }

    fn keep_saved(&self, file: &Path, taken: Time) -> Result<Id, String> {
        saved::add(&mut Album::open(&self.folder.join("pictures")), file, taken)
    }

    fn open(&self, _: &Id) -> Result<Sheet, String> {
        not_yet()
    }

    fn open_file(&self, _: &Path) -> Result<Sheet, String> {
        not_yet()
    }

    fn leave(&self, _: &Id, _: &Left) -> Result<(), String> {
        not_yet()
    }

    fn letters(&self) -> Letters {
        Letters::new()
    }

    fn own_styles(&self) -> Result<String, String> {
        Ok(String::new())
    }

    fn keep_own_styles(&self, _: &str) -> Result<(), String> {
        not_yet()
    }

    fn own_pictures(&self) -> Vec<String> {
        Vec::new()
    }

    fn own_picture(&self, _: &str) -> Option<Arc<Pixmap>> {
        None
    }

    fn add_own_picture(&self, _: &Path) -> Result<String, String> {
        not_yet()
    }

    fn copy(&self, _: &Finished) -> Told {
        not_yet()
    }

    fn copy_words(&self, _: &str) -> Told {
        not_yet()
    }

    fn save(&self, _: Option<&Id>, _: &Finished, _: &SaveAs) -> Told {
        not_yet()
    }

    fn print(&self, _: &Finished, _: &Signal) -> Told {
        not_yet()
    }

    fn search(&self, _: &Search) -> Result<Vec<Card>, String> {
        not_yet()
    }

    fn counts(&self) -> Result<Counts, String> {
        not_yet()
    }

    fn cannot_read(&self) -> Option<String> {
        None
    }

    fn small(&self, _: &Id) -> Option<Arc<Pixmap>> {
        None
    }

    fn finished(&self, _: &Id) -> Result<Finished, String> {
        not_yet()
    }

    fn add_words(&self, _: &[Id], _: &[String]) -> Told {
        not_yet()
    }

    fn take_words_off(&self, _: &[Id], _: &[String]) -> Told {
        not_yet()
    }

    fn delete(&self, _: &[Id]) -> Told {
        not_yet()
    }

    fn bring_back(&self) -> Told {
        not_yet()
    }

    fn show_in_folder(&self, _: &Id) -> Told {
        not_yet()
    }

    fn rests(&self) {}

    /// The clipboard of the person may still be lent out, and nobody gives it back once openctrl has ended.
    fn ends(&self) {
        keep::give_back_now();
    }
}
