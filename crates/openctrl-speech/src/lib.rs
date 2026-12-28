//! Turns speech into text on the person's own computer. The sound and the words never leave it, and no log gets them.
//!
//! [`Store`] loads a model, [`Speech`] listens with it. The model runs in a second process, so its memory comes back when it
//! ends, and a crash of the engine does not take the app with it.

mod archive;
mod cancel;
mod engine_files;
mod language;
mod model;
mod part;
mod space;
mod store;
mod web;

pub use cancel::Cancel;
pub use language::{LANGUAGES, Language};
pub use model::{ALL as MODELS, MODELS as MODELS_ADDRESS, Model};
pub use store::{Installed, Progress, Store, Trouble, load_engine_files};

/// How many samples a second of sound has here, in one channel.
pub const SAMPLES_A_SECOND: usize = 16_000;
