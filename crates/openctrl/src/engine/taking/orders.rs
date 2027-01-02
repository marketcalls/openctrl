//! What the editor does not understand, the AI turns into orders for it: one question, only with words, and the costs count like
//! those of a task. What the answer means is for the editor to find out, which does nothing else with it than what a person could say.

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
use openctrl_ui::AskedOfEditor;

pub(super) struct Orders<'a> {
    pub asked: &'a AskedOfEditor,
    /// The person has heard that the limit of the day is reached, and wants it all the same.
    pub over_the_day: bool,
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
        if !self.over_the_day && budget.spent_today >= budget.per_day {
            return Ok(self.later(Outcome::TooExpensive, told, tools, face));
        }
        let AskedOfEditor {
            words,
            seen,
            things,
            marks,
        } = self.asked;
        let meter = Meter::new(&*ai, tools, 0.0);
        let answer = Asked::new(words, seen, things, marks).ask(&meter, tools.thinks(), signal);
        meter.count(); // the service may have told more by now
        Ok(match answer {
            Ok(orders) => goes_on(ForStudio::Orders(orders)),
            Err(AiTrouble::Stopped) => super::ends(Outcome::Stopped),
            Err(why) => self.later(Outcome::AiFailed(why), told, tools, face),
        })
    }

    /// "Go on" asks once more.
    fn later(&self, why: Outcome, told: &Told, tools: &dyn Tools, face: &Face) -> Ended {
        let limit = ending::dollars(tools.budget().per_day);
        let over_the_day = self.over_the_day || why == Outcome::TooExpensive;
        let command = Command {
            wanted: Wanted::Orders(self.asked.clone(), over_the_day),
            last: self.last.clone(),
        };
        let wish = Wish::from(told.words.as_deref().unwrap_or(&self.asked.words));
        Ended {
            job: Some(Job::picture(wish, command)),
            ..ended(ending::scene(why, None, face.progress().clone(), &limit))
        }
    }
}
