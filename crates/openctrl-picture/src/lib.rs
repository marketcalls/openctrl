//! A picture and what a person puts on it. Knows no system, no window and no network, so all of it is tested on every computer.
//!
//! - [`Sheet`] is the picture at one moment: its pixels, what can be seen in them, the marks and the effects.
//! - [`Editor`] changes it by [`Order`](openctrl_core::editor::Order)s and with the mouse, and takes every change back.
//! - [`Painter`] draws a sheet. The screen and the saved file get the same drawing in another size, so a mark is never somewhere
//!   else in the file than it was on the screen.
//! - [`file`] makes the bytes of a saved picture.
//! - [`film`] does the same for a video: it changes one by orders, and draws what lies over its pictures.

mod draw;
mod editor;
pub mod file;
pub mod film;
mod mark;
mod pixels;
mod sheet;
#[cfg(test)]
mod speed;
#[cfg(test)]
mod testing;
mod whole_settings;

pub use draw::{Layout, Letters, Lines, Painter, Shaped};
pub use editor::{
    Done, Editor, FIRST_SET, Frame, Grip, Hit, Listed, Neighbor, OwnStyle, beside_step, main_color,
    read_styles, step_sign, tool_has, write_styles,
};
pub use mark::{Kind, Mark, MarkId, Shadow, Style};
pub use pixels::screen::for_a_window;
pub use sheet::{
    About, Background, Border, Caption, Curl, Edges, Filter, Light, NotRead, Replaced,
    SharedPicture, Sheet, Slant, Spotlight, Thing, ThingKind, Watermark, Whole, WholeShadow,
    in_words,
};
pub use tiny_skia::Pixmap;
