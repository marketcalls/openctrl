//! YOLO mode and safe mode, as the person says it: between their commands, and while a task runs or a coding agent works.

use super::{JUST_DONE, LocalEngine, Now, System, Task, lock};
use crate::ending::{answer, hint};
use crate::job::Job;
use openctrl_core::task::End;
use openctrl_core::touch;
use openctrl_core::{
    AboutMode, Meaning, Mode, Wish, about_mode, can_only_be_about_mode, speaks_of_a_mode,
};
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

/// What the words do while something runs or waits.
struct Change {
    about: AboutMode,
    /// The AI waits for an answer, and they are one as well.
    is_an_answer: bool,
}

impl Change {
    /// Nothing if they are only for whoever works here.
    fn of(wish: &Wish, now: &Now) -> Option<Change> {
        let about = about_mode(wish)?;
        let Now::Working(task) = now else {
            return None;
        };
        let Some(question) = task.asks_for_words() else {
            let asks = task.says_above_the_question("").is_some();
            let about = match about {
                // Here it is about the question that they see.
                AboutMode::Unclear if asks => AboutMode::Set(Mode::Yolo),
                about => about,
            };
            return (asks || task.is_at_work()).then_some(Change {
                about,
                is_an_answer: false,
            });
        };
        // "Safe mode" can be what the camera shall have. It is no answer to "which Sam?".
        let is_a_name = matches!(about, AboutMode::Set(_)) && !speaks_of_a_mode(&question);
        (is_a_name || can_only_be_about_mode(wish)).then_some(Change {
            about,
            // "Stop asking me" is also about what the AI asks right now.
            is_an_answer: about == AboutMode::Set(Mode::Yolo) && !speaks_of_a_mode(&wish.words),
        })
    }
}

impl<S: System> LocalEngine<S> {
    /// Neither the AI nor an agent can change the mode, so they do not hear these words, unless they are an answer as well. What runs
    /// goes on, and the mode counts from its next step. A question that waits stays: to have no more of them is not yet a yes to
    /// this one. Returns whether that was all that they wanted.
    pub(super) fn changes_the_mode(&self, wish: &Wish) -> bool {
        let Some(change) = Change::of(wish, &lock(&self.task).now) else {
            return false;
        };
        let (tools, task) = (self.worker.tools.clone(), self.task.clone());
        let Change {
            about,
            is_an_answer,
        } = change;
        // The settings are in a file, and the disk can take a moment.
        let does = move || {
            let text = match tools.mode(about) {
                Ok(mode) if about == AboutMode::Unclear => mode.is_on_and_how_to_change(),
                Ok(mode) => format!("{} is on", mode.name()),
                Err(problem) => problem.words(),
            };
            let task = lock(&task);
            let Now::Working(buttons) = &task.now else {
                // It has ended meanwhile.
                let end = End::Answered(text.clone().into());
                return task.show(hint(answer(&text, None), &end));
            };
            let waits_for_words = buttons.asks_for_words().is_some();
            if waits_for_words && is_an_answer {
                // The question is over in a moment, and must not come back to the screen. The next step shows this.
                buttons.says_between(text);
                return;
            }
            let above = match waits_for_words {
                true => text.clone(),
                false => format!("{text}. This one still needs a yes or a no."),
            };
            let asks = buttons.says_above_the_question(&above);
            task.show(asks.unwrap_or_else(|| buttons.says_between(text)));
        };
        thread::Builder::new().spawn(does).is_ok() && !is_an_answer
    }
}

impl Task {
    /// The mode, if they chose one right before. In the apps, nothing was done then.
    fn mode_chosen_last(&self) -> Option<Mode> {
        let last = self.before.last()?;
        let is_it = last.is_within(JUST_DONE) && !last.wrote;
        match about_mode(&last.earlier.wish).filter(|_| is_it)? {
            AboutMode::Set(mode) => Some(mode),
            AboutMode::Which | AboutMode::Unclear => None,
        }
    }
}
