//! The apps that are here, for the model that listens. Finding them takes a moment, so it happens in the background, and nobody has
//! to wait with speaking.

use openctrl_core::App;
use openctrl_core::spoken::names_to_hear;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// Whoever installs an app speaks its name soon.
const OLD: Duration = Duration::from_secs(120);

pub struct Names {
    find: fn() -> Vec<App>,
    found: Arc<Mutex<Vec<App>>>,
    since: Option<Instant>,
}

impl Names {
    pub fn new(find: fn() -> Vec<App>) -> Names {
        Names {
            find,
            found: Arc::default(),
            since: None,
        }
    }

    pub fn apps(&self) -> Vec<App> {
        lock(&self.found).clone()
    }

    /// What was found last. If that was long ago, it looks again for the next time.
    pub fn now(&mut self, sites: &[String]) -> Vec<String> {
        // Before the next look begins, because that one can be done at once.
        let names = names_to_hear(sites, &lock(&self.found));
        if self.since.is_none_or(|since| since.elapsed() >= OLD) {
            self.since = Some(Instant::now());
            let (find, found) = (self.find, self.found.clone());
            // Without a thread the names are only understood less often.
            let _ = thread::Builder::new().spawn(move || {
                let apps = find();
                *lock(&found) = apps;
            });
        }
        names
    }
}

fn lock(found: &Mutex<Vec<App>>) -> MutexGuard<'_, Vec<App>> {
    found.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static LOOKS: AtomicUsize = AtomicUsize::new(0);

    fn find() -> Vec<App> {
        let look = LOOKS.fetch_add(1, Ordering::SeqCst);
        let name = ["Paint Kettle", "Sound Fox"][look.min(1)];
        vec![App {
            name: name.into(),
            path: "/Applications/x.app".into(),
        }]
    }

    fn after_a_while(names: &mut Names, sites: &[String], expected: &[&str]) {
        let begin = Instant::now();
        while names.now(sites) != expected {
            assert!(begin.elapsed() < Duration::from_secs(20), "{expected:?}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn nobody_waits_for_the_names_and_new_apps_are_noticed() {
        let sites = ["openkettle.in".to_string()];
        let mut names = Names::new(find);
        after_a_while(&mut names, &sites, &["openkettle", "Paint Kettle"]);
        for _ in 0..20 {
            names.now(&sites);
        }
        thread::sleep(Duration::from_millis(20));
        assert_eq!(LOOKS.load(Ordering::SeqCst), 1, "not for every sentence");
        names.since = Instant::now().checked_sub(OLD);
        assert_eq!(names.now(&sites), ["openkettle", "Paint Kettle"]);
        after_a_while(&mut names, &sites, &["openkettle", "Sound Fox"]);
        assert_eq!(LOOKS.load(Ordering::SeqCst), 2);
    }
}
