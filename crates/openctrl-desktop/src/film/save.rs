//! Makes a file of a recording as the person has cut it: an MP4 or a moving GIF.
//!
//! It is written beside its place under a name that nobody looks for, and gets its real one when it is complete. So nobody ever finds
//! half a video, and stopping leaves nothing.

mod all;
mod gif;
mod mp4;
#[cfg(test)]
pub(super) mod tests;

use super::Trouble;
use super::disk;
use crate::keep::{self, Beside, Saved, Where};
use crate::video::About;
use all::ALL;
use openctrl_core::film::{Changes, Format, Recording, Size, Unfinished};
use openctrl_core::screen;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A file that is being made on a thread of its own, so all of this returns at once. If it is dropped, it goes on, because the person
/// closes the window for cutting while it saves.
pub struct Saving {
    shared: Arc<Shared>,
}

/// What is to be saved. All of it stays as it was at the beginning, whatever the person cuts meanwhile.
#[derive(Clone, Debug)]
pub struct Job {
    pub recording: Recording,
    pub changes: Changes,
    pub format: Format,
    pub size: Size,
    /// As the person says it, without an ending.
    pub name: String,
    pub place: Where,
    /// Takes the place of a file with this name. Only if the person said so. Otherwise the new one gets a number.
    pub replaces: bool,
}

#[derive(Default)]
struct Shared {
    /// From 0 to 1,000,000.
    done: AtomicU32,
    is_stopped: AtomicBool,
    /// openctrl ends, and nobody said that they do not want the video any more.
    is_cut_short: AtomicBool,
    result: Mutex<Option<Result<Saved, Trouble>>>,
    has_result: Condvar,
    /// The folder of the recording.
    recording: PathBuf,
}

impl Saving {
    pub fn start(job: Job) -> Result<Saving, Trouble> {
        ALL.start(job)
    }

    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        self.shared.done.load(Ordering::Relaxed) as f32 / WHOLE
    }

    /// Nothing is left of the file then, and the result is [`Trouble::Stopped`].
    pub fn stop(&self) {
        self.shared.is_stopped.store(true, Ordering::Relaxed);
    }

    /// The same as [`result`](Saving::result), but only once there is one. Others can look and stop it meanwhile.
    pub fn wait(&self) -> Result<Saved, Trouble> {
        let goes_on = |result: &mut Option<_>| result.is_none();
        let result = self
            .shared
            .has_result
            .wait_while(self.shared.result(), goes_on);
        let result = result.unwrap_or_else(PoisonError::into_inner);
        let failed = || Err(Trouble::Failed(NOT_SAVED.into())); // nobody gets here
        result.clone().unwrap_or_else(failed)
    }

    /// Nothing as long as it goes on. Then where the file is, and how to tell the person.
    pub fn result(&self) -> Option<Result<Saved, Trouble>> {
        self.shared.result().clone()
    }
}

const WHOLE: f32 = 1_000_000.0;

/// If a mistake in the code ends the thread, the person still hears that nothing was saved.
struct Ends(Arc<Shared>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.end(Err(Trouble::Failed(NOT_SAVED.into())));
    }
}

impl Shared {
    fn result(&self) -> MutexGuard<'_, Option<Result<Saved, Trouble>>> {
        self.result.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Only the first result counts.
    fn end(&self, result: Result<Saved, Trouble>) {
        self.result().get_or_insert(result);
        self.has_result.notify_all();
    }

    /// Until nothing is left of a half file, but not longer than this.
    fn wait_until(&self, limit: Instant) {
        let left = limit.saturating_duration_since(Instant::now());
        let goes_on = |result: &mut Option<_>| result.is_none();
        drop(
            self.has_result
                .wait_timeout_while(self.result(), left, goes_on),
        );
    }

    /// Say this after each picture, with how much is done from 0 to 1. Ends the work if the person stopped it.
    fn goes_on(&self, done: f32) -> Result<(), Trouble> {
        let done = (done.clamp(0.0, 1.0) * WHOLE) as u32;
        self.done.store(done, Ordering::Relaxed);
        match self.is_stopped.load(Ordering::Relaxed) {
            true => Err(Trouble::Stopped),
            false => Ok(()),
        }
    }
}

/// The work on one file. Say this after each picture.
struct Going<'a> {
    folder: &'a Path,
    shared: &'a Shared,
    looked: Instant,
}

impl Going<'_> {
    fn new<'a>(file: &'a Path, shared: &'a Shared) -> Going<'a> {
        Going {
            // Windows says it only of a folder.
            folder: file.parent().unwrap_or(file),
            shared,
            looked: Instant::now(),
        }
    }

    /// As [`Shared::goes_on`], and it also ends if somebody else fills the disk meanwhile.
    fn on(&mut self, done: f32) -> Result<(), Trouble> {
        self.shared.goes_on(done)?;
        if self.looked.elapsed() > LOOK_AT_THE_DISK {
            self.looked = Instant::now();
            if disk::room(self.folder).is_some_and(|it| it < LEAST_ROOM) {
                return Err(Trouble::NoRoom);
            }
        }
        Ok(())
    }
}

const LOOK_AT_THE_DISK: Duration = Duration::from_secs(1);
/// With less than this nobody begins, because the system needs some room for itself.
const LEAST_ROOM: u64 = 100 << 20;

fn save(job: &Job, shared: &Shared) -> Result<Saved, Trouble> {
    shared.goes_on(0.0)?;
    job.changes.understood(&job.recording.recorded)?;
    if job.changes.cuts(&job.recording.recorded).length().is_zero() {
        return Err(Trouble::Failed(NOTHING_LEFT.into()));
    }
    let beside = keep::beside(&job.place).map_err(in_words)?;
    // Without a note it can be saved all the same. Only the next start does not know of it then.
    let note = job.recording.begin_file(beside.path(), &job.name).ok();
    let saved = write(job, beside, shared);
    if saved.is_err()
        && shared.is_cut_short.load(Ordering::Relaxed)
        && let Some(note) = note
    {
        note.stays();
    }
    saved
}

/// Nothing is left of the half file when this comes back, whatever happened.
fn write(job: &Job, beside: Beside, shared: &Shared) -> Result<Saved, Trouble> {
    if disk::room(beside.folder()).is_some_and(|it| it < LEAST_ROOM) {
        return Err(Trouble::NoRoom);
    }
    let ending = match job.format {
        Format::Mp4 => "mp4",
        Format::Gif => "gif",
    };
    match job.format {
        Format::Mp4 => mp4::write(job, beside.path(), shared),
        Format::Gif => gif::write(job, beside.path(), shared),
    }?;
    // The person may have stopped it with the last picture.
    shared.goes_on(1.0)?;
    // It may take a moment, and then a pulled plug does no harm.
    disk::secure(beside.path())?;
    keep::put(beside, &job.name, ending, job.replaces).map_err(in_words)
}

/// Before openctrl ends, with the folder of all recordings: nothing is left of any half file when this comes back. Nobody has to hear of
/// it now, because the next start says it, see [`unfinished`].
pub fn end_all_savings(among: &Path) {
    /// A disk that needs longer is stuck. The next start takes the rest away.
    const AT_MOST: Duration = Duration::from_secs(5);
    ALL.end(among, AT_MOST);
}

/// For the start of openctrl, with the folder of all recordings: what was being saved when it ended, also after a crash. Takes away what
/// is left of that, and says each only once.
pub fn unfinished(among: &Path) -> Vec<Unfinished> {
    Recording::unfinished(among, keep::take_half_away)
}

/// Whether a file is being made of the recording in this folder. What the person has stopped already may take a moment to end.
pub(super) fn is_being_saved(recording: &Path) -> bool {
    /// It looks after every picture whether it has to end.
    const AT_MOST: Duration = Duration::from_secs(2);
    ALL.has(recording, AT_MOST)
}

/// How many bytes the file will have, roughly. For a GIF some of it is made and thrown away, so this can take a second and belongs on
/// a thread of its own.
pub fn about_how_large(job: &Job) -> Result<u64, Trouble> {
    job.changes.understood(&job.recording.recorded)?;
    match job.format {
        Format::Mp4 => mp4::about_how_large(job),
        Format::Gif => gif::about_how_large(job),
    }
}

/// The size that the pictures have to fit into. Nothing if they stay as large as they are.
fn smaller(size: Size, about: &About) -> Option<(u32, u32)> {
    let part = |side: u32, percent: u32| {
        let side = u64::from(side) * u64::from(percent) / 100;
        u32::try_from(side).unwrap_or(u32::MAX).max(1)
    };
    match size {
        Size::Usual => None,
        Size::Percent(it) => Some((part(about.width, it), part(about.height, it))),
        Size::Within(width, height) => Some((width, height)),
    }
}

const NOT_SAVED: &str = "The video could not be saved. Try it again";
const NOTHING_LEFT: &str = "Nothing is left of this video. Bring something back first";

/// What [`keep`] says is for the person already.
fn in_words(trouble: screen::Trouble) -> Trouble {
    match trouble {
        screen::Trouble::Failed(why) => Trouble::Failed(why),
        _ => Trouble::Failed(NOT_SAVED.into()),
    }
}
