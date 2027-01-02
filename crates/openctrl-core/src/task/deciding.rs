//! Puts one question to a decision model, on a thread of its own. So nobody waits for a service that hangs, and the AI can be asked at
//! the same moment.

use crate::ai::{
    AiTrouble, DecisionModel, DecisionRequest, Goal, LONGEST_DECISION, Pick, Usage, Who,
};
use crate::screen::Signal;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::{Duration, Instant};

/// So quickly it is noticed that the person said stop or "wait".
const NOTICED: Duration = Duration::from_millis(10);
/// A service that ends by itself in time says better what was wrong.
const GRACE: Duration = Duration::from_millis(100);
const TOO_SLOW: &str = "The service for decisions did not answer in time.";
const NOT_ASKED: &str = "The service for decisions could not be asked.";

/// What a decision model did for a task, in numbers, and why it is not asked any more.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decided {
    pub questions: u32,
    /// How long openctrl waited for the answers, all together.
    pub took: Duration,
    /// So often it was sure which control is pressed.
    pub sure: u32,
    pub pressed: u32,
    /// It was sure, and what it chose is only for the AI.
    pub held_back: u32,
    /// It was sure, and that was nothing in the list, or its press changed nothing.
    pub wrong: u32,
    /// Then the AI did the task as always.
    pub trouble: Option<AiTrouble>,
    /// It is a part of `Report::usage`.
    pub usage: Usage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Question {
    Press(Goal),
    /// Who gets the order, with the press if one is all of it.
    Who,
}

/// Nothing if the decision model is not sure, or if it says that the order is for the AI.
type Answer = Result<Option<Pick>, AiTrouble>;

/// A question that is under way.
pub(super) struct Asked {
    answers: Receiver<Answer>,
    since: Instant,
    signal: Signal,
}

impl Asked {
    /// `then` hears the answer on the thread of the question.
    pub(super) fn new(
        model: &Arc<dyn DecisionModel>,
        request: DecisionRequest,
        question: Question,
        signal: &Signal,
        then: impl FnOnce(&Answer) + Send + 'static,
    ) -> Asked {
        let (tell, answers) = channel();
        let (model, signal) = (model.clone(), signal.for_a_part());
        let asked = Asked {
            answers,
            since: Instant::now(),
            signal: signal.clone(),
        };
        let asks = move || {
            let answer = answer(&*model, &request, question, &signal);
            then(&answer);
            // Nobody may be waiting any more.
            let _ = tell.send(answer);
        };
        // Without a thread, the channel ends at once, and that is told as a trouble.
        let _ = thread::Builder::new().name("decision".into()).spawn(asks);
        asked
    }

    /// Waits for it, but never longer than a decision may take, whatever the service does. `Stopped` if the person wants it to
    /// stop or wait.
    pub(super) fn answer(self, signal: &Signal) -> Answer {
        let end = self.since + LONGEST_DECISION + GRACE;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let answer = self.answers.recv_timeout(left.min(NOTICED));
            if signal.check().is_err() {
                self.signal.stop();
                return Err(AiTrouble::Stopped);
            }
            match answer {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(AiTrouble::Other(NOT_ASKED.into()));
                }
                Err(RecvTimeoutError::Timeout) if left.is_zero() => {
                    self.signal.stop();
                    return Err(AiTrouble::Unreachable(TOO_SLOW.into()));
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    /// The answer, if it is there already. Otherwise nobody wants it any more.
    pub(super) fn end(self) -> Option<Answer> {
        self.signal.stop();
        self.answers.try_recv().ok()
    }

    pub(super) fn since(&self) -> Instant {
        self.since
    }
}

fn answer(
    model: &dyn DecisionModel,
    request: &DecisionRequest,
    question: Question,
    signal: &Signal,
) -> Answer {
    let from = model.from();
    Ok(match question {
        Question::Press(goal) => model.pick(request, goal, signal)?.pick.if_sure(from),
        Question::Who => {
            let sorted = model.sort(request, signal)?;
            let is_for_it = sorted.who.if_sure(from) == Some(Who::Decisions);
            sorted.pick.if_sure(from).filter(|_| is_for_it)
        }
    })
}

/// Who of two was first. The other one comes too late, also if both come at the same moment.
#[derive(Clone, Default)]
pub(super) struct First(Arc<AtomicU8>);

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Racer {
    Ai = 1,
    Decisions = 2,
}

impl First {
    const NOBODY: u8 = 0;

    /// Whether this one is the first, or becomes it now.
    pub(super) fn is(&self, racer: Racer) -> bool {
        let racer = racer as u8;
        let was = self
            .0
            .compare_exchange(First::NOBODY, racer, Ordering::SeqCst, Ordering::SeqCst);
        was.is_ok() || was == Err(racer)
    }

    pub(super) fn was(&self, racer: Racer) -> bool {
        self.0.load(Ordering::SeqCst) == racer as u8
    }
}

#[cfg(test)]
mod tests {
    use super::super::fake::{decides, decides_nothing, leaves_it_to_the_ai, picks};
    use super::*;
    use crate::ai::Entry;
    use crate::decisions::DecisionsFrom;
    use crate::privacy::Masked;
    use crate::screen::ControlId;

    const FROM: DecisionsFrom = DecisionsFrom::Gemini;

    fn request() -> DecisionRequest {
        DecisionRequest {
            order: Masked::fixed("only the unread ones"),
            done: vec![],
            controls: vec![Entry {
                control: ControlId(7),
                text: Masked::fixed("tab \"Unread\""),
            }],
        }
    }

    fn ask(model: &Arc<dyn DecisionModel>, question: Question, signal: &Signal) -> Asked {
        Asked::new(model, request(), question, signal, |_| {})
    }

    #[test]
    fn only_what_it_is_sure_of_comes_back() {
        let says = [
            picks("Unread", 0.99),
            picks("Unread", 0.5),
            picks("Unread", 0.99),
            leaves_it_to_the_ai(0.99),
            decides_nothing(AiTrouble::KeyRefused),
        ];
        let model: Arc<dyn DecisionModel> = decides(FROM, says);
        let signal = Signal::default();
        let press = Ok(Some(Pick::Press(ControlId(7))));
        for (question, expected) in [
            (Question::Press(Goal::Next), press.clone()),
            (Question::Press(Goal::Whole), Ok(None)),
            (Question::Who, press),
            (Question::Who, Ok(None)),
            (Question::Who, Err(AiTrouble::KeyRefused)),
        ] {
            assert_eq!(ask(&model, question, &signal).answer(&signal), expected);
        }
    }

    /// Its own limit of time is only its promise.
    #[test]
    fn nobody_waits_for_a_service_that_hangs() {
        let hangs = picks("Unread", 0.99).after(Duration::from_secs(20));
        let model: Arc<dyn DecisionModel> = decides(FROM, [hangs]);
        let (signal, began) = (Signal::default(), Instant::now());
        let answer = ask(&model, Question::Who, &signal).answer(&signal);
        assert!(
            matches!(answer, Err(AiTrouble::Unreachable(_))),
            "{answer:?}"
        );
        // With much room, because a test runs on a busy computer, too.
        assert!(began.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn stop_and_wait_end_the_question() {
        for stops in [false, true] {
            let slow = picks("Unread", 0.99).after(Duration::from_secs(20));
            let model: Arc<dyn DecisionModel> = decides(FROM, [slow]);
            let signal = Signal::default();
            let asked = ask(&model, Question::Who, &signal);
            match stops {
                true => signal.stop(),
                false => signal.pause(),
            }
            assert_eq!(asked.answer(&signal), Err(AiTrouble::Stopped));
        }
    }

    #[test]
    fn only_one_of_two_is_first() {
        for (one, other) in [(Racer::Ai, Racer::Decisions), (Racer::Decisions, Racer::Ai)] {
            let first = First::default();
            assert!(first.is(one) && !first.is(other) && first.is(one));
        }
    }
}
