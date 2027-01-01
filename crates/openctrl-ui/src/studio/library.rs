//! The library: every picture and video that openctrl has taken.
//!
//! So far the person hears that nothing shows them yet.
//!
//! What this part may rely on:
//!
//! - [`Studio::finds`] gets what was said from anywhere. While the library is in front, every sentence comes to
//!   [`Studio::library_hears`] first, where `album::read` also counts if it is `only_here`.
//! - `Pictures::search`, `counts` and `small` say what there is, each in the background through [`Studio::ask`]. `small` is for one
//!   picture at a time, so ask only for those that can be seen.
//! - To open one in the editor there is [`Studio::opens_kept`], [`Studio::opens_file`] for any other file, and [`Studio::takes`] for a new
//!   picture.
//! - After `Pictures::delete`, [`Studio::offers`] shows the button for it, and [`Studio::library_takes_back`] is that button.
//!
//! What the others rely on: after [`Studio::finds`] comes either [`InFront`](super::InFront), also if the window was there already,
//! or a line.

mod window;

pub use window::LibraryWindow;

use super::Studio;
use gpui::{AnyWindowHandle, Context, WindowHandle};
use openctrl_core::Wish;
use openctrl_core::album::Find;

const NOT_YET: &str =
    "I can’t show your pictures yet. Those that you saved are in your folder for screenshots";

/// What the studio remembers of the library.
#[derive(Default)]
pub(super) struct Looking {
    window: Option<WindowHandle<LibraryWindow>>,
}

impl Looking {
    pub fn is_open(&self) -> bool {
        self.window.is_some()
    }

    pub fn has(&self, window: AnyWindowHandle) -> bool {
        self.window
            .is_some_and(|own| own.window_id() == window.window_id())
    }
}

impl Studio {
    /// Somebody asked for pictures. The library opens if it is not there.
    pub(super) fn finds(&mut self, _find: Find, _: &mut Context<Self>) {
        self.says(NOT_YET);
    }

    /// Whether it was about the pictures in the library, which is in front.
    pub(super) fn library_hears(&mut self, _wish: &Wish, _: &mut Context<Self>) -> bool {
        false
    }

    /// The button below the last line of this part.
    pub(super) fn library_takes_back(&mut self, _: &mut Context<Self>) {}
}
