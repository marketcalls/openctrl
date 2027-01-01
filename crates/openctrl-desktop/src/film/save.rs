//! Makes a file of a recording as the person has cut it: an MP4, a moving GIF, or one picture.

use super::Trouble;
use crate::video::{Picture, Reader};
use openctrl_core::film::{Changes, Format, Millis, Recording, Size, Trail};
use openctrl_picture::film::{Canvas, Overlay};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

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
    /// Nothing may have this name yet. [`keep`](crate::keep) finds one.
    pub file: PathBuf,
}

#[derive(Default)]
struct Shared {
    /// From 0 to 1,000,000.
    done: AtomicU32,
    is_stopped: AtomicBool,
    result: Mutex<Option<Result<(), Trouble>>>,
}

impl Saving {
    pub fn start(job: Job) -> Result<Saving, Trouble> {
        let shared = Arc::new(Shared::default());
        let work = {
            let shared = shared.clone();
            move || {
                let result = save(&job, &shared);
                let mut all = shared.result.lock().unwrap_or_else(PoisonError::into_inner);
                *all = Some(result);
            }
        };
        let thread = thread::Builder::new().name("saving a video".into());
        thread
            .spawn(work)
            .map_err(|why| Trouble::Failed(why.to_string()))?;
        Ok(Saving { shared })
    }

    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        self.shared.done.load(Ordering::Relaxed) as f32 / WHOLE
    }

    /// Nothing is left of the file then, and the result is [`Trouble::Stopped`].
    pub fn stop(&self) {
        self.shared.is_stopped.store(true, Ordering::Relaxed);
    }

    /// Nothing as long as it goes on.
    pub fn result(&self) -> Option<Result<(), Trouble>> {
        let result = self.shared.result.lock();
        result.unwrap_or_else(PoisonError::into_inner).clone()
    }
}

const WHOLE: f32 = 1_000_000.0;

impl Shared {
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

/// The file gets its name only when it is complete, and nothing stays of one that is not.
fn save(job: &Job, shared: &Shared) -> Result<(), Trouble> {
    if job.file.exists() {
        return Err(crate::video::Trouble::Exists.into());
    }
    let mut unfinished = job.file.clone().into_os_string();
    unfinished.push(UNFINISHED);
    let unfinished = PathBuf::from(unfinished);
    let _ = fs::remove_file(&unfinished); // one from before a crash
    let done = shared
        .goes_on(0.0)
        .and_then(|()| match job.format {
            Format::Mp4 => mp4(job, &unfinished, shared),
            Format::Gif => gif(job, &unfinished, shared),
        })
        // The person may have stopped it with the last picture.
        .and_then(|()| shared.goes_on(1.0))
        .and_then(|()| Ok(fs::rename(&unfinished, &job.file)?));
    if done.is_err() {
        let _ = fs::remove_file(&unfinished); // it may never have been there
    }
    done
}

const UNFINISHED: &str = ".unfinished";

/// The pictures of [`Overlay::finish`], and both sounds in one track, each with its own loudness. Written with
/// [`Pace::Patient`](crate::video::Pace::Patient).
fn mp4(_: &Job, _: &std::path::Path, _: &Shared) -> Result<(), Trouble> {
    Err(Trouble::Failed(NOT_YET.into()))
}

/// The same pictures without the sounds, and fewer of them.
fn gif(_: &Job, _: &std::path::Path, _: &Shared) -> Result<(), Trouble> {
    Err(Trouble::Failed(NOT_YET.into()))
}

const NOT_YET: &str = "openctrl cannot save a video as a file yet. The recording itself is kept";

/// What one sees at this moment of the recording, in full size. It reads the files, so not on the UI thread.
pub fn picture_at(
    recording: &Recording,
    changes: &Changes,
    at: Millis,
) -> Result<Picture, Trouble> {
    let mut picture = Reader::open(&recording.screen())?.picture_at(at.into())?;
    let trail = Arc::new(Trail::read(&recording.pointer()));
    let (width, height) = (picture.width, picture.height);
    let canvas = Canvas::new(width, height, &mut picture.pixels);
    let mut canvas = canvas.ok_or(crate::video::Trouble::Unreadable)?;
    Overlay::new(&recording.recorded, trail).finish(changes, at, &mut canvas, None);
    Ok(picture)
}
