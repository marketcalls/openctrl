//! "Stop", as far as it reaches a coding agent that thinks between two calls. Nothing of it runs then that a signal could end.

use super::{AGENT_THINKS, Now, Task};
use openctrl_core::Wish;
use openctrl_core::short::{Short, short};
use openctrl_core::spoken::plain_words;
use std::time::Instant;

impl Task {
    pub(super) fn has_agent(&self) -> bool {
        let mut agents = self.agents.values();
        agents.any(|agent| agent.is_within(AGENT_THINKS))
    }

    /// "Stop gamma", for an agent that calls itself "gamma-two" and has called a moment ago. "Stop the agent" is a [`Short::Stop`].
    pub(super) fn names_an_agent_to_stop(&self, wish: &Wish) -> bool {
        let agents = self.agents.values();
        let mut agents = agents.filter(|agent| agent.is_within(AGENT_THINKS));
        agents.any(|agent| {
            let name = agent.name.to_lowercase();
            let name: Vec<_> = name.split(|c: char| !c.is_alphanumeric()).collect();
            [&wish.words, wish.in_english()].into_iter().any(|text| {
                let words = plain_words(text);
                let rest = words.iter().filter(|word| !name.contains(&word.as_str()));
                let rest: Vec<_> = rest.map(String::as_str).collect();
                rest.len() < words.len() && short(&rest.join(" ")) == Some(Short::Stop)
            })
        })
    }

    /// All of them, if one may be about to go on: nobody can tell which one the person means. Gives back what to say then.
    pub(super) fn stops_the_agents(&mut self) -> Option<String> {
        if !self.has_agent() {
            return None;
        }
        self.agents_stopped = Some(Instant::now());
        let agents = std::mem::take(&mut self.agents).into_values();
        let mut names: Vec<_> = agents.map(|agent| agent.name).collect();
        names.sort_unstable();
        names.dedup();
        Some(match &names[..] {
            [name] => format!("Stopped. {name} does nothing more until you allow it"),
            _ => "Stopped. Your coding agents do nothing more until you allow them".into(),
        })
    }

    /// Whoever says "stop" or presses the button has seen that something works. If the last step of an agent ended in that moment, they
    /// still mean the agent. Gives back what to say then, and nothing if there is something else to stop.
    pub(super) fn stops_what_has_just_ended(&mut self) -> Option<String> {
        matches!(self.now, Now::Finished).then(|| self.stops_the_agents())?
    }
}
