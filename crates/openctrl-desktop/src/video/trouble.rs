//! Why a video cannot be written, read or played, in words for the person.

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Some editions of Windows come without the part that knows videos.
    Missing,
    NoSpace,
    /// A file with this name is there already. It may be somebody's video, so nobody writes over it.
    Exists,
    /// Not a video, a broken one, or one of a kind that the system does not know.
    Unreadable,
    /// More pixels than a video can have. [`fitting`](super::fitting) says how many that are.
    TooLarge,
    /// The computer does not get done with what it has to write or to read.
    TooSlow,
    /// It ended before the first picture.
    Empty,
    /// In the words of the system.
    Broken(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Trouble::Missing => {
                "This edition of Windows comes without its part for videos. In the settings of Windows, under Apps and then \
                 Optional features, add the Media Feature Pack and start the computer again"
            }
            Trouble::NoSpace => "The disk is full. Make some room on it and try again",
            Trouble::Exists => "There is a file with this name already. Choose another name",
            Trouble::Unreadable => {
                "This file cannot be read as a video. It may be broken, or of a kind that this computer does not know"
            }
            Trouble::TooLarge => "This is too large for a video. Choose a smaller part of the screen",
            Trouble::TooSlow => {
                "The computer does not get done with this video. Close what you do not need and try again"
            }
            Trouble::Empty => "No picture came, so there is no video",
            Trouble::Broken(why) => return write!(f, "The video does not work: {why}"),
        })
    }
}

impl std::error::Error for Trouble {}
