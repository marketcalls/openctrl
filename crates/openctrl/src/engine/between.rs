//! What the person says while a task runs.

use super::{JUST_DONE, LocalEngine, Now, System, Task, lock, takes_back};
use crate::ending::{answer, hint};
use openctrl_core::screen::Signal;
use openctrl_core::short::Short;
use openctrl_core::slides::surely_goes_back;
use openctrl_core::task::{End, Outcome};
use openctrl_core::{
    AboutDeciding, Action, Chosen, Wish, about_deciding, can_only_be_about_deciding, touch,
};
use openctrl_ui::Engine;
use std::thread;
use std::time::SystemTime;

impl<S: System> LocalEngine<S> {
    /// Returns whether it was for the task. Otherwise it is a command of its own.
    pub(super) fn hears_between(&self, wish: &Wish) -> bool {
        if wish.ends_the_work() || lock(&self.task).names_an_agent_to_stop(wish) {
            self.press(Action::Stop); // also if it has just ended by itself: then that is what they wanted, too
            return true;
        }
        if wish.short() == Some(Short::Afresh) && self.is_working() {
            self.press(Action::Stop);
            let mut task = lock(&self.task);
            task.wish = None;
            task.forget();
            return true;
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
        if added {
            task.chose_beside = None; // "undo that" is about the task again
            if let Some(all) = &mut task.wish {
                all.add(wish);
            }
        }
        added
    }

    /// "Use AI only" and "what are you using?" are no part of the order, and an AI that heard them would do something else. The task goes on
    /// as it began, and what they chose counts from the next one on. "And sort first" is for the task. Right after such a choice, "undo
    /// that" takes it back.
    pub(super) fn decides_otherwise(&self, wish: &Wish) -> bool {
        let about = about_deciding(wish).filter(|_| can_only_be_about_deciding(wish));
        let mut now = lock(&self.task);
        let undoes = || undoes_beside(wish);
        let takes_back = || undoes() && now.chosen_beside() == Some(Chosen::Way);
        let about = about.or_else(|| takes_back().then_some(AboutDeciding::AsBefore));
        let Some(about) = about else {
            return false;
        };
        if !matches!(&now.now, Now::Working(buttons) if buttons.is_at_work()) {
            return false;
        }
        let is_new = about.is_a_choice() && about != AboutDeciding::AsBefore;
        now.chose_beside = is_new.then(|| (SystemTime::now(), Chosen::Way));
        drop(now);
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

/// "Undo that" beside a task, if they have just chosen something. "Put it back" can be for the task.
pub(super) fn undoes_beside(wish: &Wish) -> bool {
    touch::takes_back(wish.in_english()) || surely_goes_back(wish)
}

impl Task {
    /// What they chose about openctrl itself while the last task ran, if they said nothing else since. What a coding agent has done since
    /// is newer.
    pub(super) fn chosen_beside(&self) -> Option<Chosen> {
        let (since, chosen) = self.chose_beside?;
        let is_recent = since.elapsed().is_ok_and(|ago| ago < JUST_DONE);
        (is_recent && !self.agent_did_after(since)).then_some(chosen)
    }
}
