//! Takes pictures of the screen for the person, to change them and to keep them: of a window, a display, an area, one control,
//! or a page that is longer than its window.
//!
//! What may be in a picture is decided here. The desktop crates only photograph what they are told.

pub mod choose;
mod join;
mod page;
pub(crate) mod read;
mod seen;
mod shoot;
mod shot;
#[cfg(test)]
mod stage;
mod wait;

use crate::editor::Area;
use crate::screen::{Place, Role, Running, Trouble};
use std::fmt;
use std::time::Duration;

pub use read::{LONGEST_WAIT, read, read_with_more};
pub use seen::{Reads, recognize, text_of};
pub(crate) use shoot::hidden;
pub use shoot::{last_area, screenshots, take, window_of, with_room};
pub use shot::{Part, Shot};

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
    /// From one corner to the other, and each counts in the points of the display that it is on. So between two displays with different
    /// scales the width and the height are no sizes, and can even be less than nothing.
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

/// A picture that was taken, and what is in it. Nothing of it has left this computer.
#[derive(Clone, PartialEq)]
pub struct Taken {
    pub width: u32,
    pub height: u32,
    /// Four bytes for each pixel: red, green, blue, and how much it covers. The colors are sRGB, and not darkened by the last one.
    pub rgba: Vec<u8>,
    /// Pixels for one point.
    pub scale: f32,
    /// Where it was on the screen. A long page goes on below it. A picture of several displays counts as if all of them had the
    /// same scale.
    pub place: Place,
    /// From the front to the back, in the same points as the place.
    pub seen: Vec<Seen>,
    /// Of the window that it shows. Empty if it shows more than one.
    pub app: String,
    pub title: String,
    /// Year, month, day, hour, minute and second, as the clock of the computer shows them.
    pub time: [i32; 6],
    /// Only for a long page that could not be taken to its end: why, in words for the person.
    pub incomplete: Option<String>,
    /// Nobody could read the words in it, and why, in words for the person. Then there may be any words in it.
    pub unread: Option<String>,
    /// The fields for something secret, so that no word is recognized in them. In the same points as the place.
    pub secrets: Vec<Place>,
}

/// Something in a picture.
#[derive(Clone, PartialEq)]
pub struct Seen {
    /// What it is called, or the word itself.
    pub name: String,
    pub role: Role,
    /// Only the part of it that is in the picture.
    pub place: Place,
    /// Only for a word that was recognized in the picture: whether its line begins with it. The words of a line follow each other.
    pub begins_line: Option<bool>,
}

impl Taken {
    /// Where something is in the picture, in pixels.
    pub fn area_of(&self, seen: &Seen) -> Area {
        Area {
            x: (seen.place.x - self.place.x) * self.scale,
            y: (seen.place.y - self.place.y) * self.scale,
            width: seen.place.width * self.scale,
            height: seen.place.height * self.scale,
        }
    }
}

impl fmt::Debug for Taken {
    /// What was on the screen belongs into no log.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let Taken {
            width,
            height,
            scale,
            seen,
            ..
        } = self;
        write!(
            f,
            "Taken({width} x {height}, scale {scale}, {} things)",
            seen.len()
        )
    }
}

impl fmt::Debug for Seen {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Seen({:?}, {:?})", self.role, self.place)
    }
}

/// Why there is no picture.
#[derive(Clone, Debug, PartialEq)]
pub enum NotTaken {
    /// The person has to draw the area first, and then it is a [`What::Area`].
    ByHand,
    /// Several controls have this name. The person chooses one by its number, and then [`with_room`] around its place is the area
    /// to take. In the order in which they stand on the screen.
    Which(Vec<Seen>),
    /// Why openctrl takes no picture of this, in words for the person.
    Refused(String),
    Trouble(Trouble),
}

impl From<Trouble> for NotTaken {
    fn from(trouble: Trouble) -> NotTaken {
        NotTaken::Trouble(trouble)
    }
}

/// What is on the screen, so that an area can be chosen on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    /// The main one first.
    pub displays: Vec<Display>,
    /// Those that can be seen, from the front to the back, without openctrl's own.
    pub windows: Vec<ShownWindow>,
    /// What a system shows above and below all windows: symbols in the menu bar with what opens out of them, and what lies on the
    /// desktop. Nobody calls that a window, so nobody can ask for a picture of it. But a password manager has such a symbol too.
    pub around: Vec<ShownWindow>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub place: Place,
    /// Pixels for one point.
    pub scale: f32,
}

#[derive(Clone, PartialEq)]
pub struct ShownWindow {
    /// Of the system, as in [`crate::screen::InFront`].
    pub number: u64,
    pub app: Running,
    pub title: String,
    /// Also the part of it that is beyond the edge of a display.
    pub place: Place,
    /// Only a menu, a palette or something else of this kind, and not what a person calls a window of the app.
    pub is_beside: bool,
}

impl fmt::Debug for ShownWindow {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "ShownWindow({}, {:?})", self.number, self.place)
    }
}

/// What a [`Camera`] is to photograph.
#[derive(Clone, Debug, PartialEq)]
pub struct Subject {
    pub of: Of,
    /// Whether the pointer is drawn in, if it is there.
    pub pointer: bool,
    /// The numbers of the windows that must not be in it, wherever they are.
    pub without: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Of {
    /// Only this window, with its menus and dialogs, and without whatever else lies over it.
    Window(u64),
    Area(Place),
    /// All displays.
    Screen,
}

/// How a picture of the screen gets here. Each system has one. It only looks and decides nothing: what may be in a picture is
/// said by [`take`]. It works on a thread of its own, at the same moment in which the window is read.
pub trait Camera: Send {
    fn shown(&mut self) -> Result<Shown, Trouble>;

    /// In the full number of pixels, in sRGB, and never with a window of openctrl.
    fn shoot(&mut self, subject: &Subject) -> Result<Shot, Trouble>;

    /// The clock of the computer, as in [`Taken::time`].
    fn now(&self) -> [i32; 6];
}
