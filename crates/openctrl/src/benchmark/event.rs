//! What is told, as the runner of the benchmark reads it. An event has only places for numbers, fixed words and the name of the
//! model, so nothing that was typed, shown or said can get into one.

use super::stopwatch::{Call, FirstStep, in_ms};
use openctrl_core::ai::{AiTrouble, Usage};
use openctrl_core::decisions::{Deciding, DecisionsFrom};
use openctrl_core::screen::Trouble;
use openctrl_core::task::{Decided, Outcome};
use serde_json::{Value, json};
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
    AiCall {
        model: String,
        used: Usage,
        call: Call,
    },
    /// Who decided in a task of the AI, and what a decision model did in it. Directly before the end.
    Decided {
        way: Deciding,
        from: Option<DecisionsFrom>,
        decided: Decided,
    },
    /// The AI let openctrl wait until some words are there. In vain if they did not come.
    Waited { time: Duration, in_vain: bool },
    Finished {
        outcome: &'static str,
        /// A saved task did it, without the AI.
        from_memory: bool,
        /// The costs of the last request can come a little later than the end.
        ago: Duration,
        /// Nothing if openctrl did nothing on the screen.
        first: Option<FirstStep>,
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
            Event::Decided { .. } => "decided",
            Event::Waited { .. } => "waited",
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
            Event::AiCall { model, used, call } => format!(
                r#""model":{},"sent_tokens":{},"known_tokens":{},"received_tokens":{},"dollars":{},"waited_ms":{},"only_done":{}"#,
                Value::from(model.as_str()),
                used.sent_tokens,
                used.known_tokens,
                used.received_tokens,
                Value::from(used.dollars),
                in_ms(call.waited),
                call.only_done,
            ),
            Event::Decided { way, from, decided } => format!(
                r#""way":{},"from":{},"questions":{},"ms":{},"sure":{},"pressed":{},"held_back":{},"wrong":{},"trouble":{},"sent_tokens":{},"received_tokens":{},"dollars":{}"#,
                json!(way),
                json!(from),
                decided.questions,
                in_ms(decided.took),
                decided.sure,
                decided.pressed,
                decided.held_back,
                decided.wrong,
                decided.trouble.is_some(),
                decided.usage.sent_tokens,
                decided.usage.received_tokens,
                Value::from(decided.usage.dollars),
            ),
            Event::Waited { time, in_vain } => {
                format!(r#""ms":{},"in_vain":{in_vain}"#, in_ms(*time))
            }
            Event::Finished {
                outcome,
                from_memory,
                ago,
                first,
            } => {
                let first = first.map_or(Value::Null, |first| first.json());
                format!(
                    r#""outcome":"{outcome}","from_memory":{from_memory},"ago_ms":{},"first":{first}"#,
                    ago.as_millis()
                )
            }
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
