//! My voice. Both systems give it through the same library, so it is here once.

use super::Trouble;
use super::pieces::Pieces;
use super::source::Opened;

/// What [`Sources::voice`](super::source::Sources::voice) does. The microphone may also be open for what the person says to openctrl,
/// and both get all of it.
pub(super) fn open(_microphone: Option<&str>, _pieces: &Pieces) -> Result<Opened, Trouble> {
    Err(Trouble::Failed(
        "openctrl cannot record your voice yet".into(),
    ))
}
