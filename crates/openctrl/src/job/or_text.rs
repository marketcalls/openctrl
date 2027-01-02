//! What openctrl answers or sets by itself, and what could also be something else: right after a text the next words to write, after a
//! question of the AI the answer, and "choose AI only" something on the screen.

use super::{AtOnce, Ended, Job, Tools};
use crate::ending::Problem;
use crate::face::Face;
use crate::services::AboutAi;
use openctrl_core::screen::Signal;
use openctrl_core::task::Outcome;
use openctrl_core::touch::Typed;
use openctrl_core::{AboutDeciding, Chosen, Wish, about_deciding, can_only_be_about_deciding};
use std::time::Duration;

/// Later, nobody answers a question that the AI asked.
pub(super) const STILL_ASKED: Duration = Duration::from_secs(5 * 60);

impl Job {
    /// `answer` is what comes out.
    pub fn sum(wish: Wish, answer: String) -> Job {
        Job::at_once_or(wish, AtOnce::Sum(answer))
    }

    /// Writes it, or does it. Nothing if the AI has to do it. "Type the total is", and after a breath "12 plus 30".
    pub(super) fn or_text(
        &mut self,
        does: &dyn Fn() -> Result<Outcome, Problem>,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Option<Ended>, Problem> {
        let (before, wish) = (typed.clone(), self.fresh.clone());
        if let Some(last) = typed.take()
            && let Some(ended) = self.perhaps_text(last, tools, face, signal, begins, typed)?
        {
            return Ok(Some(ended));
        }
        // A sentence before it waited as well, and together they are more than this.
        if self.fresh != wish {
            return Ok(None);
        }
        // Nothing came behind the text, so they can still go on with it.
        *typed = before;
        Ok(Some(self.over(does()?, tools)))
    }

    /// What they say about how openctrl decides. Nothing if it is for the AI.
    pub(super) fn decides(
        &mut self,
        about: AboutDeciding,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Option<Ended>, Problem> {
        if !tools.may_mean(about) {
            return Ok(None);
        }
        let does = || {
            begins(false);
            tools.decide(about, signal)
        };
        let is_clear = about == AboutDeciding::AsBefore
            || self.fresh.as_ref().is_some_and(can_only_be_about_deciding);
        if is_clear {
            return Ok(Some(self.over(does()?, tools)));
        }
        let last = self.earlier.last();
        if last.is_some_and(|last| last.ago < STILL_ASKED && last.end.asks()) {
            return Ok(None); // "AI only" is the answer
        }
        self.or_text(&does, tools, face, signal, begins, typed)
    }

    /// "Choose decisions first": nothing on the screen has that name, so they mean the way.
    pub(super) fn names_a_way(
        &mut self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Option<Ended>, Problem> {
        match (&self.local, self.fresh.as_ref().and_then(about_deciding)) {
            (Some((AtOnce::Touch(_), _)), Some(about)) => {
                self.decides(about, tools, face, signal, begins, typed)
            }
            _ => Ok(None),
        }
    }

    /// They want back what was on before they chose this. Nobody knows here which mode was on before, so for that they only hear how.
    pub fn takes_choice_back(wish: Wish, chosen: Chosen) -> Job {
        match chosen {
            Chosen::Way => Job::about_ai(wish, AboutAi::Decide(AboutDeciding::AsBefore)),
            Chosen::Mode(mode) => Job::at_once_or(wish, AtOnce::WayBack(mode)),
        }
    }
}
