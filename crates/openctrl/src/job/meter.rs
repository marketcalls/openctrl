//! Counts what a task costs.

use super::Tools;
use openctrl_core::ai::{Ai, AiTrouble, DecisionModel, Reply, Request, Step, Usage};
use openctrl_core::screen::Signal;
use std::cell::Cell;
use std::ops::ControlFlow;
use std::sync::Arc;

/// Adds what a task costs to the day after every reply, because openctrl can quit before the task has ended.
pub struct Meter<'a> {
    ai: &'a dyn Ai,
    /// Nothing if the AI decides alone.
    decisions: Option<Arc<dyn DecisionModel>>,
    tools: &'a dyn Tools,
    /// Dollars of this task that are not on the bills of these two.
    before: f64,
    /// Dollars of this task that were added to the day.
    pub counted: Cell<f64>,
}

impl<'a> Meter<'a> {
    pub fn new(
        ai: &'a dyn Ai,
        decisions: Option<Arc<dyn DecisionModel>>,
        tools: &'a dyn Tools,
        counted: f64,
    ) -> Meter<'a> {
        let meter = Meter {
            ai,
            decisions,
            tools,
            before: 0.0,
            counted: Cell::new(counted),
        };
        let before = counted - meter.bills();
        Meter { before, ..meter }
    }

    fn bills(&self) -> f64 {
        let decisions = self.decisions.as_ref();
        let decisions = decisions.and_then(|model| model.used().dollars);
        self.ai.used().dollars.unwrap_or_default() + decisions.unwrap_or_default()
    }

    /// Always the difference to what was counted before, so that nothing counts twice. An estimate that was too high is taken
    /// back like this, too.
    pub fn count(&self) {
        let cost = self.before + self.bills();
        let new = cost - self.counted.replace(cost);
        if new != 0.0 {
            self.tools.spent(new);
        }
    }
}

impl Ai for Meter<'_> {
    fn ask(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        let reply = self.ai.ask(request, signal, each);
        self.count();
        reply
    }

    fn sees(&self) -> bool {
        self.ai.sees()
    }

    /// Only of the AI. Whoever asks the decision model counts that in the task itself.
    fn used(&self) -> Usage {
        self.ai.used()
    }
}
