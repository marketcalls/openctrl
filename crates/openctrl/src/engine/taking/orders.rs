//! What the editor or the window for cutting does not understand, the AI turns into orders for it: one question, only with words, and the
//! costs count like those of a task. What the answer means is for that window to find out, which does nothing else with it than what a
//! person could say.

use super::{Command, Last, Wanted, ended, goes_on};
use crate::ending::{self, Problem};
use crate::face::Face;
use crate::job::{Ended, Job, Meter, Tools, no_ai};
use openctrl_core::ai::AiTrouble;
use openctrl_core::editor::Asked;
use openctrl_core::safety::Told;
use openctrl_core::screen::Signal;
use openctrl_core::task::Outcome;
use openctrl_core::{ForStudio, Wish};
use openctrl_ui::{AskedOfEditor, AskedOfFilm};

/// Who wants orders, and what the AI hears of it.
#[derive(Clone)]
pub(in crate::engine) enum Asks {
    Editor(AskedOfEditor),
    Cutting(AskedOfFilm),
}

impl Asks {
    fn words(&self) -> &str {
        match self {
            Asks::Editor(asked) => &asked.words,
            Asks::Cutting(asked) => &asked.words,
        }
    }

    /// Without anything private.
    fn masked(&self) -> Asked {
        match self {
            Asks::Editor(asked) => {
                let AskedOfEditor {
                    words,
                    seen,
                    things,
                    marks,
                } = asked;
                Asked::new(words, seen, things, marks)
            }
            Asks::Cutting(AskedOfFilm { words, seen }) => Asked::about_video(words, seen),
        }
    }

    fn gets(&self, orders: String) -> ForStudio {
        match self {
            Asks::Editor(_) => ForStudio::Orders(orders),
            Asks::Cutting(_) => ForStudio::OrdersForVideo(orders),
        }
    }
}

pub(super) struct Orders<'a> {
    pub asked: &'a Asks,
    /// Dollars that the person allowed in addition.
    pub more: f64,
    pub last: &'a Last,
}

impl Orders<'_> {
    pub fn ask(
        &self,
        told: &Told,
        tools: &dyn Tools,
        face: &Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
    ) -> Result<Ended, Problem> {
        let ai = tools.ai()?.ok_or_else(no_ai)?;
        // Nothing on the computer changes, so without the keys there are still the button and the word for it.
        let _watch = tools.watch(signal).ok();
        begins(false);
        let budget = tools.budget();
        let over = budget.spent_today - budget.per_day;
        if over >= self.more {
            let more = over.max(0.0) + budget.per_command;
            return Ok(self.later(Outcome::TooExpensive, more, told, tools, face));
        }
        let meter = Meter::new(&*ai, None, tools, 0.0);
        let answer = self.asked.masked().ask(&meter, tools.thinks(), signal);
        meter.count(); // the service may have told more by now
        Ok(match answer {
            Ok(orders) => goes_on(self.asked.gets(orders)),
            Err(AiTrouble::Stopped) => super::ends(Outcome::Stopped),
            Err(why) => self.later(Outcome::AiFailed(why), self.more, told, tools, face),
        })
    }

    /// "Go on" asks once more.
    fn later(&self, why: Outcome, more: f64, told: &Told, tools: &dyn Tools, face: &Face) -> Ended {
        let costs = format!("${:.2}", tools.budget().per_command);
        let command = Command {
            wanted: Wanted::Orders(self.asked.clone(), more),
            last: self.last.clone(),
        };
        let wish = Wish::from(told.words.as_deref().unwrap_or(self.asked.words()));
        Ended {
            job: Some(Job::picture(wish, command)),
            ..ended(ending::scene(why, None, face.progress().clone(), &costs))
        }
    }
}
