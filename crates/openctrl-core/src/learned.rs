//! Tasks that worked twice run again without the AI. The rules for that are in `docs/design/core.md`, under "Learned tasks".

mod deed;
mod fixed;
mod memory;
mod play;
#[cfg(test)]
mod random;
mod record;
mod request;
mod sight;
mod spot;
mod step;
#[cfg(test)]
mod tests;

#[cfg(test)]
use memory::MOST;
pub use memory::{Memory, Task};
pub use play::{Played, Player};
pub use record::Record;
pub(crate) use spot::is_file;
pub(crate) use step::Expected;
