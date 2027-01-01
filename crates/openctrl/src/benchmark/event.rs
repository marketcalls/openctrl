//! What is told, as the runner of the benchmark reads it. An event has only places for numbers, fixed words and the name of the
//! model, so nothing that was typed, shown or said can get into one.

use openctrl_core::ai::{AiTrouble, Usage};
use openctrl_core::screen::Trouble;
use openctrl_core::task::Outcome;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

pub type Tell = Arc<dyn Fn(&Event) + Send + Sync>;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Directly before anything is done on the screen.
    Acted,
    /// It waits, because the person speaks, said "wait", or works in another window.
    Paused,
    Question {
        number: u64,
        /// From the safety rules. Otherwise only the person knows the answer.
        safety: bool,
    },
    /// What the program said, as openctrl understood it.
    Answered { number: u64, yes: bool },
    /// One request has ended.
    AiCall { model: String, used: Usage },
    Finished {
        outcome: &'static str,
        /// A saved task did it, without the AI.
        from_memory: bool,
        /// The costs of the last request can come a little later than the end.
        ago: Duration,
    },
}

impl Event {
    pub fn name(&self) -> &'static str {
        match self {
            Event::Acted => "acted",
            Event::Paused => "paused",
            Event::Question { .. } => "question",
            Event::Answered { .. } => "answered",
            Event::AiCall { .. } => "ai_call",
            Event::Finished { .. } => "finished",
        }
    }

    /// The rest of a JSON object.
    pub fn more(&self) -> String {
        match self {
            Event::Acted | Event::Paused => String::new(),
            Event::Question { number, safety } => {
                format!(r#""number":{number},"safety":{safety}"#)
            }
            Event::Answered { number, yes } => format!(r#""number":{number},"yes":{yes}"#),
            Event::AiCall { model, used } => format!(
                r#""model":{},"sent_tokens":{},"known_tokens":{},"received_tokens":{},"dollars":{}"#,
                Value::from(model.as_str()),
                used.sent_tokens,
                used.known_tokens,
                used.received_tokens,
                Value::from(used.dollars),
            ),
            Event::Finished {
                outcome,
                from_memory,
                ago,
            } => format!(
                r#""outcome":"{outcome}","from_memory":{from_memory},"ago_ms":{}"#,
                ago.as_millis()
            ),
        }
    }
}

/// The word for it. What the AI or an app said about it stays here.
pub fn outcome(how: &Outcome) -> &'static str {
    match how {
        Outcome::Done(_) => "done",
        Outcome::Said(_) => "said",
        Outcome::Stopped
        | Outcome::Stuck(Trouble::Stopped)
        | Outcome::AiFailed(AiTrouble::Stopped) => "stopped",
        Outcome::Refused => "refused",
        Outcome::Stuck(_) => "stuck",
        Outcome::TooLong => "too_long",
        Outcome::TooExpensive => "too_expensive",
        Outcome::AiFailed(_) => "ai_failed",
    }
}
