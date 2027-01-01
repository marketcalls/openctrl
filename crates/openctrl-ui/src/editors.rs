//! What the window for pictures ([`PhotoWindow`](crate::photo::PhotoWindow)) and the one for videos
//! ([`FilmWindow`](crate::film::FilmWindow)) look like in the same way: the bar at the top, the tools on the left, the settings on
//! the right, and the last ones below. The library and the bar for taking use some of it, too.
//!
//! Nothing here knows a picture or a video. Each part only draws, and the window adds what a press does. So the two windows cannot
//! begin to look different, and what one of them needs besides stays in its own folder.

mod mark;
mod panel;
mod sign;
mod slide;
mod strip;
mod title;
mod tools;

pub use mark::{badge, dashed, numbered};
pub use panel::{
    INSIDE, LABEL, act, action, between, choice, choices, heading, labeled, settings, switches,
    toggled,
};
pub use sign::Sign;
#[cfg(any(test, feature = "test-support"))]
pub use slide::on_slide;
pub use slide::{Line, Slide, percent, plainly, signed};
pub use strip::{LastPicture, Small, drop_all, small_pictures, strip};
pub use title::{State, title_bar};
pub use tools::{column, group, tool};

use crate::window_bar;
use futures::channel::oneshot;
use gpui::{Modifiers, RenderImage};
use image::{Frame, RgbaImage};
use openctrl_picture::{Pixmap, for_a_window};

/// Says whether it worked, or why not, in words for the person. Whoever drops it says that nothing came of it.
pub type Answer = oneshot::Sender<Result<(), String>>;

pub const MAC: bool = cfg!(target_os = "macos");

/// The parts around the middle, in points.
pub const TITLE: f32 = window_bar::BAR;
pub const TOOLS: f32 = 148.0;
pub const PANEL: f32 = 292.0;
pub const STRIP: f32 = 124.0;

/// The key for commands of this system.
pub fn main_key(keys: &Modifiers) -> bool {
    if MAC { keys.platform } else { keys.control }
}

pub fn for_the_screen(picture: Pixmap) -> Option<RenderImage> {
    let (width, height) = (picture.width(), picture.height());
    let buffer = RgbaImage::from_raw(width, height, for_a_window(picture))?;
    Some(RenderImage::new(vec![Frame::new(buffer)]))
}
