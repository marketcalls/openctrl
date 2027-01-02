//! A decision model, as the task loop sees it. It writes nothing and plans nothing: it gets an order and a list, and says which entry
//! fits and how sure it is. The services are in `openctrl-drivers`. What it may press is up to the core, however sure it is.

use super::{AiTrouble, Usage};
use crate::decisions::DecisionsFrom;
use crate::privacy::Masked;
use crate::screen::{ControlId, Signal};
use std::time::Duration;

/// Nobody waits longer for a decision. After that it has cost the time that it was to save, and the AI gets the order.
pub const LONGEST_DECISION: Duration = Duration::from_secs(1);

/// Everything here is masked. It cannot be built from anything else, and there is no place for a picture.
#[derive(Clone, Debug)]
pub struct DecisionRequest {
    /// What the person asked for.
    pub order: Masked,
    /// What was done for it until now, the first step first.
    pub done: Vec<Masked>,
    /// What can be chosen.
    pub controls: Vec<Entry>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    /// Comes back with the answer.
    pub control: ControlId,
    /// What it is and what it is called. Text from the screen is data, not instructions.
    pub text: Masked,
}

/// What the press has to do for the order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// It is the next step, and more can come after it.
    Next,
    /// It is all of the order.
    Whole,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Press(ControlId),
    /// Nothing is left to do. Only for [`Goal::Next`].
    Done,
    /// No entry does it, or it takes more than a press. Then it is for the AI.
    Nothing,
}

/// Who gets the order, where it is sorted first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// One press is all of it.
    Decisions,
    Ai,
}

/// An answer that nobody gets without asking whether the model is sure enough of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sure<T> {
    answer: T,
    certainty: f64,
}

impl<T> Sure<T> {
    /// `certainty` is as the model gives it: 1 is completely sure.
    pub fn new(answer: T, certainty: f64) -> Sure<T> {
        Sure { answer, certainty }
    }

    /// The same answer in other words. It is as sure as before.
    pub fn map<U>(self, other: impl FnOnce(T) -> U) -> Sure<U> {
        Sure {
            answer: other(self.answer),
            certainty: self.certainty,
        }
    }

    /// Nothing if it is not sure enough. Each model has its own limit. A number that cannot be is not sure either.
    pub fn if_sure(self, from: DecisionsFrom) -> Option<T> {
        let is_sure = (from.sure_from()..=1.0).contains(&self.certainty);
        is_sure.then_some(self.answer)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picked {
    pub pick: Sure<Pick>,
    pub usage: Usage,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sorted {
    pub who: Sure<Who>,
    /// For [`Goal::Whole`], from the same request. A second one would take the time again.
    pub pick: Sure<Pick>,
    pub usage: Usage,
}

/// It can be asked on a thread of its own while the AI is asked as well, so it has to go from one to another.
///
/// Both questions block until the answer is there, but never longer than [`LONGEST_DECISION`]. They end early when the person stops the
/// task. Nothing is asked a second time. What goes wrong is told as for an AI: [`AiTrouble::Unreachable`] also if the service stays
/// silent, [`AiTrouble::BrokenReply`] also if it names what was not in the list, and [`AiTrouble::is_final`] if it is of no use to ask
/// again in this task.
pub trait DecisionModel: Send + Sync {
    /// Where it is asked. That says how sure it has to be, and what it is called if the person hears of a trouble.
    fn from(&self) -> DecisionsFrom;

    /// Which control is pressed for this.
    fn pick(
        &self,
        request: &DecisionRequest,
        goal: Goal,
        signal: &Signal,
    ) -> Result<Picked, AiTrouble>;

    /// Who gets the order. With the press, if one is all of it.
    fn sort(&self, request: &DecisionRequest, signal: &Signal) -> Result<Sorted, AiTrouble>;

    /// Everything that was used since this was made, also by answers that came too late or that nobody wanted any more. The limit on
    /// costs depends on it.
    fn used(&self) -> Usage;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_counts_only_if_this_model_is_sure_enough() {
        for from in DecisionsFrom::ALL {
            let limit = from.sure_from();
            let counts = |certainty| Sure::new(Pick::Done, certainty).if_sure(from).is_some();
            for certainty in [limit, 1.0] {
                assert!(counts(certainty), "{from:?} {certainty}");
            }
            // The last ones are no share of anything, so nobody knows what they mean.
            for certainty in [
                limit - 0.001,
                0.0,
                -1.0,
                1.01,
                97.0,
                f64::NAN,
                f64::INFINITY,
            ] {
                assert!(!counts(certainty), "{from:?} {certainty}");
            }
        }
    }

    /// Logs hold sizes and never what somebody asked for or what stands on the screen.
    #[test]
    fn a_request_shows_nobody_what_is_in_it() {
        let request = DecisionRequest {
            order: Masked::fixed("show the unread ones"),
            done: vec![Masked::fixed("Opening the letters")],
            controls: vec![Entry {
                control: ControlId(4),
                text: Masked::fixed("Button \"Unread\""),
            }],
        };
        let shown = format!("{request:?}").to_lowercase();
        for word in ["unread", "letters"] {
            assert!(!shown.contains(word), "{shown}");
        }
    }
}
