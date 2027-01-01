//! Videos of the screen with my voice, the sound of the computer, the camera and the pointer: recording one, watching it with all
//! changes, and saving it.
//!
//! - [`what_is_there`] says what can be recorded on this computer, and asks nobody for anything.
//! - [`Recorder`] records into a folder, until the person ends it or something else does. Its [`State`](openctrl_core::film::State) is
//!   what the sign on the screen shows.
//! - [`open`] opens such a folder, also after a crash. [`Preview`] plays it as it will be, [`Strip`] is what its timeline shows, and
//!   [`Saving`] makes a file of it. [`to_trash`] takes the whole folder away.
//! - Whoever ends openctrl calls [`end_all_savings`] before, and [`unfinished`] at the next start.
//!
//! How a recording works, from the system to the disk:
//!
//! ```text
//! Sources (mac.rs, windows.rs, or made up in a test)     each piece carries the time of one Clock
//!    |  Pieces                                            never waits: pictures are left out, sound never is
//! Worker ---- Guard (core)                               which pictures may be in the video, and what is painted over
//!    |   ---- Timeline (core)                            takes the pauses out
//! Writer, TrailFile, Recording                            all in the time of the recording
//! ```
//!
//! What a system has to bring stands in `source.rs`. It decides nothing: which windows must not be in a video is said by the core, and a
//! recording only begins if a person wants it.

mod beside;
mod clock;
mod disk;
mod finished;
mod fresh;
mod gaps;
mod hovering;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(any(test, feature = "test-support"))]
mod made_up;
#[cfg(test)]
mod many_cuts;
mod open;
#[cfg(test)]
mod page;
mod pages;
mod pieces;
mod pointing;
mod preview;
mod recorder;
mod rested;
#[cfg(test)]
mod sample;
mod save;
mod source;
mod steady;
mod strip;
#[cfg(test)]
mod tests;
mod there;
mod trouble;
mod unheard;
mod voice;
// What only computes there is tested on every system.
#[cfg(any(test, target_os = "windows"))]
mod windows;
mod worker;

#[cfg(target_os = "macos")]
use mac as system;
#[cfg(target_os = "windows")]
use windows as system;

pub use finished::picture_at;
#[cfg(feature = "test-support")]
pub use made_up::MadeUp;
#[cfg(feature = "test-support")]
pub use open::to_this_trash;
pub use open::{open, set_aside, to_trash};
pub use preview::Preview;
pub use recorder::{Devices, Recorder};
pub use save::{Job, Saving, about_how_large, end_all_savings, unfinished};
pub use strip::{Strip, StripNow};
pub use there::{Camera, May, There, ask_for_the_camera, what_is_there};
pub use trouble::Trouble;
