//! A video while it is cut: what was changed, with undo, and what its finished pictures look like.
//!
//! - [`Cutter`] changes the video by [`Order`](openctrl_core::film::Order)s and takes every change back, as
//!   [`Editor`](crate::Editor) does with a picture. What came of them are the
//!   [`Changes`](openctrl_core::film::Changes), which are all that playing and saving need.
//! - [`Overlay`] makes the finished picture out of the recorded one: what is hidden, the pointer with its clicks, and the camera. The
//!   window and the saved file get the same one, so nothing is anywhere else in the file than it was on the screen.
//! - [`Gif`] makes a moving GIF of such pictures.
//!
//! The pictures come and go as plain pixels, because nobody here knows how a system reads or writes a video.

#[cfg(test)]
mod anything;
mod colors;
mod cutter;
mod gif;
mod hide;
mod overlay;
#[cfg(test)]
mod tests;

pub use cutter::{Cutter, Done, NotDone, Watch};
pub use gif::Gif;
pub use overlay::{Canvas, Overlay, Still};
