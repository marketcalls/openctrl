//! Where the video is in this window, for a test that has only a mouse. Only with the feature `test-support`.

use super::FilmWindow;
use crate::editors::{TITLE, TOOLS};
use gpui::{Pixels, Point, Window, point, px};
use openctrl_core::editor;

impl FilmWindow {
    /// A pixel of the recording.
    pub fn on_picture(&self, at: editor::Point, window: &Window) -> Point<Pixels> {
        let (x, y) = self.place(window).on_desk(at);
        point(px(x + TOOLS), px(y + TITLE))
    }
}
