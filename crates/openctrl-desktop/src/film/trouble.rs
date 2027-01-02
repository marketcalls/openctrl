//! Why something cannot be recorded, watched or saved, in words for the person.

use crate::{microphone, video};
use openctrl_core::film::{NotOpened, Source, Unclear};
use openctrl_core::screen;
use openctrl_core::taking::NotTaken;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// Somebody else than the person wants to record, such as a coding agent.
    NotThePerson,
    /// The person has to draw the area first. Then it is an area like any other.
    ByHand,
    /// Neither a picture nor a sound was wanted.
    Nothing,
    /// Why this is not recorded.
    Refused(String),
    /// The person has to allow it in the settings of the system.
    NotAllowed(Source),
    /// It is not connected, or this computer has none.
    Missing(Source),
    /// The disk is nearly full.
    NoRoom,
    /// Nobody can open or delete it now.
    StillRecords,
    /// A file is being made of it, so nobody can delete it now.
    StillSaves,
    /// The person did not want it any more.
    Stopped,
    Folder(NotOpened),
    /// A newer openctrl may have hidden something in it that this one would show.
    Unclear(Unclear),
    Video(video::Trouble),
    Failed(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Trouble::NotThePerson => {
                "Only you can begin a recording. Say \u{201c}record the screen\u{201d}"
            }
            Trouble::ByHand => "Draw the area that is to be recorded",
            Trouble::Nothing => {
                "There is nothing to record. Say what it should be, such as your voice"
            }
            Trouble::Refused(why) | Trouble::Failed(why) => why,
            Trouble::NotAllowed(source) => return not_allowed(*source, f),
            Trouble::Missing(Source::Voice) => "No microphone is connected",
            Trouble::Missing(Source::Camera) => "No camera is connected",
            Trouble::Missing(_) => "What you want to record is not there any more",
            Trouble::NoRoom => "The disk is nearly full. Make some room on it and try again",
            Trouble::StillRecords => "This video is still being recorded",
            Trouble::StillSaves => {
                "A file is still being made of this video, so I did not delete it. Stop that or wait for it, and say it again"
            }
            Trouble::Stopped => "Stopped",
            Trouble::Folder(why) => return why.fmt(f),
            Trouble::Unclear(why) => return why.fmt(f),
            Trouble::Video(why) => return why.fmt(f),
        })
    }
}

/// For all three switches of that page, in their order, because each one can be moved only when those before it are on. Windows 10 and
/// 11 call them differently, so this does not quote them.
const CAMERA_OF_WINDOWS: &str = "Windows does not let openctrl use the camera. In the settings of Windows, under Privacy and Camera, \
                                 switch on the camera for this device, then for apps, and then for desktop apps";

fn not_allowed(source: Source, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if cfg!(target_os = "windows") && source == Source::Camera {
        return f.write_str(CAMERA_OF_WINDOWS);
    }
    let what = match source {
        Source::Voice => "the microphone",
        Source::Camera => "the camera",
        // Both systems give the sound of the computer and the pointer with the screen.
        Source::Screen | Source::Computer | Source::Pointer => "the recording of the screen",
    };
    write!(
        f,
        "openctrl may not use {what}. Allow it in the settings of the system, under privacy"
    )
}

impl std::error::Error for Trouble {}

impl From<video::Trouble> for Trouble {
    fn from(trouble: video::Trouble) -> Trouble {
        match trouble {
            video::Trouble::NoSpace => Trouble::NoRoom,
            other => Trouble::Video(other),
        }
    }
}

impl From<NotOpened> for Trouble {
    fn from(trouble: NotOpened) -> Trouble {
        Trouble::Folder(trouble)
    }
}

impl From<Unclear> for Trouble {
    fn from(trouble: Unclear) -> Trouble {
        Trouble::Unclear(trouble)
    }
}

/// A window was looked for by the name of its app.
impl From<NotTaken> for Trouble {
    fn from(why: NotTaken) -> Trouble {
        match why {
            NotTaken::ByHand => Trouble::ByHand,
            NotTaken::Refused(why) | NotTaken::Trouble(screen::Trouble::Failed(why)) => {
                Trouble::Refused(why)
            }
            // Nobody looked at a window or asked for a control.
            NotTaken::Trouble(_) | NotTaken::Which(_) => {
                Trouble::Refused("Say the whole name of the app".into())
            }
        }
    }
}

impl From<microphone::Trouble> for Trouble {
    fn from(trouble: microphone::Trouble) -> Trouble {
        match trouble {
            microphone::Trouble::NotAllowed => Trouble::NotAllowed(Source::Voice),
            microphone::Trouble::Gone => Trouble::Missing(Source::Voice),
            other => Trouble::Failed(other.to_string()),
        }
    }
}

impl From<std::io::Error> for Trouble {
    fn from(error: std::io::Error) -> Trouble {
        match error.kind() {
            std::io::ErrorKind::StorageFull => Trouble::NoRoom,
            _ => Trouble::Failed(format!("The video cannot be written: {error}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::taking::window_of;

    /// Nobody can do anything with "the system did not answer".
    #[test]
    fn a_closed_window_that_somebody_names_is_said_in_words() {
        let why = window_of("Diary", &[]).map_err(Trouble::from).unwrap_err();
        let Trouble::Refused(words) = why else {
            panic!("{why:?}");
        };
        assert!(
            words.contains("Diary") && words.contains("Open it"),
            "{words}"
        );
    }
}
