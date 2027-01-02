//! The decision model is asked while the person still speaks, like the AI. What it picks is pressed only when the sentence is over, and
//! only if the words and the list are still the same. Otherwise it is asked again.

use openctrl_core::ai::{
    AiTrouble, DecisionModel, DecisionRequest, Goal, LONGEST_DECISION, Pick, Picked, Sorted, Sure,
    Usage, Who,
};
use openctrl_core::decisions::DecisionsFrom;
use openctrl_core::screen::{Signal, Trouble};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The early question was sent a moment before this one was ready. If it is even later, it is no gain.
const MOST: Duration = Duration::from_millis(150);
/// Stop counts so quickly.
const LOOK: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, PartialEq)]
enum Question {
    Press(Goal),
    Who,
}

/// What was asked, and where.
#[derive(Clone, Copy, PartialEq)]
struct Put(Question, DecisionsFrom);

#[derive(Clone, Copy)]
struct Answer {
    /// Only if it was asked for that.
    who: Option<Sure<Who>>,
    pick: Sure<Pick>,
    usage: Usage,
}

impl Question {
    fn ask(
        self,
        model: &dyn DecisionModel,
        request: &DecisionRequest,
        signal: &Signal,
    ) -> Result<Answer, AiTrouble> {
        Ok(match self {
            Question::Press(goal) => {
                let Picked { pick, usage } = model.pick(request, goal, signal)?;
                let who = None;
                Answer { who, pick, usage }
            }
            Question::Who => {
                let Sorted { who, pick, usage } = model.sort(request, signal)?;
                let who = Some(who);
                Answer { who, pick, usage }
            }
        })
    }
}

/// The one question that was put before the sentence was over.
#[derive(Default)]
pub struct Early {
    asked: Mutex<Asked>,
    news: Condvar,
}

#[derive(Default)]
enum Asked {
    #[default]
    NotYet,
    Waits(Put, DecisionRequest),
    Answered(Put, DecisionRequest, Result<Answer, AiTrouble>),
    /// The task has the answer, and pays for it.
    Taken,
    /// Nobody wants it any more, or the task knows that there was no answer. The early look pays for it.
    Over,
}

impl Early {
    fn now(&self) -> MutexGuard<'_, Asked> {
        lock(&self.asked)
    }

    /// Whether this is the first question, and somebody still wants to know.
    fn begins(&self, put: Put, request: &DecisionRequest) -> bool {
        let mut asked = self.now();
        let is_first = matches!(*asked, Asked::NotYet);
        if is_first {
            *asked = Asked::Waits(put, request.clone());
            self.news.notify_all();
        }
        is_first
    }

    fn hears(&self, answer: Result<Answer, AiTrouble>) {
        let mut asked = self.now();
        *asked = match std::mem::take(&mut *asked) {
            Asked::Waits(put, request) => Asked::Answered(put, request, answer),
            other => other,
        };
        self.news.notify_all();
    }

    /// From now on, nobody gets it. Whether the task has it, and so pays for it.
    pub fn is_over(&self) -> bool {
        let mut asked = self.now();
        let has_task = matches!(*asked, Asked::Taken);
        if !has_task {
            *asked = Asked::Over;
        }
        has_task
    }

    /// Waits for it if it is still on its way. Nothing if it was asked something else, another source, or not in time. How sure it has
    /// to be is different for each source. Only a trouble counts for all of them: the AI has begun then, and nobody asks once more.
    fn takes(
        &self,
        put: Put,
        request: &DecisionRequest,
        signal: &Signal,
    ) -> Option<Result<Answer, AiTrouble>> {
        let begin = Instant::now();
        let mut asked = self.now();
        loop {
            let longest = match &*asked {
                Asked::NotYet => MOST,
                Asked::Waits(was, sent) if *was == put && is_same(sent, request) => {
                    LONGEST_DECISION
                }
                Asked::Answered(was, sent, answer)
                    if (*was == put || was.0 == put.0 && answer.is_err())
                        && is_same(sent, request) =>
                {
                    let answer = answer.clone().map(|it| it.now_in(sent, request));
                    // What a question costs comes with its answer, so the task knows nothing of it behind a trouble.
                    *asked = match answer {
                        Ok(_) => Asked::Taken,
                        Err(_) => Asked::Over,
                    };
                    return Some(answer);
                }
                _ => return None,
            };
            if signal.check() == Err(Trouble::Stopped) {
                return Some(Err(AiTrouble::Stopped));
            }
            if begin.elapsed() >= longest {
                // If it begins now, it is too late for this task.
                if matches!(*asked, Asked::NotYet) {
                    *asked = Asked::Over;
                }
                return None;
            }
            let (next, _) =
                (self.news.wait_timeout(asked, LOOK)).unwrap_or_else(PoisonError::into_inner);
            asked = next;
        }
    }
}

impl Answer {
    /// Each look gives the controls other numbers.
    fn now_in(self, sent: &DecisionRequest, request: &DecisionRequest) -> Answer {
        let now = |pick| match pick {
            Pick::Press(control) => {
                let mut sent = sent.controls.iter();
                let at = sent.position(|it| it.control == control);
                let entry = at.and_then(|at| request.controls.get(at));
                entry.map_or(Pick::Nothing, |entry| Pick::Press(entry.control))
            }
            other => other,
        };
        Answer {
            pick: self.pick.map(now),
            ..self
        }
    }
}

/// The same list in the same order, and the same that was done. What the person said is compared by whoever knows their words, because
/// a translation comes only at the end.
fn is_same(sent: &DecisionRequest, request: &DecisionRequest) -> bool {
    let texts = |it: &DecisionRequest| -> Vec<_> {
        it.controls.iter().map(|entry| entry.text.clone()).collect()
    };
    sent.done == request.done && texts(sent) == texts(request)
}

/// For the early look: asks once, and keeps the answer for the task.
pub struct Aside {
    pub model: Arc<dyn DecisionModel>,
    pub early: Arc<Early>,
    /// Of the early look. A second question is the end of it.
    pub signal: Signal,
}

impl Aside {
    fn ask(
        &self,
        question: Question,
        request: &DecisionRequest,
        signal: &Signal,
    ) -> Result<Answer, AiTrouble> {
        if !self.early.begins(Put(question, self.from()), request) {
            self.signal.stop();
            return Err(AiTrouble::Stopped);
        }
        let answer = question.ask(&*self.model, request, signal);
        self.early.hears(answer.clone());
        answer
    }
}

impl DecisionModel for Aside {
    fn from(&self) -> DecisionsFrom {
        self.model.from()
    }

    fn pick(
        &self,
        request: &DecisionRequest,
        goal: Goal,
        signal: &Signal,
    ) -> Result<Picked, AiTrouble> {
        let Answer { pick, usage, .. } = self.ask(Question::Press(goal), request, signal)?;
        // With "AI and decisions together", the task finds out who was first. Here, the AI goes on thinking.
        let pick = match goal {
            Goal::Next => pick,
            Goal::Whole => Sure::new(Pick::Nothing, 0.0),
        };
        Ok(Picked { pick, usage })
    }

    fn sort(&self, request: &DecisionRequest, signal: &Signal) -> Result<Sorted, AiTrouble> {
        let Answer { who, pick, usage } = self.ask(Question::Who, request, signal)?;
        let who = who.unwrap_or(Sure::new(Who::Ai, 0.0));
        Ok(Sorted { who, pick, usage })
    }

    fn used(&self) -> Usage {
        self.model.used()
    }
}

/// For the task: the early answer if it fits, and then the model itself.
pub struct Known {
    model: Arc<dyn DecisionModel>,
    /// Nothing once it was looked at.
    early: Mutex<Option<Arc<Early>>>,
    /// By the early question, if the task has its answer.
    used: Mutex<Usage>,
}

impl Known {
    pub fn new(model: Arc<dyn DecisionModel>, early: Arc<Early>) -> Known {
        Known {
            model,
            early: Mutex::new(Some(early)),
            used: Mutex::default(),
        }
    }

    fn ask(
        &self,
        question: Question,
        request: &DecisionRequest,
        signal: &Signal,
    ) -> Result<Answer, AiTrouble> {
        let early = lock(&self.early).take();
        let put = Put(question, self.from());
        let answer = early.and_then(|early| early.takes(put, request, signal));
        match answer {
            Some(Ok(answer)) => {
                *lock(&self.used) = answer.usage;
                Ok(answer)
            }
            Some(trouble) => trouble,
            None => question.ask(&*self.model, request, signal),
        }
    }
}

impl DecisionModel for Known {
    fn from(&self) -> DecisionsFrom {
        self.model.from()
    }

    fn pick(
        &self,
        request: &DecisionRequest,
        goal: Goal,
        signal: &Signal,
    ) -> Result<Picked, AiTrouble> {
        let Answer { pick, usage, .. } = self.ask(Question::Press(goal), request, signal)?;
        Ok(Picked { pick, usage })
    }

    fn sort(&self, request: &DecisionRequest, signal: &Signal) -> Result<Sorted, AiTrouble> {
        let Answer { who, pick, usage } = self.ask(Question::Who, request, signal)?;
        let who = who.unwrap_or(Sure::new(Who::Ai, 0.0));
        Ok(Sorted { who, pick, usage })
    }

    fn used(&self) -> Usage {
        self.model.used() + *lock(&self.used)
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
pub mod fake;
