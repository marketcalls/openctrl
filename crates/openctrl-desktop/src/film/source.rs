//! What a system has to bring for a recording. Everything else is the same everywhere.

use super::pieces::Pieces;
use super::{Trouble, disk};
use crate::session::StayAwake;
use openctrl_core::film::{Kept, Kind, What};
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Place, Running};
use openctrl_core::taking::Of;
use std::path::Path;

/// The sources of one system. None of them decides anything, and none asks the person for a permission: if one is missing, that is a
/// [`Trouble::NotAllowed`]. Each may take some seconds to open, because that happens during the countdown.
///
/// What is opened gives its pieces to [`Pieces`] from a thread of its own, until it is dropped. Dropping waits for nothing that could
/// hang.
pub(super) trait Sources: Send + Sync {
    /// Finds what the person means, without recording anything. Never asked for [`What::AreaByHand`] and [`What::OnlySound`].
    fn subject(&self, what: &What) -> Result<Subject, Trouble>;

    /// Which title this window has now.
    fn title(&self, window: u64) -> Option<String>;

    fn screen(&self, subject: &Subject, pieces: &Pieces) -> Result<Box<dyn Screen>, Trouble>;

    fn lookout(&self, subject: &Subject) -> Result<Box<dyn Lookout>, Trouble>;

    /// Pieces with one channel. Without an id it is the microphone that the person chose in the system.
    fn voice(&self, microphone: Option<&str>, pieces: &Pieces) -> Result<Opened, Trouble>;

    /// Everything that the computer plays, except for openctrl itself and for the apps that nobody may hear, as
    /// [`must_be_silent`](openctrl_core::film::must_be_silent) says with these rules. If the system cannot leave one of them out, that
    /// is a [`Piece::Note`](super::pieces::Piece::Note). Pieces with two channels. While nothing plays, nothing has to come.
    fn computer(&self, pieces: &Pieces, rules: RulesNow) -> Result<Opened, Trouble>;

    /// Without an id it is the one that the system offers first.
    fn camera(&self, camera: Option<&str>, pieces: &Pieces) -> Result<Eye, Trouble>;

    /// Where the pointer is on the screen and what it does, if something changes, and at most some 60 times a second. The first piece
    /// comes at once.
    fn pointer(&self, pieces: &Pieces) -> Result<Opened, Trouble>;

    /// Ends the recording when the computer is locked or goes to sleep, with a [`Piece::Lost`](super::pieces::Piece::Lost) for the
    /// screen. Nobody knows what is on the screen then, and nobody sees the sign of the recording.
    fn watch(&self, pieces: &Pieces) -> Result<Opened, Trouble>;

    /// Meanwhile the display does not go dark by itself, because whoever speaks or shows a video to somebody touches nothing for a
    /// long time.
    fn stay_awake(&self) -> Opened {
        Box::new(StayAwake::new())
    }

    /// What the disk with this folder has left, in bytes. Nothing if nobody can tell.
    fn room(&self, folder: &Path) -> Option<u64> {
        disk::room(folder)
    }
}

/// The rules of this moment. The person can hide another app while it records.
pub(super) type RulesNow = Box<dyn Fn() -> Rules + Send>;

/// Something that is open until this is dropped.
pub(super) type Opened = Box<dyn Send>;

/// An open camera, and the size of all its pictures.
pub(super) struct Eye {
    pub opened: Opened,
    pub width: u32,
    pub height: u32,
}

/// What exactly is recorded. It stays the same until the end.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Subject {
    pub of: Of,
    pub kind: Kind,
    /// Of the window. Empty if it is none.
    pub app: Running,
    /// Nobody knows yet whether the person hid the page with this title, so it is written down nowhere.
    pub title: String,
    /// Where it is now, in points of the screen.
    pub place: Place,
    /// Of every picture that will come, in pixels. [`fitting`](crate::video::fitting) says what a video can have.
    pub width: u32,
    pub height: u32,
    /// So many pictures come in a second at most.
    pub rate: u32,
}

/// The pictures of the screen while they come. All of them have the size of the [`Subject`], without the pointer, and never with a
/// window of openctrl.
///
/// If nothing changes, the same picture comes again at least twice a second, with the latest moment at which the screen is known to
/// have looked like this. The guard may have refused the first one, and then this is its next chance.
pub(super) trait Screen: Send {
    /// The system is not to draw these windows any more, if it can. Does not wait for it: each [`Frame`](super::pieces::Frame) says
    /// what was really left out in it.
    fn leave_out(&mut self, windows: &[u64]);
}

/// Looks at the windows, again and again while it records.
pub(super) trait Lookout: Send {
    /// All windows that must not be in the video and could be in it, with the places where one sees them now. Which ones those are is
    /// said by [`must_be_hidden`](openctrl_core::film::must_be_hidden) with these rules, and by nobody else. An error means that nobody
    /// knows, and then no picture gets in.
    ///
    /// It should be done within some hundredths of a second, because all pictures wait for it. What takes longer, such as the addresses
    /// of pages, is asked on the side, and until it is known the window counts as hidden if the person has hidden any.
    fn look(&mut self, rules: &Rules) -> Result<Vec<Kept>, Trouble>;

    /// Whether nobody can tell for a while already which page the browser shows that is recorded alone, or that is in front.
    fn misses_a_page(&self) -> bool;
}
