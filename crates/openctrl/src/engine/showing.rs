//! "Show it" at the end of an order: the window in which it ended comes to the front, for somebody who works elsewhere by then.

use super::{LocalEngine, System, lock};
use crate::job::Job;

impl<S: System> LocalEngine<S> {
    pub(super) fn has_a_window_to_show(&self) -> bool {
        lock(&self.task).ended_in.is_some()
    }

    pub(super) fn shows_it(&self) {
        let mut task = lock(&self.task);
        let (Some(window), Some(show)) = (task.ended_in.take(), task.show.clone()) else {
            return;
        };
        let number = task.makes_room(&"show it".into(), show);
        task.wish = None; // this is no order, so "undo that" is still about the one before
        drop(task);
        self.worker.work(&self.task, number, Job::shows(window));
    }
}
