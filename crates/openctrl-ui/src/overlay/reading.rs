//! For how long a person needs what stands in the bar.

use openctrl_core::Scene;
use std::time::Duration;

/// How long a person can read what was done, and undo it.
pub const DONE_STAYS: Duration = Duration::from_secs(6);
/// So many characters are read by then, and so many more in every second after that.
const READ_AT_ONCE: usize = 40;
const READ_IN_A_SECOND: usize = 15;
/// Nobody waits longer than that, also for a whole page.
const LONGEST_STAY: Duration = Duration::from_secs(60);

/// Nothing for what does not only want to be read.
pub fn stays(scene: &Scene) -> Option<Duration> {
    let length = match scene {
        Scene::Done { text, .. } => text.chars().count(),
        Scene::Answer { title, text, .. } => title.chars().count() + text.chars().count(),
        Scene::Offer { text, buttons } => {
            text.chars().count() + buttons.iter().map(|it| it.chars().count()).sum::<usize>()
        }
        _ => return None,
    };
    Some(reads(length))
}

/// So many characters.
pub fn reads(length: usize) -> Duration {
    let more = length.saturating_sub(READ_AT_ONCE) / READ_IN_A_SECOND;
    LONGEST_STAY.min(DONE_STAYS + Duration::from_secs(more as u64))
}
