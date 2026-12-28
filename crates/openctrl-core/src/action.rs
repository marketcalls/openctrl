//! What openctrl can do on the screen. The AI, a saved task and a coding agent all use these.

use crate::address::Address;
use crate::screen::{ControlId, WindowId};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// By the name that the person sees.
    OpenApp(String),
    CloseApp(String),
    OpenUrl(Address),
    FocusWindow(WindowId),
    Press(ControlId),
    DoubleClick(ControlId),
    RightClick(ControlId),
    Hover(ControlId),
    /// Replaces what is in the field.
    SetValue(ControlId, String),
    /// The names from the menu bar down, such as `["File", "Save"]`.
    Menu(Vec<String>),
    Drag {
        from: ControlId,
        to: ControlId,
    },
    Scroll {
        control: Option<ControlId>,
        direction: Direction,
        /// In visible pages. 0.5 is half a page.
        pages: f32,
    },
    /// Adds the text where the caret is. Always names the field, so that it never lands in whatever happens to be in front.
    Type(ControlId, String),
    Key(ControlId, Keys),
    ReadText(ControlId),
    /// Only where no control can be found, and only as long as the area looks as it did in the picture.
    ClickAt {
        x: f32,
        y: f32,
    },
    /// Waits for a control or a text with these words.
    WaitFor(String, Duration),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// A key with the keys that are held, by its meaning and not by its position on the keyboard.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Keys {
    /// A character, or one of `return`, `tab`, `space`, `escape`, `backspace`, `delete`, `up`, `down`, `left`, `right`, `home`,
    /// `end`, `page up`, `page down`, `f1` to `f12`.
    pub key: String,
    /// Command on the Mac, Control on Windows and Linux.
    pub main: bool,
    pub shift: bool,
    /// Option on the Mac.
    pub alt: bool,
    /// Control on the Mac, the Windows key on Windows.
    pub other: bool,
}
