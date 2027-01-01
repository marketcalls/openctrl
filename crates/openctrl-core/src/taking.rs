//! Takes pictures of the screen for the person, to change them and to keep them: of a window, a display, an area, one control,
//! or a page that is longer than its window.
//!
//! What may be in a picture is decided here. The desktop crates only photograph what they are told.

pub mod join;
mod read;

use crate::screen::Place;
use std::time::Duration;

pub use read::{LONGEST_WAIT, read, read_with_more};

/// What the person wants a picture of, and what happens to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    pub what: What,
    /// Whether the pointer is in it.
    pub pointer: bool,
    /// So long it waits first, for example for a menu to be opened.
    pub wait: Duration,
    pub then: Then,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// The window in front.
    Front,
    /// The window of an app, by the name of the app.
    App(String),
    /// All displays in one picture.
    Screen,
    /// One of them, in the order of [`Shown::displays`]. The first one is 1.
    Display(usize),
    Area(Place),
    /// The person draws it, so the UI asks for it first. Then it is an [`What::Area`].
    AreaByHand,
    /// A button, a field or anything else with a name, in the window in front.
    Control(String),
    /// From its top to its end, also what is out of sight.
    LongPage,
    /// The same area as the last time.
    LastArea,
}

/// What happens to the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Then {
    /// The editor opens.
    #[default]
    Edit,
    Save,
    Copy,
    /// Only the text in it goes to the clipboard.
    Words,
}

impl Take {
    /// A picture of this for the editor, at once and without the pointer.
    pub fn of(what: What) -> Take {
        Take {
            what,
            pointer: false,
            wait: Duration::ZERO,
            then: Then::Edit,
        }
    }
}
