//! What the person says while a task runs.

use super::{LocalEngine, Now, System, lock, takes_back};
use crate::ending::{answer, hint};
use openctrl_core::screen::Signal;
use openctrl_core::short::Short;
use openctrl_core::task::{End, Outcome};
use openctrl_core::{Action, Itself, Wish, about_itself};
use openctrl_ui::Engine;
use std::thread;

impl<S: System> LocalEngine<S> {
    /// Returns whether it was for the task, or for openctrl itself. Otherwise it is a command of its own.
    pub(super) fn hears_between(&self, wish: &Wish) -> bool {
        match wish.short() {
            Some(Short::Stop) => {
                self.press(Action::Stop); // if it has just ended by itself, that is what they wanted, too
                return true;
            }
            Some(Short::Afresh) if self.is_working() => {
                self.press(Action::Stop);
                let mut task = lock(&self.task);
                task.wish = None;
                task.forget();
                return true;
            }
            _ if self.decides_otherwise(wish) => return true,
            _ => {}
        }
        let mut task = lock(&self.task);
        let taken_back = takes_back(wish).then(|| task.all_that_waits()).flatten();
        let with_that = taken_back.map(|mut all| {
            all.add(wish);
            all
        });
        let wish = with_that.as_ref().unwrap_or(wish);
        let added = matches!(&task.now, Now::Working(buttons) if buttons.add(wish));
        if added && with_that.is_some() {
            task.next.clear();
        }
        if added && let Some(all) = &mut task.wish {
            all.add(wish);
        }
        added
    }

    /// "Use AI only" and "what are you using?" are no part of the order, and an AI that heard them would do something else. The task goes on
    /// as it began, and what they chose counts from the next one on.
    fn decides_otherwise(&self, wish: &Wish) -> bool {
        let Some(Itself::Decide(about)) = about_itself(wish, &[]) else {
            return false;
        };
        match &lock(&self.task).now {
            Now::Working(buttons) if buttons.is_at_work() => buttons.press(Action::Resume),
            _ => return false,
        }
        let (tools, task) = (self.worker.tools.clone(), self.task.clone());
        // A key has to be tried first, and that can take a moment.
        let does = move || {
            let text = match tools.decide(about, &Signal::default()) {
                Ok(Outcome::Said(text) | Outcome::Done(text)) => text,
                Ok(_) => return,
                Err(problem) => problem.words(),
            };
            let task = lock(&task);
            task.show(match &task.now {
                Now::Working(buttons) => buttons.says_between(text),
                _ => hint(answer(&text, None), &End::Answered(text.clone().into())),
            });
        };
        thread::Builder::new().spawn(does).is_ok()
    }
}
