//! Presentations that openctrl makes: what stands on their slides, how much fits, and how they change. Here is only plain content, and
//! the numbers of the look. Who writes the file, and which app shows it, is the work of a [`Presenter`].

mod back;
mod change;
mod closing;
pub mod look;
pub(crate) mod saved;
mod slide;
mod taken;
#[cfg(test)]
mod tests;

use crate::folder::Folder;
use crate::privacy::Private;
use crate::screen::{Running, Signal, Trouble};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

pub use back::{comes_back, goes_back, surely_goes_back};
pub use change::Change;
pub(crate) use closing::{Apps, is_title_of};
pub use closing::{Closed, close, may_come_up};
pub use look::Look;
pub use saved::{where_it_is, without_ending};
pub use slide::{
    COLUMNS, Column, Field, LONGEST_CELL, LONGEST_LINE, LONGEST_NOTES, LONGEST_NUMBER, MOST_CELLS,
    MOST_POINTS, MOST_ROWS, Number, Picture, Size, Slide,
};
pub use taken::{Form, Setting, Taken};

/// In one presentation.
pub const MOST_SLIDES: usize = 200;
/// In one step of the AI. A long presentation comes in portions, so that the person sees how far it is.
pub const MOST_AT_ONCE: usize = 10;
/// In one step, such as a new title for every slide. At most [`MOST_AT_ONCE`] of them bring a new slide.
pub const MOST_CHANGES: usize = MOST_SLIDES;
/// Letters.
pub const LONGEST_NAME: usize = 100;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Presentation {
    /// It stands at the bottom of the slides, and the file is called like it as far as a file can be.
    pub name: String,
    #[serde(default)]
    pub look: Look,
    pub slides: Vec<Slide>,
    /// What stands on them and was hidden from the AI. It is no part of the file.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub private: Vec<Private>,
}

/// What the AI wants done with a presentation.
#[derive(Clone, PartialEq)]
pub enum Order {
    Make(Portion),
    Change(Changes),
    /// Without a name as in [`Changes`].
    Read {
        name: Option<String>,
    },
}

/// A new presentation, or the next slides of one that still grows.
#[derive(Clone, Default, PartialEq)]
pub struct Portion {
    pub name: String,
    pub slides: Vec<Slide>,
    pub look: Option<Look>,
    /// The app that the person named, in their words.
    pub app: Option<String>,
    /// Further slides follow under the same name, so nothing is opened yet.
    pub more: bool,
    /// The person does not want it opened.
    pub stays_closed: bool,
}

/// What becomes different in one that openctrl has made.
#[derive(Clone, Default, PartialEq)]
pub struct Changes {
    /// Without a name it is the one that the person looks at, and otherwise the one that was made last.
    pub name: Option<String>,
    pub all: Vec<Change>,
    /// The old file stays as it is, and the new one gets this name.
    pub save_as: Option<String>,
    /// The person does not want it opened.
    pub stays_closed: bool,
}

impl Order {
    /// Every text that the AI wrote, to put in what was hidden from it.
    pub fn texts(&mut self) -> Vec<&mut String> {
        match self {
            Order::Make(Portion {
                name, slides, app, ..
            }) => {
                let slides = slides.iter_mut().flat_map(Slide::texts);
                [name].into_iter().chain(app).chain(slides).collect()
            }
            Order::Change(Changes {
                name, all, save_as, ..
            }) => {
                let changes = all.iter_mut().flat_map(Change::texts);
                name.iter_mut().chain(save_as).chain(changes).collect()
            }
            Order::Read { name } => name.iter_mut().collect(),
        }
    }

    /// Those that stand for the one last made or opened in openctrl, to say which one that is.
    pub(crate) fn newest_pictures(&mut self) -> Vec<&mut Picture> {
        let pictures: Vec<&mut Option<Picture>> = match self {
            Order::Make(portion) => portion
                .slides
                .iter_mut()
                .map(|it| &mut it.picture)
                .collect(),
            Order::Change(changes) => {
                let all = changes.all.iter_mut();
                all.flat_map(Change::pictures).collect()
            }
            Order::Read { .. } => Vec::new(),
        };
        let pictures = pictures.into_iter().flatten();
        pictures.filter(|it| **it == Picture::Newest).collect()
    }
}

impl Presentation {
    /// From its first portion.
    pub fn new(portion: Portion) -> Presentation {
        Presentation {
            name: portion.name,
            look: portion.look.unwrap_or_default(),
            slides: portion.slides,
            ..Presentation::default()
        }
    }

    /// With the next portion behind the slides that are there. An error says for the AI what it can do instead, and then nothing has
    /// changed.
    pub fn goes_on(&self, portion: Portion) -> Result<Presentation, String> {
        let slides = self.slides.iter().cloned().chain(portion.slides);
        Presentation {
            name: self.name.clone(),
            look: portion.look.unwrap_or(self.look),
            slides: slides.collect(),
            private: self.private.clone(),
        }
        .fits()
    }

    /// With all of these changes, or an error for the AI. Every number in them is the one that the slide has here, before the first
    /// of them.
    pub fn changed(&self, changes: &[Change]) -> Result<Presentation, String> {
        Presentation {
            name: self.name.clone(),
            look: self.look,
            slides: change::apply(&self.slides, changes)?,
            private: self.private.clone(),
        }
        .fits()
    }

    fn fits(self) -> Result<Presentation, String> {
        match self.slides.len() {
            0 => {
                Err("Nothing would be left of it. A presentation needs at least one slide.".into())
            }
            many if many > MOST_SLIDES => Err(format!(
                "It would have {many} slides, and at most {MOST_SLIDES} fit into one presentation. Begin another one with another name."
            )),
            _ => Ok(self),
        }
    }
}

/// Writes presentations as files, opens them and keeps what stands in them. The core decides what is written and when, and checks the
/// stop signal before every call. All of them may block, so they never run on the UI thread.
pub trait Presenter {
    /// Writes a file that a presentation app opens and changes, and keeps the content, also for a later day. A file that is there
    /// already stays as it is. Only the one of `before` is written over, and only if it is at this moment still exactly what
    /// openctrl wrote, and no app keeps it locked. Otherwise the new one comes beside it under another name. `goes_on` if more slides
    /// were announced. After an error there is no new file, and the one before is as it was.
    fn write(
        &self,
        presentation: &Presentation,
        before: Option<&Kept>,
        goes_on: bool,
        signal: &Signal,
    ) -> Result<Written, NotWritten>;

    /// The app with this name if it can show a presentation, and otherwise the one that the system would take. Nothing if there is
    /// none. Only asks, and opens nothing.
    fn app_for(&self, wished: Option<&str>) -> Option<Running>;

    /// The names of all apps that can show one. People say such a name instead of "presentation". Only asks, too.
    fn names_of_apps(&self) -> Vec<String>;

    /// Opens a file that openctrl has written in this app, and starts nothing else. With an app without an id, which is none, the folder
    /// of the file opens, and the file is selected in it. Blocks until the system has handed it over.
    fn open(&self, file: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble>;

    /// In which folder of the person the file is, to tell them. Nothing if it is somewhere else, such as in a folder that was theirs.
    fn folder_of(&self, file: &Path) -> Option<Folder>;

    /// Puts the picture aside that was last made or opened in openctrl, and says under which name. Nothing if there is none, and an error
    /// if there is one and the disk did not take it.
    fn newest_picture(&self) -> Result<Option<String>, Trouble>;

    /// The presentations that it has written and whose files are still there, the newest first.
    fn kept(&self) -> Vec<Kept>;
}

/// A presentation that openctrl has written and still knows.
#[derive(Clone, PartialEq)]
pub struct Kept {
    /// As it stands in the file.
    pub presentation: Presentation,
    pub file: PathBuf,
    /// The file is still exactly what openctrl wrote. Otherwise somebody has worked on it.
    pub is_untouched: bool,
    /// More slides were announced, and they have not come.
    pub goes_on: bool,
}

/// What came of writing one.
#[derive(Clone, PartialEq)]
pub struct Written {
    pub file: PathBuf,
    /// As it stands in the file, so that the numbers in the next change are those that everybody sees there.
    pub presentation: Presentation,
    /// What became several slides, in order.
    pub divided: Vec<Divided>,
    /// There was a file already that stayed as it is, so this one has another name than the presentation.
    pub is_beside: bool,
    /// Its content is kept for a later day, too. Without that, it can only be changed until openctrl ends.
    pub is_kept: bool,
}

/// Why a presentation was not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotWritten {
    /// Slides that are too long become several, and then there would be so many. That is more than [`MOST_SLIDES`].
    TooMany(usize),
    /// Something on a slide cannot be written. A whole sentence for the AI, with the number of the slide and what it can do instead.
    Refused(String),
    /// The person stopped it or said "wait", or the system did not let it happen, such as on a full disk. Then `Trouble::Failed` has what
    /// the system says.
    Trouble(Trouble),
}

/// A slide that was too long for one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divided {
    /// Its number in what was to be written.
    pub slide: usize,
    /// The numbers in the file.
    pub now: RangeInclusive<usize>,
}

/// For the AI.
impl fmt::Display for Divided {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (first, last) = (self.now.start(), self.now.end());
        let to = if first + 1 == *last { "and" } else { "to" };
        write!(
            f,
            "Slide {} was too long and became slides {first} {to} {last}.",
            self.slide
        )
    }
}

/// Without what stands on the slides.
impl fmt::Debug for Presentation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Presentation with {} slides", self.slides.len())
    }
}

/// The same.
impl fmt::Debug for Order {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Order::Make(portion) => write!(f, "Make {} slides", portion.slides.len()),
            Order::Change(changes) => write!(f, "Make {} changes", changes.all.len()),
            Order::Read { .. } => f.write_str("Read"),
        }
    }
}
