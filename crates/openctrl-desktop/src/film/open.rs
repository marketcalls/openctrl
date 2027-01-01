//! Opens a recording, also one that nobody ended.

use super::Trouble;
use crate::video::Reader;
use openctrl_core::film::{End, Recording, Tracks};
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
