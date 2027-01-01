//! Pictures of the screen for the person, in all the pixels that a display has, to work on or to save.
//!
//! What may be in one is decided in `openctrl_core::taking`, and a long page is scrolled and put together there. Here is only
//! the camera of each system, which says what is on the screen and photographs it.

pub(crate) mod layout;
#[cfg(all(test, any(target_os = "macos", target_os = "windows")))]
pub(crate) mod trial;

#[cfg(target_os = "macos")]
use crate::mac::taking::MacCamera as OwnCamera;
#[cfg(target_os = "windows")]
use crate::windows::taking::WindowsCamera as OwnCamera;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use openctrl_core::{
    safety::{Rules, Told},
    screen::Trouble,
    taking::{Camera, NotTaken, Shown, Take, Taken},
    task::Hands,
};

/// Takes the picture that the person asked for. Blocks until it is there, also while it waits for the seconds that they said, so
/// never on the UI thread. `hands` is the desktop that reads the window, and the signal that ends everything.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn take(take: &Take, told: &Told, rules: &Rules, hands: &mut Hands) -> Result<Taken, NotTaken> {
    openctrl_core::taking::take(take, told, rules, hands, &mut OwnCamera)
}

/// The displays and the windows on them, so that an area can be drawn that snaps to a window. Takes a moment.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn shown() -> Result<Shown, Trouble> {
    OwnCamera.shown()
}
