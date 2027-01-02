//! YOLO mode and safe mode, as the person says it between their commands.

use super::{AtOnce, Ended, Job, Tools};
use crate::ending::Problem;
use crate::face::Face;
use openctrl_core::screen::Signal;
use openctrl_core::task::Outcome;
use openctrl_core::touch::Typed;
use openctrl_core::{AboutMode, Mode, Wish, can_only_be_about_mode, speaks_of_a_mode};
use std::time::Duration;

/// Later, nobody answers a question that the AI asked.
const STILL_ASKED: Duration = Duration::from_secs(5 * 60);

impl Job {
    pub fn about_mode(wish: Wish, about: AboutMode) -> Job {
        Job::at_once_or(wish, AtOnce::Mode(about))
    }

    /// They want to take back that they chose this one. Nobody knows here whether it was on before already.
    pub fn tells_the_way_back(wish: Wish, chosen: Mode) -> Job {
        Job::at_once_or(wish, AtOnce::WayBack(chosen))
    }

    /// Nothing if the words are for the AI. "Safe mode" alone can also be the next words of the text that they dictate, or the answer
    /// to a question of the AI.
    pub(super) fn mode(
        &mut self,
        about: AboutMode,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Option<Ended>, Problem> {
        if !self.fresh.as_ref().is_some_and(can_only_be_about_mode) {
            let last = self.earlier.last();
            let last = last.filter(|last| last.ago < STILL_ASKED && last.end.asks());
            // "Safe mode" is no answer to "anything else?", and "no more questions" is one.
            if last.is_some_and(|it| about == AboutMode::Unclear || speaks_of_a_mode(it.end.text()))
            {
                return Ok(None);
            }
            let (before, wish) = (typed.clone(), self.fresh.clone());
            if let Some(last) = typed.take()
                && let Some(ended) = self.perhaps_text(last, tools, face, signal, begins, typed)?
            {
                return Ok(Some(ended));
            }
            if self.fresh != wish {
                return Ok(None);
            }
            // Nothing came behind the text, so they can still go on with it.
            *typed = before;
        }
        begins(false);
        let outcome = Outcome::Said(tools.mode(about)?.is_on());
        Ok(Some(self.over(outcome, tools)))
    }
}
