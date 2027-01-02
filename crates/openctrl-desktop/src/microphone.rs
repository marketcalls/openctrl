//! The microphone: which one, whether openctrl may use it, and the sound as the speech model wants it.
//!
//! Sound lives only in memory here, and nothing prints it.

use std::fmt;

mod choice;
mod convert;
mod device;
#[cfg(target_os = "macos")]
mod mac;
mod others;
mod recording;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "macos")]
use mac as system;
#[cfg(target_os = "windows")]
use windows as system;

pub use choice::{Choice, Why, choose};
pub use convert::RATE;
pub(crate) use convert::{Converter, one_channel};
pub(crate) use device::listen;
pub use device::{Recording, list, record};
/// The camera is allowed in the same way.
#[cfg(target_os = "macos")]
pub(crate) use mac::{ask_for, permission_for};
pub(crate) use others::{Program, records_the_screen};
pub use recording::Event;
pub(crate) use recording::{Heard, level};
/// Before the first question about a microphone on a thread.
pub(crate) use system::prepare;
#[cfg(target_os = "windows")]
pub(crate) use windows::it_was_paused;

/// Whoever plays something right now, also if nobody hears it. Nobody before macOS 14.2, which does not tell.
pub(crate) use system::players;

/// Opens the page of the system's settings with the switch for the microphone.
pub const SETTINGS: &str = system::SETTINGS;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Microphone {
    /// Stays the same when it is plugged in again, so it can be kept in the settings.
    pub id: String,
    /// As the system calls it. It may contain the name of its owner.
    pub name: String,
    pub kind: Kind,
    /// The one that the person chose in the settings of the system.
    pub is_default: bool,
}

/// How the sound reaches the computer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    BuiltIn,
    Cable,
    /// Its music turns to telephone quality while the microphone is on.
    Bluetooth,
    /// Another device over the air, or a program that plays the part of a microphone.
    Elsewhere,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Allowed,
    /// `ask` shows the question of the system. That works only once.
    NotAsked,
    /// Only the person can change that, in the settings.
    Refused,
}

/// What the system says before the first sound. Windows never says `NotAsked`. Its answer can take a moment, and it may call back
/// into the UI meanwhile, so not on the UI thread there.
pub fn permission() -> Permission {
    system::permission()
}

/// Lets the system ask the person, and gives the answer on some other thread. Asks nothing if it has asked before.
pub fn ask(answer: impl Fn(Permission) + Send + 'static) {
    system::ask(answer);
}

/// Whether some other program plays sound right now. The microphone hears a video as well, and takes it for the person.
pub fn computer_plays() -> bool {
    system::computer_plays()
}

/// Whether some other program uses a microphone right now, such as for a call. Never openctrl itself.
pub fn others_record() -> bool {
    !who_records().is_empty()
}

/// These programs.
pub fn who_records() -> Vec<u32> {
    recorders().into_iter().map(|it| it.pid).collect()
}

/// The same with all that is known about them.
pub(crate) fn recorders() -> Vec<Program> {
    let program = |pid, id| Program {
        pid,
        file: system::file(pid),
        id,
    };
    let own = program(std::process::id(), None);
    let all = system::recorders().into_iter();
    let all = all.map(|(pid, id)| program(pid, id));
    all.filter(|it| others::is_another(it, &own)).collect()
}

/// Without that, nobody records as far as openctrl knows.
pub(crate) fn tells_who_records() -> bool {
    system::tells_who_records()
}

/// The file that this process runs.
pub(crate) fn file(pid: u32) -> Option<std::path::PathBuf> {
    system::file(pid)
}

/// Why there is no sound, or no more of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// `SETTINGS` leads to the switch.
    NotAllowed,
    /// It is not connected, or not any more.
    Gone,
    Busy,
    /// In the words of the system.
    Broken(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::NotAllowed => f.write_str("openctrl may not use the microphone"),
            Trouble::Gone => f.write_str("The microphone is not connected any more"),
            Trouble::Busy => f.write_str("Another app keeps the microphone for itself"),
            Trouble::Broken(why) => write!(f, "The microphone does not work: {why}"),
        }
    }
}

impl std::error::Error for Trouble {}
