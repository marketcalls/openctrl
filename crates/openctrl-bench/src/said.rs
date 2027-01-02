//! What openctrl reports about itself through `--events`, one line of JSON each. It holds numbers and never what was typed or
//! shown. The runner counts with it, but never takes its word for a result.

use crate::quick::Quick;
use crate::spent::FirstStep;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Said {
    /// Return was pressed, with so many characters in the field.
    Submitted { chars: usize },
    /// Directly before anything it does on the screen. The first one counts.
    Acted,
    /// It waits, because someone speaks or said "wait".
    Paused,
    /// It asks, and waits for the answer with the same number.
    Question {
        number: u64,
        /// From the safety rules, with yes or no as an answer. Otherwise the AI wants to know something.
        safety: bool,
    },
    /// One request to an AI has ended.
    AiCall {
        model: String,
        sent_tokens: u64,
        /// Of those, the ones that the provider still knew.
        known_tokens: u64,
        received_tokens: u64,
        /// Nothing if the provider publishes no price.
        dollars: Option<f64>,
        /// How long openctrl waited for it, without its own work in between. Versions before 0.4.0 tell neither this nor what follows.
        #[serde(default)]
        waited_ms: u64,
        /// It brought nothing but the word that the task is done.
        #[serde(default)]
        only_done: bool,
    },
    /// Who decided in a task of the AI, and what a decision model did in it.
    Decided {
        way: String,
        /// The service of the decision model. Nothing if there was none.
        from: Option<String>,
        #[serde(flatten)]
        quick: Quick,
        sent_tokens: u64,
        received_tokens: u64,
        /// Nothing if the provider publishes no price.
        dollars: Option<f64>,
    },
    /// It waited until some words are there, as the AI wanted. In vain if they did not come.
    Waited { ms: u64, in_vain: bool },
    /// The task has ended, and what there is to save is saved.
    Finished {
        outcome: Outcome,
        /// A saved task did it, without any AI.
        #[serde(default)]
        from_memory: bool,
        /// Since when. Most services tell only after a reply what it cost, and openctrl waits for that before it says the end.
        #[serde(default)]
        ago_ms: u64,
        /// The stretches until its first step. Nothing if it did nothing on the screen.
        #[serde(default)]
        first: Option<FirstStep>,
    },
    /// Such as `ready` or `answered`, which this runner does not need here.
    #[serde(other)]
    Other,
}

/// How a task ended, in the words of openctrl.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Done,
    Said,
    Stopped,
    Refused,
    Stuck,
    TooLong,
    TooExpensive,
    AiFailed,
    #[serde(other)]
    Other,
}

/// The answer to a question, as one line. Only a benchmark build, which is never released, reads it.
pub fn answer(question: u64, yes: bool) -> String {
    format!(r#"{{"answer":{question},"yes":{yes}}}"#)
}

impl Said {
    /// Nothing if the line is not understood. That must not go unnoticed, because then the counts are too low.
    pub fn read(line: &str) -> Option<Said> {
        serde_json::from_str(line).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_read() {
        let call = r#"{"event":"ai_call","ticks":1,"model":"m-1",
            "sent_tokens":10,"known_tokens":4,"received_tokens":2,"dollars":0.01}"#;
        assert_eq!(
            Said::read(call),
            Some(Said::AiCall {
                model: "m-1".into(),
                sent_tokens: 10,
                known_tokens: 4,
                received_tokens: 2,
                dollars: Some(0.01),
                waited_ms: 0,
                only_done: false,
            })
        );
        assert_eq!(
            Said::read(r#"{"event":"finished","ticks":1,"outcome":"done"}"#),
            Some(Said::Finished {
                outcome: Outcome::Done,
                from_memory: false,
                ago_ms: 0,
                first: None,
            })
        );
        assert_eq!(
            Said::read(r#"{"event":"acted","ticks":1}"#),
            Some(Said::Acted)
        );
    }

    #[test]
    fn a_new_event_is_no_mistake_but_a_broken_one_is() {
        assert_eq!(
            Said::read(r#"{"event":"ready","ticks":1}"#),
            Some(Said::Other)
        );
        assert_eq!(Said::read(r#"{"event":"ai_call","ticks":1}"#), None);
        assert_eq!(Said::read(r#"{"event":"question","number":1}"#), None);
        assert_eq!(Said::read("hello"), None);
    }

    /// Otherwise a new way to fail would look as if openctrl had not finished.
    #[test]
    fn an_unknown_outcome_is_still_an_end() {
        let said = Said::read(r#"{"event":"finished","outcome":"on_strike"}"#);
        assert!(matches!(
            said,
            Some(Said::Finished {
                outcome: Outcome::Other,
                ..
            })
        ));
    }
}
