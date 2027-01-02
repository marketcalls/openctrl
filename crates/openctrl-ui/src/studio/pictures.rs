//! The app's side of pictures: everything that touches the disk, the clipboard, the printer or the screen.
//!
//! Its real one is `Store` in `crates/openctrl/src/pictures.rs`, which the engine uses, too. Tests have one in `tests/fake.rs`.
//!
//! Every function may block, for a moment or for longer, so it is plain code without any waiting for others. Nobody calls it on
//! the UI thread: [`Studio::ask`](super::Studio::ask) runs it in the background and also catches a fault in it. Two can be called
//! at the same time. An error is a whole sentence for the person: what is wrong, and then what they can do.

use openctrl_core::album::{Id, Kind, Search, Time};
use openctrl_core::editor::{Area, Format};
use openctrl_core::screen::Signal;
use openctrl_core::taking::{Shown, Taken};
use openctrl_picture::{About, Letters, Neighbor, Painter, Pixmap, Sheet};
use std::fmt;
use std::path::Path;
use std::sync::Arc;

/// Goes well with a line for the person, such as "Saved as “Our cabin” in Screenshots".
pub type Told = Result<String, String>;

/// Nobody may replace them.
pub const NEWER_STYLES: &str = "A newer openctrl wrote your own styles, and this one does not understand them.\nSay “update openctrl”, \
                                and keep this one then.";

/// A picture as it looks in the end, with all its marks and in the size of the file. What is hidden in it is in here in no form, so
/// only this leaves openctrl. Shared, because it is large.
#[derive(Clone)]
pub struct Finished {
    pub picture: Arc<Pixmap>,
    /// Pixels for one point.
    pub scale: f32,
    /// Where it comes from, which also gives a file its name.
    pub about: Arc<About>,
    /// Nobody reads there, because a blur can let words through.
    pub hidden: Vec<Area>,
}

impl Finished {
    /// `picture` is what was drawn from the sheet.
    pub fn of(sheet: &Sheet, picture: Arc<Pixmap>) -> Finished {
        Finished {
            picture,
            scale: sheet.scale,
            about: sheet.about.clone(),
            hidden: sheet.hidden_places(),
        }
    }
}

impl fmt::Debug for Finished {
    /// What was on the screen belongs into no log.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (width, height) = (self.picture.width(), self.picture.height());
        write!(f, "Finished({width} x {height}, scale {})", self.scale)
    }
}

/// How the person leaves a picture: all that is needed to go on with it, and how it looks for everybody else.
#[derive(Clone)]
pub struct Left {
    pub sheet: Sheet,
    pub finished: Finished,
}

impl Left {
    /// Draws it, so this is for the background. `own` brings a picture of the person by its name, such as [`Pictures::own_picture`].
    /// A sheet only has the names of those that are symbols on it.
    pub fn drawn(
        sheet: Sheet,
        letters: &Letters,
        own: impl Fn(&str) -> Option<Arc<Pixmap>>,
    ) -> Left {
        let mut painter = Painter::new(letters.clone());
        for name in sheet.own_symbols() {
            if let Some(picture) = own(name) {
                painter.keep_symbol(name, picture);
            }
        }
        let finished = Finished::of(&sheet, Arc::new(painter.draw(&sheet, 1.0)));
        Left { sheet, finished }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveAs {
    /// Otherwise its name tells the app and the time.
    pub name: Option<String>,
    /// A PNG if nobody said so.
    pub format: Option<Format>,
}

/// What the library shows of one picture or video.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: Id,
    pub kind: Kind,
    /// The name of its file, or of the window that it shows.
    pub name: String,
    pub app: String,
    pub taken: Time,
    pub own_words: Vec<String>,
    /// Of a video.
    pub seconds: f32,
    /// Whether the person has saved it as a file. That file may be gone by now: `finished` and `show_in_folder` say so.
    pub is_saved: bool,
    /// Whether its marks can still be changed. Otherwise the editor opens what was saved.
    pub has_marks: bool,
}

/// Something that was deleted in one go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deletion {
    /// For [`Pictures::bring_back`]. Others delete as well, so the last one is not always that of whoever asks.
    pub number: u64,
    pub told: String,
}

/// What came of bringing it back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Back {
    pub told: Told,
    /// Some of it is still missing and can come back later. Otherwise this deletion is over, also if it was too long ago.
    pub is_left: bool,
}

/// How many there are, for the list at the side.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub pictures: usize,
    pub videos: usize,
    pub moving: usize,
    /// The most first, also of the own words.
    pub apps: Vec<(String, usize)>,
    pub own_words: Vec<(String, usize)>,
}

pub trait Pictures: Send + Sync {
    /// The displays and the windows on them, to choose an area.
    fn shown(&self) -> Result<Shown, String>;

    /// By the clock of the person.
    fn now(&self) -> Time;

    /// Puts it into the library right after it was taken, with its original, whatever becomes of it later.
    fn keep(&self, taken: &Taken) -> Result<Id, String>;

    /// The same for a screenshot, which is a file already. Nobody can change anything on it but the file itself.
    fn keep_saved(&self, file: &Path, taken: Time) -> Result<Id, String>;

    /// To go on with it, with all its marks.
    fn open(&self, id: &Id) -> Result<Sheet, String>;

    /// As it was taken, without any mark, for [`Editor::know_original`](openctrl_picture::Editor::know_original). Call it after
    /// [`Pictures::open`]: if nobody cropped the picture, both share their pixels. Nothing if only the saved file is left, because
    /// then that is all there is.
    fn original(&self, id: &Id) -> Result<Option<Sheet>, String>;

    /// From now on, nothing is left of what is hidden in these pictures, and their marks stay for good. They look as before. Nobody can
    /// take it back.
    fn forget_original(&self, ids: &[Id]) -> Told;

    /// A file of the person that is not in the library. It can be anything, also something that is no picture or a huge one.
    fn open_file(&self, file: &Path) -> Result<Sheet, String>;

    /// To put it beside another one, with the words that the system reads in it now. So what is hidden in it has none either.
    fn neighbor(&self, picture: &Finished) -> Neighbor;

    /// The same for a file of the person that is not in the library.
    fn neighbor_from_file(&self, file: &Path) -> Result<Neighbor, String>;

    /// This is how it is now. Called when the editor closes, when the person saves, and after a pause while they work.
    fn leave(&self, id: &Id, left: &Left) -> Result<(), String>;

    /// The fonts of this computer. Takes a second, and needs much memory, so the studio asks once and lets go of them later.
    fn letters(&self) -> Letters;

    /// What the person has done so far with a file of their own, which [`Pictures::save`] only gets when they are done. It takes the
    /// place of the one before with this number, and survives a crash.
    fn keep_draft(&self, number: u64, picture: &Finished) -> Result<(), String>;

    /// It was saved, or nothing of it is worth saving.
    fn let_draft_go(&self, number: u64);

    /// Saves those that an openctrl before this one has left behind, as [`Pictures::save`] would have. Nothing if there is none, which
    /// is nearly always.
    fn save_drafts(&self) -> Option<Told>;

    /// As the editor writes and reads them. Empty if there are none.
    fn own_styles(&self) -> Result<String, String>;

    /// In the place of those before. Damaged ones are put aside first, and what comes back says where. Those that a newer openctrl wrote
    /// stay, and then it is an error.
    fn keep_own_styles(&self, text: &str) -> Result<Option<String>, String>;

    /// The names of the pictures that the person keeps for symbols and watermarks.
    fn own_pictures(&self) -> Vec<String>;

    fn own_picture(&self, name: &str) -> Option<Arc<Pixmap>>;

    /// A copy of this file is one of them from now on. Gives its name.
    fn add_own_picture(&self, file: &Path) -> Result<String, String>;

    /// Onto the clipboard, for good.
    fn copy(&self, picture: &Finished) -> Told;

    fn copy_words(&self, words: &str) -> Told;

    /// Where the system puts its own screenshots. The library knows then where the picture with this id is.
    fn save(&self, id: Option<&Id>, picture: &Finished, how: &SaveAs) -> Told;

    /// Opens no window. Ends early if `signal` says so.
    fn print(&self, picture: &Finished, signal: &Signal) -> Told;

    /// Those in the library that fit, the newest first. [`Search::default`] finds all of them.
    fn search(&self, search: &Search) -> Result<Vec<Card>, String>;

    /// Of the whole library.
    fn counts(&self) -> Result<Counts, String>;

    /// Why it does not find words that are written in a picture, if this computer cannot read them. Nothing if it can.
    fn cannot_read(&self) -> Option<String>;

    /// As it was left, 400 pixels wide or 224 high at most. Nothing if there is none.
    fn small(&self, id: &Id) -> Option<Arc<Pixmap>>;

    /// Whether it was saved and its file is not there any more. Looks at the disk, so ask only for those that are shown.
    fn is_gone(&self, id: &Id) -> bool;

    /// Those that can be read in it, as it was left. Never what a mark hides.
    fn words(&self, id: &Id) -> Result<String, String>;

    /// To copy, print or insert it without opening it. Something may have been hidden in it a moment ago, and this does not know that. So
    /// a part of the studio asks through `AsLeft`, and everybody else with [`Pictures::as_left`].
    fn finished(&self, id: &Id) -> Result<Finished, String>;

    /// The editor has changed these, and the library does not have that yet. All others are as somebody has left them.
    fn are_behind(&self, ids: Vec<Id>);

    /// As [`Pictures::finished`], for whoever does not know the editor, such as the engine for a slide. Waits for what was done with it
    /// last, and gives nothing out without that.
    fn as_left(&self, id: &Id) -> Result<Finished, String>;

    fn add_words(&self, ids: &[Id], words: &[String]) -> Told;

    fn take_words_off(&self, ids: &[Id], words: &[String]) -> Told;

    /// Out of the library, and the file goes into the trash of the system.
    fn delete(&self, ids: &[Id]) -> Result<Deletion, String>;

    /// What went with this number, with its files, and nothing else.
    fn bring_back(&self, number: u64) -> Back;

    /// Shows its file where the system shows files.
    fn show_in_folder(&self, id: &Id) -> Told;

    /// No window for pictures is open any more. A good moment to let go of memory, and to tidy up.
    fn rests(&self);

    /// openctrl is about to end, so there is next to no time. What was lent to the clipboard goes back.
    fn ends(&self);
}
