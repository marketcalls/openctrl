//! What openctrl decides. Knows nothing about the system, the network or the UI, so that it runs the same everywhere.

mod address;
mod command;
mod scene;

pub use address::{Address, Refused};
pub use command::{App, Meaning, suggest, understand};
pub use scene::{Action, Choice, Progress, Scene, State, Step, Weight};
