//! A small world for tests, so that a test can look at what came of a task and not only at what was called.

mod ai;
mod decisions;
mod person;
mod presents;
mod rules;
mod world;

pub use ai::*;
pub use decisions::*;
pub use person::*;
pub use presents::*;
pub use world::*;
