//! Choosing an area on the screen, and the bar with the ways to take a picture.
//!
//! So far the person hears how to do without.
//!
//! What this part may rely on:
//!
//! - It gets a [`Take`] with everything that was said already, such as the pointer, the time to wait and what happens then. With
//!   [`What::Area`](openctrl_core::taking::What::Area) in it, it goes to [`Studio::takes`], as soon as no window of this part is on
//!   the screen any more.
//! - `Pictures::shown` says what is on the screen, in the units of the system. Ask it through [`Studio::ask`] before the first window
//!   opens: afterwards it would still leave out the windows of openctrl.
//! - The presets stand in `Preferences::settings().presets`, and `Preferences::change` keeps a new one.
//! - While [`Choosing::is_open`] says so, every sentence comes to [`Studio::area_hears`], whatever is in front.
//!
//! What the others rely on: the screen is never dark for longer than somebody chooses. Every error, and a limit in time, closes all
//! windows. Then comes [`Studio::window_left`].

mod window;

pub use window::AreaWindow;

use super::Studio;
use gpui::{Context, WindowHandle};
use openctrl_core::Wish;
use openctrl_core::taking::Take;

const NOT_YET: &str = "Choosing an area does not work yet. Say “take a picture of this window”";

/// What the studio remembers while an area is chosen: one window for each display.
#[derive(Default)]
pub(super) struct Choosing {
    windows: Vec<WindowHandle<AreaWindow>>,
}

impl Choosing {
    pub fn is_open(&self) -> bool {
        !self.windows.is_empty()
    }

    #[cfg(test)]
    pub fn opened(&mut self, window: WindowHandle<AreaWindow>) {
        self.windows.push(window);
    }
}

impl Studio {
    /// The person shows the area for this picture. `more` goes back to [`Studio::takes`] as it is.
    pub(super) fn chooses_area(&mut self, _take: Take, _more: String, _: &mut Context<Self>) {
        self.says(NOT_YET);
    }

    /// Whether it was about the area.
    pub(super) fn area_hears(&mut self, _wish: &Wish, _: &mut Context<Self>) -> bool {
        false
    }
}
