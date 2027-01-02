//! YOLO mode and safe mode, as the person says it: between their commands, and while a task runs or a coding agent works.

use super::between::undoes_beside;
use super::{LocalEngine, Now, System, lock};
use crate::ending::{answer, hint};
use crate::job::Job;
use openctrl_core::task::End;
use openctrl_core::{
    AboutMode, Chosen, Meaning, Mode, Wish, about_mode, can_only_be_about_mode, chosen,
    speaks_of_a_mode,
};
use std::thread;
use std::time::SystemTime;

/// What to do instead of what the words look like. `corrects` says that they were not content right before: then a name alone can be
/// what they want instead.
pub(super) fn comes_first(wish: &Wish, meaning: &Meaning, corrects: bool) -> Option<Job> {
    let about = about_mode(wish).filter(|_| *meaning == Meaning::Unknown)?;
    let is_meant = !corrects || can_only_be_about_mode(wish);
    is_meant.then(|| Job::about_mode(wish.clone(), about))
}

/// What is wanted of the mode.
#[derive(Clone, Copy, PartialEq)]
enum What {
    Mode(AboutMode),
    /// "Undo that", right after they have chosen this one.
    WayBack(Mode),
}

/// What the words do while something runs or waits.
struct Change {
    what: What,
    /// The AI waits for an answer, and they are one as well.
    is_an_answer: bool,
}

impl Change {
    /// Nothing if they are only for whoever works here.
    fn of(wish: &Wish, chosen: Option<Chosen>, now: &Now) -> Option<Change> {
        let Now::Working(task) = now else {
            return None;
        };
        if let Some(Chosen::Mode(mode)) = chosen.filter(|_| undoes_beside(wish)) {
            let asks = task.says_above_the_question("").is_some();
            let is_heard = task.asks_for_words().is_none() && (asks || task.is_at_work());
            return is_heard.then_some(Change {
                what: What::WayBack(mode),
                is_an_answer: false,
            });
        }
        let about = about_mode(wish)?;
        let Some(question) = task.asks_for_words() else {
            let asks = task.says_above_the_question("").is_some();
            let about = match about {
                // Here it is about the question that they see.
                AboutMode::Unclear if asks => AboutMode::Set(Mode::Yolo),
                about => about,
            };
            return (asks || task.is_at_work()).then_some(Change {
                what: What::Mode(about),
                is_an_answer: false,
            });
        };
        // "Safe mode" can be what the camera shall have. It is no answer to "which Sam?".
        let is_a_name = matches!(about, AboutMode::Set(_)) && !speaks_of_a_mode(&question);
        (is_a_name || can_only_be_about_mode(wish)).then_some(Change {
            what: What::Mode(about),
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
        let mut now = lock(&self.task);
        let Some(Change { what, is_an_answer }) = Change::of(wish, now.chosen_beside(), &now.now)
        else {
            return false;
        };
        now.chose_beside = chosen(wish).map(|chosen| (SystemTime::now(), chosen));
        drop(now);
        let (tools, task) = (self.worker.tools.clone(), self.task.clone());
        // The settings are in a file, and the disk can take a moment.
        let does = move || {
            let text = match what {
                What::WayBack(chosen) => chosen.way_back(),
                What::Mode(about) => match tools.mode(about) {
                    Ok(mode) if about == AboutMode::Unclear => mode.is_on_and_how_to_change(),
                    Ok(mode) => format!("{} is on", mode.name()),
                    Err(problem) => problem.words(),
                },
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
