//! A pretend decision model. It gives prepared answers, and each one has its price.

use super::lock;
use openctrl_core::ai::{
    AiTrouble, DecisionModel, DecisionRequest, Goal, Pick, Picked, Sorted, Sure, Usage, Who,
};
use openctrl_core::decisions::DecisionsFrom;
use openctrl_core::screen::{ControlId, Signal, Trouble};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub enum Says {
    /// The control with this name, completely sure.
    Press(&'static str),
    Done,
    NotSure,
    Fails(AiTrouble),
}

/// What all models of one test share.
#[derive(Default)]
pub struct Decisions {
    pub says: Mutex<VecDeque<Says>>,
    /// The order of each question.
    pub asked: Mutex<Vec<String>>,
    /// Which source had to answer it, and with which key.
    pub with: Mutex<Vec<(DecisionsFrom, String)>>,
    /// So long it thinks.
    pub takes: Mutex<Duration>,
    /// Nobody can reach the service.
    pub is_offline: Mutex<bool>,
    /// The service does not take these keys.
    pub refuses: Mutex<Vec<String>>,
}

impl Decisions {
    pub fn saying(says: impl IntoIterator<Item = Says>) -> Arc<Decisions> {
        Arc::new(Decisions {
            says: Mutex::new(says.into_iter().collect()),
            ..Decisions::default()
        })
    }

    pub fn questions(&self) -> usize {
        lock(&self.asked).len()
    }

    /// Whether the service answers somebody with this key.
    pub fn lets_in(&self, key: &str) -> Result<(), AiTrouble> {
        if *lock(&self.is_offline) {
            return Err(AiTrouble::NoInternet);
        }
        match lock(&self.refuses).iter().any(|it| it == key) {
            true => Err(AiTrouble::KeyRefused),
            false => Ok(()),
        }
    }
}

/// A new one for each task, as the app makes them.
pub struct FakeModel {
    from: DecisionsFrom,
    key: String,
    decisions: Arc<Decisions>,
    questions: Mutex<u32>,
}

impl FakeModel {
    pub fn new(from: DecisionsFrom, key: &str, decisions: Arc<Decisions>) -> FakeModel {
        FakeModel {
            from,
            key: key.into(),
            decisions,
            questions: Mutex::default(),
        }
    }

    fn answer(&self, request: &DecisionRequest, signal: &Signal) -> Result<Sure<Pick>, AiTrouble> {
        // The real service asks nobody after a stop either, and on a busy computer this thread can begin long after one.
        if signal.check() == Err(Trouble::Stopped) {
            return Err(AiTrouble::Stopped);
        }
        *lock(&self.questions) += 1;
        lock(&self.decisions.asked).push(request.order.as_str().into());
        lock(&self.decisions.with).push((self.from, self.key.clone()));
        let end = Instant::now() + *lock(&self.decisions.takes);
        while Instant::now() < end {
            if signal.check().is_err() {
                return Err(AiTrouble::Stopped);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        self.decisions.lets_in(&self.key)?;
        let says = lock(&self.decisions.says).pop_front();
        let named = |name: &str| {
            let mut entries = request.controls.iter();
            entries.find(|entry| entry.text.as_str().contains(name))
        };
        match says.unwrap_or(Says::NotSure) {
            Says::Press(name) => {
                let control = named(name).map_or(ControlId(999), |entry| entry.control);
                Ok(Sure::new(Pick::Press(control), 1.0))
            }
            Says::Done => Ok(Sure::new(Pick::Done, 1.0)),
            Says::NotSure => Ok(Sure::new(Pick::Nothing, 0.0)),
            Says::Fails(trouble) => Err(trouble),
        }
    }
}

/// What one question costs: a cent.
const COST: Usage = Usage {
    sent_tokens: 100,
    known_tokens: 0,
    received_tokens: 1,
    dollars: Some(0.01),
};

impl DecisionModel for FakeModel {
    fn from(&self) -> DecisionsFrom {
        self.from
    }

    fn pick(
        &self,
        request: &DecisionRequest,
        _: Goal,
        signal: &Signal,
    ) -> Result<Picked, AiTrouble> {
        let pick = self.answer(request, signal)?;
        Ok(Picked { pick, usage: COST })
    }

    fn sort(&self, request: &DecisionRequest, signal: &Signal) -> Result<Sorted, AiTrouble> {
        let pick = self.answer(request, signal)?;
        Ok(Sorted {
            who: Sure::new(Who::Decisions, 1.0),
            pick,
            usage: COST,
        })
    }

    fn used(&self) -> Usage {
        let questions = *lock(&self.questions);
        (0..questions).fold(Usage::default(), |sum, _| sum + COST)
    }
}
