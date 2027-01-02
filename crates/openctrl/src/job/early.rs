//! The same task, up to what the AI would be asked first. For the time in which the person still speaks.

use super::{Job, Tools};
use crate::clip::NotYet;
use crate::draft::{OnlyLooks, StillSpeaks};
use crate::slides::OnlyTells;
use openctrl_core::ai::{Ai, DecisionModel};
use openctrl_core::hearing::Hears;
use openctrl_core::screen::Signal;
use openctrl_core::slides::Presenter;
use openctrl_core::task::{Computer, Worker};
use std::sync::Arc;

impl Job {
    /// Asks the AI what it would ask it first, as long as nothing else could come before that, and the decision model if the person
    /// wants one. Changes nothing.
    pub fn think_ahead(
        mut self,
        tools: &dyn Tools,
        ai: &dyn Ai,
        decisions: Option<Arc<dyn DecisionModel>>,
        signal: &Signal,
        computer: Computer,
    ) {
        let Some(wish) = &self.fresh else { return };
        let needs_no_ai = self.local.is_some()
            || self.own_microphone(tools).is_some()
            || tools.learned(&wish.words).is_some();
        let (false, Ok(desktop), Ok(rules)) = (needs_no_ai, tools.desktop(), tools.rules()) else {
            return;
        };
        self.rest.has_opened(self.opened);
        // The AI hears of it now as well, or it would be asked something else later. Nothing is recorded yet.
        let hears = tools.hears().map(|_| &NotYet as &dyn Hears);
        let slides = tools.slides().map(|it| OnlyTells(it.begins(None)));
        let mut worker = Worker {
            desktop: &mut OnlyLooks(desktop),
            ai,
            person: &mut StillSpeaks { asks: tools.asks() },
            judge: &|action, target, told| rules.judge(action, target, told),
            signal,
            budget: tools.budget(),
            computer,
            workshop: None, // what the AI writes waits until they have finished speaking
            hears,
            presenter: slides.as_ref().map(|it| it as &dyn Presenter),
            decisions,
        };
        worker.go_on(self.rest);
    }
}
