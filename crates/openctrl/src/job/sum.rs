//! A sum that openctrl has worked out. Right after a text it can also be the next thing to write there: "type the total is", and
//! after a breath "12 plus 30".

use super::{AtOnce, Ended, Job, Tools};
use crate::ending::Problem;
use crate::face::Face;
use openctrl_core::Wish;
use openctrl_core::screen::Signal;
use openctrl_core::task::Outcome;
use openctrl_core::touch::Typed;

impl Job {
    /// `answer` is what comes out.
    pub fn sum(wish: Wish, answer: String) -> Job {
        Job::at_once_or(wish, AtOnce::Sum(answer))
    }

    /// Writes it, or says what comes out. Nothing if it is no sum, or if the AI has to do it.
    pub(super) fn sum_or_text(
        &mut self,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
        typed: &mut Option<Typed>,
    ) -> Result<Option<Ended>, Problem> {
        let Some((AtOnce::Sum(answer), _)) = &self.local else {
            return Ok(None);
        };
        let outcome = Outcome::Said(answer.clone());
        let (before, wish) = (typed.clone(), self.fresh.clone());
        if let Some(last) = typed.take()
            && let Some(ended) = self.perhaps_text(last, tools, face, signal, begins, typed)?
        {
            return Ok(Some(ended));
        }
        // A sentence before it waited as well, and together they are more than a sum.
        if self.fresh != wish {
            return Ok(None);
        }
        // Nothing came behind the text, so they can still go on with it.
        *typed = before;
        Ok(Some(self.over(outcome, tools)))
    }
}
