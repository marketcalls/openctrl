//! YOLO mode and safe mode, as the person says it: between their commands, and while a task runs or a coding agent works.

use super::{JUST_DONE, LocalEngine, Now, System, Task, lock};
use crate::ending::{answer, hint};
use crate::job::Job;
use openctrl_core::task::End;
use openctrl_core::touch;
use openctrl_core::{AboutMode, Meaning, Mode, Wish, about_mode, can_only_be_about_mode};
use std::sync::Mutex;
use std::thread;

/// What to do instead of what the words look like. `corrects` says that they were not content right before: then a name alone can be
/// what they want instead.
pub(super) fn comes_first(
    wish: &Wish,
    meaning: &Meaning,
    corrects: bool,
    task: &Mutex<Task>,
) -> Option<Job> {
    match meaning {
        Meaning::Unknown => {
            let about = about_mode(wish)?;
            let is_meant = !corrects || can_only_be_about_mode(wish);
            is_meant.then(|| Job::about_mode(wish.clone(), about))
        }
        // The key for it would take back something else in the app in front.
        Meaning::Touch(_) if touch::takes_back(wish.in_english()) => {
            let chosen = lock(task).mode_chosen_last()?;
            Some(Job::tells_the_way_back(wish.clone(), chosen))
        }
        _ => None,
    }
}

impl<S: System> LocalEngine<S> {
    /// No AI and no agent hears these words, because neither can change the mode. What runs goes on, and the mode counts from its next
    /// step. A question that waits stays: to have no more of them is not yet a yes to this one.
    pub(super) fn changes_the_mode(&self, wish: &Wish) -> bool {
        let Some(about) = about_mode(wish) else {
            return false;
        };
        let is_for_it = |now: &Now| match now {
            Now::Working(it) => it.is_at_work() || it.says_above_the_question("").is_some(),
            _ => false,
        };
        if !is_for_it(&lock(&self.task).now) {
            return false;
        }
        let (tools, task) = (self.worker.tools.clone(), self.task.clone());
        // The settings are in a file, and the disk can take a moment.
        let does = move || {
            let text = match tools.mode(about) {
                Ok(mode) => format!("{} is on", mode.name()),
                Err(problem) => problem.words(),
            };
            let task = lock(&task);
            task.show(match &task.now {
                Now::Working(buttons) => {
                    let above = format!("{text}. This one still needs a yes or a no.");
                    let asks = buttons.says_above_the_question(&above);
                    asks.unwrap_or_else(|| buttons.says_between(text))
                }
                // It has ended meanwhile.
                _ => hint(answer(&text, None), &End::Answered(text.clone().into())),
            });
        };
        thread::Builder::new().spawn(does).is_ok()
    }
}

impl Task {
    /// The mode, if they chose one right before. In the apps, nothing was done then.
    fn mode_chosen_last(&self) -> Option<Mode> {
        let last = self.before.last()?;
        let is_it = last.is_within(JUST_DONE) && !last.wrote;
        match about_mode(&last.earlier.wish).filter(|_| is_it)? {
            AboutMode::Set(mode) => Some(mode),
            AboutMode::Which => None,
        }
    }
}
