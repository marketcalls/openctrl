//! YOLO mode and safe mode, as the person says it between their commands.

use super::or_text::STILL_ASKED;
use super::{AtOnce, Ended, Job, Tools};
use crate::ending::Problem;
use crate::face::Face;
use openctrl_core::screen::Signal;
use openctrl_core::task::Outcome;
use openctrl_core::touch::Typed;
use openctrl_core::{AboutMode, Mode, Wish, can_only_be_about_mode, speaks_of_a_mode};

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
        let does = || {
            begins(false);
            Ok(Outcome::Said(tools.mode(about)?.is_on()))
        };
        if self.fresh.as_ref().is_some_and(can_only_be_about_mode) {
            return Ok(Some(self.over(does()?, tools)));
        }
        let last = self.earlier.last();
        let last = last.filter(|last| last.ago < STILL_ASKED && last.end.asks());
        // "Safe mode" is no answer to "anything else?", and "no more questions" is one.
        if last.is_some_and(|it| about == AboutMode::Unclear || speaks_of_a_mode(it.end.text())) {
            return Ok(None);
        }
        self.or_text(&does, tools, face, signal, begins, typed)
    }
}
