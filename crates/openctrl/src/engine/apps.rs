//! Which apps this computer has.

use super::{LocalEngine, Now, System, Task, lock};
use openctrl_core::App;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// After this time an app may have been added or removed.
const FOUND_IS_OLD: Duration = Duration::from_secs(30);

/// The apps on this computer. Looking for them takes a moment, so it happens in the background.
#[derive(Default)]
pub(super) struct Apps {
    found: Mutex<Option<Found>>,
    arrived: Condvar,
}

#[derive(Clone)]
struct Found {
    known: Arc<Known>,
    since: Instant,
}

#[derive(Default)]
pub(super) struct Known {
    pub apps: Vec<App>,
    /// The one of them that the person has chosen for web pages.
    pub browser: Option<App>,
}

impl Apps {
    fn get(&self) -> Option<Found> {
        lock(&self.found).clone()
    }

    /// Only for a thread that may stand still.
    pub fn wait(&self) -> Arc<Known> {
        let mut found = lock(&self.found);
        loop {
            if let Some(found) = &*found {
                return found.known.clone();
            }
            let waited = self.arrived.wait(found);
            found = waited.unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// Begins with the command as soon as the first search is over. Until then it counts as work: it can be stopped, and what the person
    /// says next takes its place.
    pub fn once_known(
        self: Arc<Self>,
        task: Arc<Mutex<Task>>,
        number: u64,
        start: impl FnOnce(&Known) + Send + 'static,
    ) {
        {
            let mut task = lock(&task);
            if task.number != number {
                return;
            }
            task.now = Now::Waiting;
        }
        std::thread::spawn(move || {
            let known = self.wait();
            let is_wanted = lock(&task).number == number;
            if is_wanted {
                start(&known);
            }
        });
    }

    fn set(&self, known: Arc<Known>) {
        *lock(&self.found) = Some(Found {
            known,
            since: Instant::now(),
        });
        self.arrived.notify_all();
    }
}

impl<S: System> LocalEngine<S> {
    pub(super) fn find_apps(&self) {
        let (system, apps) = (self.system.clone(), self.apps.clone());
        std::thread::spawn(move || {
            let installed = system.installed();
            apps.set(Arc::new(Known {
                browser: system.browser(&installed),
                apps: installed,
            }));
        });
    }

    /// The apps found last. If that was long ago, it looks again for the next time.
    pub(super) fn known_apps(&self) -> Option<Arc<Known>> {
        let found = self.apps.get()?;
        if found.since.elapsed() > FOUND_IS_OLD {
            self.apps.set(found.known.clone()); // so that the next letter does not start a second search
            self.find_apps();
        }
        Some(found.known)
    }
}
