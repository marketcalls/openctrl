//! What may have been paid already. An agent that was started anew often begins at the beginning, and a site that is slow shows the
//! same page again.

use crate::safety::Deed;
use std::fmt;
use std::time::{Duration, SystemTime};

/// After so long, the same bill is the next one, such as the lunch of the next day.
const A_DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Each payment with everything that stood around it, and when it was made. By the clock, because no other time goes on while the
/// computer sleeps.
#[derive(Clone, Default)]
pub struct Paid(Vec<(Deed, SystemTime)>);

/// Without what it was.
impl fmt::Debug for Paid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} payments", self.0.len())
    }
}

impl Paid {
    pub(super) fn has(&self, deed: &Deed) -> bool {
        self.0.iter().any(|(it, _)| it == deed)
    }

    /// Of these, only what costs something.
    pub(super) fn add(&mut self, done: impl IntoIterator<Item = Deed>) {
        for deed in done {
            if deed.pays && !self.has(&deed) {
                self.0.push((deed, SystemTime::now()));
            }
        }
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// Without what is so long ago that it is another one now.
    pub(super) fn still_counting(mut self) -> Paid {
        // A clock that was set back says nothing, and then it is safer to remember.
        self.0
            .retain(|(_, since)| !since.elapsed().is_ok_and(|ago| ago >= A_DAY));
        self
    }

    #[cfg(test)]
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// As if all of it was made then.
    #[cfg(test)]
    pub(super) fn since(mut self, time: SystemTime) -> Paid {
        for (_, since) in &mut self.0 {
            *since = time;
        }
        self
    }
}
