//! What the helper of a coding agent and the app say to each other. Each call has its own line, with one text in each direction.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Goes up with every change below. After an update, a helper that started before still speaks the old one.
pub const SPEAKS: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Call {
    pub speaks: u32,
    /// What the agent calls itself. Only good for showing it, because every program can say anything here.
    pub agent: String,
    pub wants: Wants,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wants {
    See {
        picture: bool,
    },
    /// As the agent wrote them. The app reads all of them before the first one runs.
    DoSteps {
        steps: Vec<Value>,
    },
    AskUser {
        question: String,
        choices: Vec<String>,
    },
}

/// Not from a helper, but from openctrl itself when a person starts it a second time: the one that runs shall show its bar. It
/// never changes, because both can be of different versions. The answer is the same word, and then the version of that one.
pub const SHOW: &str = "show";

/// Masked by the app, because it goes on to the company of the agent.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Reply {
    pub text: String,
    /// A PNG file, in Base64.
    pub picture: Option<String>,
    /// It did not work, or not all of it.
    pub failed: bool,
}
