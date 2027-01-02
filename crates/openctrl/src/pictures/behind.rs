//! Which pictures somebody changes in the editor right now, while the library still has them as they were. Something may have been hidden
//! in one of them a moment ago.

use openctrl_core::album::Id;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

/// The editor keeps everything in a pause, and after ten seconds if there is none. A large picture on a slow disk needs a little more.
const LONGEST: Duration = Duration::from_secs(15);

const NOT_YET: &str = "I could not keep what was done with this picture last, so it may still show what you have hidden.\n\
                       Open it in the editor, and use it from there.";

#[derive(Default)]
pub struct Behind {
    ids: Mutex<Vec<Id>>,
    changed: Condvar,
}

impl Behind {
    pub fn are(&self, ids: Vec<Id>) {
        *self.ids.lock().unwrap_or_else(PoisonError::into_inner) = ids;
        self.changed.notify_all();
    }

    /// Until the library has everything of this one.
    pub fn waits_for(&self, id: &Id) -> Result<(), String> {
        self.waits(id, LONGEST)
    }

    fn waits(&self, id: &Id, longest: Duration) -> Result<(), String> {
        let ids = self.ids.lock().unwrap_or_else(PoisonError::into_inner);
        let is_behind = |ids: &mut Vec<Id>| ids.contains(id);
        let waited = self
            .changed
            .wait_timeout_while(ids, longest, is_behind)
            .unwrap_or_else(PoisonError::into_inner);
        match waited.1.timed_out() {
            true => Err(NOT_YET.into()),
            false => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn nobody_gets_a_picture_as_it_was_before_the_last_change() {
        let id = |text| Id::read(text).unwrap();
        let (open, other) = (id("2027-01-01-104207"), id("2027-01-01-104208"));
        let behind = Arc::new(Behind::default());
        behind.are(vec![open.clone()]);
        assert_eq!(behind.waits_for(&other), Ok(()));
        let why = behind.waits(&open, Duration::from_millis(10)).unwrap_err();
        assert!(why.contains("may still show"), "{why}");
        let keeps = thread::spawn({
            let behind = behind.clone();
            move || behind.are(Vec::new())
        });
        assert_eq!(behind.waits_for(&open), Ok(()));
        keeps.join().unwrap();
    }
}
