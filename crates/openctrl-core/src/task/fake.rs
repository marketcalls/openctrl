//! A small world for tests, so that a test can look at what came of a task and not only at what was called.

mod ai;
mod person;
mod rules;
mod world;

pub use ai::*;
pub use person::*;
pub use rules::judge;
pub use world::*;
