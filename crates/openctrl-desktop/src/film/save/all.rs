//! Everything that is being saved now. Nobody has to hold a [`Saving`], so without this list nobody would know of it when openctrl ends
//! or when somebody deletes the recording.

use super::{Ends, Job, Saving, Shared, Trouble, save};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

pub(super) static ALL: LazyLock<Arc<Savings>> = LazyLock::new(Arc::default);

#[derive(Default)]
pub(super) struct Savings {
    running: Mutex<Vec<Arc<Shared>>>,
}

impl Savings {
    fn running(&self) -> MutexGuard<'_, Vec<Arc<Shared>>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// On a thread of its own.
    pub fn start(self: &Arc<Savings>, job: Job) -> Result<Saving, Trouble> {
        let shared = Arc::new(Shared {
            recording: job.recording.folder().into(),
            ..Shared::default()
        });
        self.running().push(shared.clone());
        let listed = Listed(self.clone(), shared.clone());
        let ends = Ends(shared.clone());
        let work = move || {
            let _listed = listed;
            let result = save(&job, &ends.0);
            ends.0.end(result);
        };
        let thread = thread::Builder::new().name("saving a video".into());
        thread
            .spawn(work)
            .map_err(|why| Trouble::Failed(why.to_string()))?;
        Ok(Saving { shared })
    }

    /// Stops all of these recordings, and waits until nothing is left of their half files.
    pub fn end(&self, among: &Path, at_most: Duration) {
        let mut all = self.running().clone();
        all.retain(|it| it.recording.starts_with(among));
        for saving in &all {
            // What the person did not want any more is not missing afterwards.
            if !saving.is_stopped.load(Ordering::Relaxed) {
                saving.is_cut_short.store(true, Ordering::Relaxed);
            }
            saving.is_stopped.store(true, Ordering::Relaxed);
        }
        let limit = Instant::now() + at_most;
        for saving in all {
            saving.wait_until(limit);
        }
    }

    /// Whether one of them reads this recording. One that is stopped gets this long to end.
    pub fn has(&self, recording: &Path, at_most: Duration) -> bool {
        let all = self.running().clone();
        let limit = Instant::now() + at_most;
        all.iter().filter(|it| it.recording == recording).any(|it| {
            if it.is_stopped.load(Ordering::Relaxed) {
                it.wait_until(limit);
            }
            it.result().is_none()
        })
    }
}

/// Stands in the list until the thread has ended, whatever ended it.
struct Listed(Arc<Savings>, Arc<Shared>);

impl Drop for Listed {
    fn drop(&mut self) {
        self.0.running().retain(|it| !Arc::ptr_eq(it, &self.1));
    }
}
