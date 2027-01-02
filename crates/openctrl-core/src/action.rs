//! What openctrl can do on the screen. The AI, a saved task and a coding agent all use these.

use crate::address::Address;
use crate::drawing::{Drawing, Spot};
use crate::folder::Folder;
use crate::screen::{ControlId, WindowId};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// By the name that the person sees.
    OpenApp(String),
    CloseApp(String),
    /// Ends it without asking it, for a person whose app hangs. What is not saved in it is lost. No AI gets this step.
    EndApp(String),
    OpenUrl(Address),
    /// In the file manager.
    OpenFolder(Folder),
    FocusWindow(WindowId),
    Press(ControlId),
    /// Adds this one to what is selected in its list. Nothing if it is selected already.
    Also(ControlId),
    DoubleClick(ControlId),
    RightClick(ControlId),
    Hover(ControlId),
    /// Replaces what is in the field.
    SetValue(ControlId, String),
    /// Puts `new` in the place of these words, which the field has only once. The rest of the text stays as it is.
    Replace {
        control: ControlId,
        old: String,
        new: String,
    },
    /// Selects these words, which the field has only once.
    Select(ControlId, String),
    /// The names from the menu bar down, such as `["File", "Save"]`.
    Menu(Vec<String>),
    /// Opens this menu of the menu bar on a Mac and leaves it open, for a person who wants to see what is in it. Without a name
    /// it closes the one that is open. No AI gets this step.
    ShowMenu(Vec<String>),
    Drag {
        from: ControlId,
        to: ControlId,
    },
    /// With the mouse, from the top left corner of the free part of this area.
    Draw(ControlId, Drawing),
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
        how: Click,
    },
    /// Takes what is at one point of the picture to another one, or draws a line between them. As careful as `ClickAt`.
    DragAt {
        from: Spot,
        to: Spot,
    },
    Arrange(WindowId, Position),
    /// Turns something of the computer itself. Changes nothing in any window.
    Adjust(Dial),
    /// Saves a picture of the front window of this app as a file, for the person. No AI gets it. Or of this window of it: an app
    /// can show a message in front of that one.
    Photograph(String, Option<WindowId>),
    /// Waits for a control or a text with these words.
    WaitFor(String, Duration),
}

impl Action {
    /// The text that goes into a field letter by letter, so that a line break in it is the Return key.
    pub fn typed(&self) -> Option<&str> {
        match self {
            Action::Type(_, text) | Action::Replace { new: text, .. } => Some(text),
            _ => None,
        }
    }

    /// Whether nothing is different after it, so that nothing is missing if it did not work.
    pub(crate) fn only_looks(&self) -> bool {
        matches!(
            self,
            Action::ReadText(_) | Action::WaitFor(..) | Action::Hover(_)
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Click {
    #[default]
    Once,
    /// Opens something, such as the text in a painted box.
    Twice,
    /// With the other button. Opens the menu of what is there.
    Right,
}

/// Where a window goes. On the display that it is on, if nothing else is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Position {
    Left,
    Right,
    /// The right half of the display that shows this other window.
    RightOf(WindowId),
    /// All of the display, but no full screen of its own.
    Full,
    Minimized,
    /// Alone on the display, without anything of the system around it.
    FullScreen,
    /// Out of that again, to where it was before.
    NoFullScreen,
    /// The same part of another display.
    NextDisplay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Louder,
    Quieter,
    /// In percent, from 0 to 100.
    Volume(u8),
    SoundOff,
    SoundOn,
    Brighter,
    Darker,
    /// In percent, from 0 to 100.
    Brightness(u8),
    /// Plays what was paused, and the other way round.
    PlayOrPause,
    NextTrack,
    PreviousTrack,
    DarkMode,
    LightMode,
    /// Saves a picture of the whole screen as a file, for the person. No AI gets it.
    Screenshot,
    /// Shows the last picture that openctrl saved for them, in the app that they use for pictures.
    OpenScreenshot,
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
