//! Pictures of the screen for the person, in all the pixels that a display has, to work on or to save.
//!
//! What may be in one is decided in `openctrl_core::taking`, and a long page is scrolled and put together there. Here is only
//! the camera of each system, which says what is on the screen and photographs it.

pub(crate) mod layout;
#[cfg(all(test, any(target_os = "macos", target_os = "windows")))]
pub(crate) mod trial;

#[cfg(target_os = "macos")]
use crate::mac::{taking::MacCamera as OwnCamera, text};
#[cfg(target_os = "windows")]
use crate::windows::{taking::WindowsCamera as OwnCamera, text};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use openctrl_core::{
    safety::{Rules, Told},
    screen::{Picture, Trouble, Word},
    taking::{Camera, NotTaken, Shown, Take, Taken},
    task::Hands,
};

/// Takes the picture that the person asked for. Blocks until it is there, also while it waits for the seconds that they said, so
/// never on the UI thread. `hands` is the desktop that reads the window, and the signal that ends everything.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn take(take: &Take, told: &Told, rules: &Rules, hands: &mut Hands) -> Result<Taken, NotTaken> {
    openctrl_core::taking::take(take, told, rules, hands, &mut OwnCamera)
}

/// The words in a part of a picture, line by line, as the system recognizes them. Nothing leaves the computer for it.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn words(picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
    text::lines(picture)
}

/// Why this computer cannot recognize words in pictures, and what the person can do. Nothing if it can. Takes a moment.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn cannot_read() -> Option<&'static str> {
    #[cfg(target_os = "windows")]
    if !text::can_read() {
        return Some(
            "Windows cannot read words in pictures on this computer, so I do not find them by these words.\nAdd a language with text \
             recognition in the language settings of Windows.",
        );
    }
    None
}

/// The displays and the windows on them, so that an area can be drawn that snaps to a window. Takes a moment.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn shown() -> Result<Shown, Trouble> {
    OwnCamera.shown()
}
