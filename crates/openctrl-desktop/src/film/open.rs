//! Opens a recording, also one that nobody ended, and puts one into the trash.

use super::Trouble;
use super::save::is_being_saved;
use crate::keep::{self, NotTrashed, Trashed};
use crate::video::Reader;
use openctrl_core::film::{End, NotOpened, Recording, Tracks};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// If openctrl or the computer ended in the middle of it, this finds out how long it became and writes that down. It reads the video
/// then, so not on the UI thread. While it is recorded, nobody can open it.
pub fn open(folder: &Path) -> Result<Recording, Trouble> {
    if in_use().iter().any(|it| it == folder) {
        return Err(Trouble::StillRecords);
    }
    let mut recording = Recording::open(folder)?;
    if recording.recorded.end.is_none() {
        mend(&mut recording)?;
    }
    // A camera that never gave a picture leaves no file, and after a crash there may be one that nobody can read. Everything else is
    // still good.
    if recording.recorded.tracks.camera && Reader::open(&recording.camera()).is_err() {
        recording.recorded.tracks.camera = false;
    }
    Ok(recording)
}

const NO_TRASH: &str =
    "The disk of this video has no trash, or the video is too large for it. So I did not delete it";

/// The whole folder of a recording into the trash of the system, whatever lies in it: also its small pictures, and one that nobody can
/// open. Keep what this gives back as long as the person can say "undo". An error says why it is still there.
///
/// Close its [`Preview`](super::Preview) and its [`Strip`](super::Strip) before, because Windows does not move a file that is open. While
/// a [`Saving`](super::Saving) makes a file of it, it stays. This can take a moment, so not on the UI thread.
pub fn to_trash(folder: &Path) -> Result<Trashed, Trouble> {
    if in_use().iter().any(|it| it == folder) {
        return Err(Trouble::StillRecords);
    }
    if !Recording::is_one(folder) {
        return Err(NotOpened::NotThere.into());
    }
    if is_being_saved(folder) {
        return Err(Trouble::StillSaves);
    }
    keep::folder_to_trash(folder).map_err(|why| match why {
        NotTrashed::Because(why) => Trouble::Failed(why),
        NotTrashed::NoTrash => Trouble::Failed(NO_TRASH.into()),
    })
}

/// What is really there counts, and not what was planned.
fn mend(recording: &mut Recording) -> Result<(), Trouble> {
    let about = Reader::open(&recording.screen())?.about().clone();
    let has = |file: PathBuf| file.is_file();
    let tracks = Tracks {
        camera: has(recording.camera()),
        pointer: has(recording.pointer()),
        // A voice has one channel, and the computer two.
        voice: about.sounds.first() == Some(&1),
        computer: about.sounds.last() == Some(&2),
    };
    let recorded = &mut recording.recorded;
    (recorded.width, recorded.height) = (about.width, about.height);
    recorded.length = about.length.into();
    recorded.tracks = tracks;
    recorded.end = Some(End::Crashed);
    let _ = recording.write(); // if the disk is full, it is found out again the next time
    Ok(())
}

static IN_USE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn in_use() -> MutexGuard<'static, Vec<PathBuf>> {
    IN_USE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Somebody records into this folder until this is dropped.
pub(super) struct InUse(PathBuf);

impl InUse {
    pub fn new(folder: &Path) -> InUse {
        in_use().push(folder.into());
        InUse(folder.into())
    }
}

impl Drop for InUse {
    fn drop(&mut self) {
        in_use().retain(|it| *it != self.0);
    }
}
