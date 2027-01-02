//! Videos: writing one while it is recorded, and reading one. The system brings the parts that know MP4, so none is shipped.
//!
//! - [`Writer`] makes an MP4 from pictures and up to two tracks of sound.
//! - [`Reader`] says what is in a video, and gives its pictures and its sound.
//! - [`Player`] knows what is heard and seen at which moment, also if parts are cut out. It knows no system and no file.
//! - [`Show`] plays a file with it: it reads ahead, and hands the sound to the loudspeaker.
//!
//! Writing and reading can take a moment, so they never run on the UI thread. Only a [`Show`] is made for it.

mod aloud;
#[cfg(any(target_os = "windows", test))]
mod colors;
#[cfg(any(target_os = "windows", test))]
mod decoded;
mod feed;
mod front;
#[cfg(any(target_os = "windows", test))]
mod kinds;
mod line;
#[cfg(target_os = "macos")]
mod mac;
mod mix;
#[cfg(any(target_os = "windows", test))]
mod mp4;
mod player;
mod reader;
#[cfg(any(target_os = "windows", test))]
mod samples;
mod shape;
mod show;
mod since;
mod speaker;
mod stretch;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(any(test, feature = "test-support"))]
pub(crate) mod tone;
mod track;
mod trouble;
#[cfg(target_os = "windows")]
mod windows;
mod writer;

#[cfg(target_os = "macos")]
use mac as system;
#[cfg(target_os = "windows")]
use windows as system;

use std::fmt;
use std::time::Duration;

pub use aloud::{Aloud, aloud};
pub(crate) use feed::{Feed, File, Reel, soon};
pub(crate) use front::list_first;
/// A recording gets its pictures and times in the same form as a video that is read.
#[cfg(target_os = "macos")]
pub(crate) use mac::{copied, from_time};
pub(crate) use mix::Mixer;
pub use openctrl_core::film::{Cuts, RATE};
pub(crate) use player::Block;
pub use player::Player;
pub use reader::{About, Pictures, Reader, Sounds};
pub(crate) use shape::bits_a_second;
pub use shape::fitting;
pub use show::Show;
pub use trouble::Trouble;
#[cfg(target_os = "windows")]
pub(crate) use windows::camera;
pub use writer::Writer;
#[cfg(test)]
pub(crate) use writer::tests::fail_at_the_end;

/// What is seen from a moment on.
#[derive(Clone, PartialEq)]
pub struct Picture {
    /// From the beginning of the video.
    pub time: Duration,
    pub width: u32,
    pub height: u32,
    /// Blue, green, red and one byte that is not used, row by row from the top and without gaps. That byte is 255 in everything
    /// that is read, so that it can be shown as it is.
    pub pixels: Vec<u8>,
}

/// A piece of sound.
#[derive(Clone, PartialEq)]
pub struct Sound {
    /// When its first sample is heard, from the beginning of the video.
    pub time: Duration,
    /// From -1 to 1. Of two channels, left and right follow each other.
    pub samples: Vec<f32>,
}

/// What is on the screen of a person belongs in no log.
impl fmt::Debug for Picture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Picture({:?}, {}x{})",
            self.time, self.width, self.height
        )
    }
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Sound({:?}, {} samples)", self.time, self.samples.len())
    }
}

/// What a video will be like.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Format {
    /// Of the pictures that will come. [`fitting`] makes a size out of any other that a video can have.
    pub width: u32,
    pub height: u32,
    /// How many pictures come in a second at most. They may come less often, such as only when something changes.
    pub rate: u32,
    /// How many channels each track of sound has, one or two. Two tracks at most, such as a voice and the computer.
    pub sounds: Vec<u16>,
    pub pace: Pace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    /// Something is recorded while it happens. Nobody waits for the encoder, and pictures are left out if it is too slow. What was
    /// written can also be read if openctrl ends in the middle.
    Live,
    /// Something finished is saved. Everything gets into the file, however long it takes.
    Patient,
}
