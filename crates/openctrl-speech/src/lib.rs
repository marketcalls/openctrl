//! Turns speech into text on the person's own computer. The sound and the words never leave it, and no log gets them.
//!
//! [`Store`] loads a model, [`Speech`] listens with it. The model runs in a second process, so its memory comes back when it
//! ends, and a crash of the engine does not take the app with it.

mod archive;
mod cancel;
mod engine;
mod engine_files;
mod helper;
mod language;
mod model;
mod part;
mod small;
mod space;
mod speech;
mod store;
mod web;
mod wire;

pub use cancel::Cancel;
pub use engine::{Engine, Hearing};
#[doc(hidden)]
pub use helper::serve;
pub use helper::{HELPER, helper_main};
pub use language::{LANGUAGES, Language};
pub use model::{Kind, Model, all as models, wanted_first};
pub use speech::{Heard, Limits, Lost, Recording, Speech};
pub use store::{Installed, Progress, Store, Trouble, load_engine_files, load_packed_files};

/// How many samples a second of sound has here, in one channel.
pub const SAMPLES_A_SECOND: usize = 16_000;
