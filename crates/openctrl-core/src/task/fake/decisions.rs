//! A pretend decision model. It gives prepared answers, also wrong ones that it is sure of, and troubles.

use super::world::stopped;
use crate::ai::{
    AiTrouble, DecisionModel, DecisionRequest, Goal, Pick, Picked, Sorted, Sure, Usage, Who,
};
use crate::decisions::DecisionsFrom;
use crate::screen::{ControlId, Signal};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// What one request costs, in dollars.
pub const DECISION_COSTS: f64 = 0.0001;

pub struct Decides {
    who: Who,
    /// The name of a control, or what else it chooses.
    pick: Result<&'static str, Pick>,
    certainty: f64,
    end: Result<(), AiTrouble>,
    /// So long it needs, unless somebody stops it.
    takes: Duration,
}

impl Decides {
    pub fn after(self, takes: Duration) -> Decides {
        Decides { takes, ..self }
    }
}

/// The first entry with this name. If there is none, a number that leads nowhere.
pub fn picks(name: &'static str, certainty: f64) -> Decides {
    Decides {
        who: Who::Decisions,
        pick: Ok(name),
        certainty,
        end: Ok(()),
        takes: Duration::ZERO,
    }
}

/// Says that nothing is left to do, or that no press does it.
pub fn picks_no_control(pick: Pick, certainty: f64) -> Decides {
    Decides {
        pick: Err(pick),
        ..picks("", certainty)
    }
}

/// The order is for the AI.
pub fn leaves_it_to_the_ai(certainty: f64) -> Decides {
    Decides {
        who: Who::Ai,
        ..picks_no_control(Pick::Nothing, certainty)
    }
}

pub fn decides_nothing(trouble: AiTrouble) -> Decides {
    Decides {
        end: Err(trouble),
        ..picks("", 0.0)
    }
}

pub struct FakeDecisions {
    pub from: DecisionsFrom,
    /// Each request takes the next one.
    says: Mutex<VecDeque<Decides>>,
    /// Every request as one text, with the goal if it was for a press.
    asked: Mutex<Vec<String>>,
}

pub fn decides<const N: usize>(from: DecisionsFrom, says: [Decides; N]) -> Arc<FakeDecisions> {
    Arc::new(FakeDecisions {
        from,
        says: Mutex::new(says.into()),
        asked: Mutex::default(),
    })
}

impl FakeDecisions {
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn answer(
        &self,
        request: &DecisionRequest,
        what: &str,
        signal: &Signal,
    ) -> Result<(Sure<Who>, Sure<Pick>), AiTrouble> {
        let lines = |texts: Vec<&str>| texts.join("\n");
        let entries = request.controls.iter().map(|entry| entry.text.as_str());
        self.asked.lock().unwrap().push(format!(
            "{what}\nORDER {}\nDONE {}\nCONTROLS {}",
            request.order.as_str(),
            lines(request.done.iter().map(|step| step.as_str()).collect()),
            lines(entries.collect()),
        ));
        if stopped(signal) {
            return Err(AiTrouble::Stopped);
        }
        let next = self.says.lock().unwrap().pop_front();
        let says = next.ok_or(AiTrouble::Other("No decision was prepared.".into()))?;
        let end = Instant::now() + says.takes;
        while Instant::now() < end {
            if stopped(signal) {
                return Err(AiTrouble::Stopped);
            }
            thread::sleep(Duration::from_millis(1));
        }
        says.end?;
        let named = |name: &str| {
            let mut entries = request.controls.iter();
            entries.find(|entry| entry.text.as_str().contains(name))
        };
        let pick = says.pick.map_or_else(
            |other| other,
            |name| Pick::Press(named(name).map_or(ControlId(999), |entry| entry.control)),
        );
        Ok((
            Sure::new(says.who, says.certainty),
            Sure::new(pick, says.certainty),
        ))
    }
}

impl DecisionModel for FakeDecisions {
    fn from(&self) -> DecisionsFrom {
        self.from
    }

    fn pick(
        &self,
        request: &DecisionRequest,
        goal: Goal,
        signal: &Signal,
    ) -> Result<Picked, AiTrouble> {
        let (_, pick) = self.answer(request, &format!("{goal:?}"), signal)?;
        let usage = costs(1);
        Ok(Picked { pick, usage })
    }

    fn sort(&self, request: &DecisionRequest, signal: &Signal) -> Result<Sorted, AiTrouble> {
        let (who, pick) = self.answer(request, "Who", signal)?;
        let usage = costs(1);
        Ok(Sorted { who, pick, usage })
    }

    /// A request costs something however it ended.
    fn used(&self) -> Usage {
        costs(self.asked.lock().unwrap().len())
    }
}

fn costs(requests: usize) -> Usage {
    let times = u32::try_from(requests).unwrap();
    Usage {
        sent_tokens: 100 * u64::from(times),
        dollars: Some(DECISION_COSTS * f64::from(times)),
        ..Usage::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::Entry;
    use crate::privacy::Masked;

    fn request() -> DecisionRequest {
        let entry = |number, text| Entry {
            control: ControlId(number),
            text: Masked::fixed(text),
        };
        DecisionRequest {
            order: Masked::fixed("only the unread ones"),
            done: vec![Masked::fixed("Opening Mail")],
            controls: vec![entry(4, "Button \"Write\""), entry(7, "Tab \"Unread\"")],
        }
    }

    /// The tests of the task loop rely on it.
    #[test]
    fn the_pretend_decision_model_says_what_was_prepared() {
        let from = DecisionsFrom::Gemini;
        let model = decides(
            from,
            [
                picks("Unread", 0.99),
                picks("Unread", 0.5),
                picks("Delete", 0.99),
                picks_no_control(Pick::Done, 0.99),
                leaves_it_to_the_ai(0.99),
                decides_nothing(AiTrouble::KeyRefused),
            ],
        );
        let (request, signal) = (request(), Signal::default());
        let next = || model.pick(&request, Goal::Next, &signal).unwrap();
        assert_eq!(next().pick.if_sure(from), Some(Pick::Press(ControlId(7))));
        assert_eq!(next().pick.if_sure(from), None, "it is not sure");
        let wrong = next().pick.if_sure(from);
        let in_the_list = |id: ControlId| request.controls.iter().any(|it| it.control == id);
        assert!(matches!(wrong, Some(Pick::Press(id)) if !in_the_list(id)));
        assert_eq!(next().pick.if_sure(from), Some(Pick::Done));
        let sorted = model.sort(&request, &signal).unwrap();
        assert_eq!(sorted.who.if_sure(from), Some(Who::Ai));
        assert_eq!(sorted.pick.if_sure(from), Some(Pick::Nothing));
        assert_eq!(
            model.pick(&request, Goal::Whole, &signal),
            Err(AiTrouble::KeyRefused)
        );
        signal.stop();
        assert_eq!(model.sort(&request, &signal), Err(AiTrouble::Stopped));
        let asked = model.asked();
        assert_eq!(asked.len(), 7);
        let text = "ORDER only the unread ones\nDONE Opening Mail\nCONTROLS Button \"Write\"\nTab \"Unread\"";
        assert_eq!(asked[0], format!("Next\n{text}"));
        assert_eq!(model.used(), costs(7), "also what came to nothing");
    }
}
