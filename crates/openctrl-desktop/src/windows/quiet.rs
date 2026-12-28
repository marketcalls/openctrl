//! Whether an app has finished reacting, from the changes that it reports.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// What reported a change: a number for the element.
pub type Source = u64;

/// No change for this long means that it is over.
pub const STILL: Duration = Duration::from_millis(120);

pub struct Quiet {
    /// What moved before openctrl did anything, such as a clock or a video.
    restless: HashSet<Source>,
    last: Instant,
}

impl Quiet {
    /// `before` are the changes from the time before the action.
    pub fn since(start: Instant, before: &[Source]) -> Quiet {
        let mut times: HashMap<Source, usize> = HashMap::new();
        for source in before {
            *times.entry(*source).or_default() += 1;
        }
        times.retain(|_, times| *times > 1);
        Quiet {
            restless: times.into_keys().collect(),
            last: start,
        }
    }

    pub fn changed(&mut self, source: Source, at: Instant) {
        if !self.restless.contains(&source) {
            self.last = self.last.max(at);
        }
    }

    /// How long nothing may happen from now on until it counts as quiet.
    pub fn left(&self, now: Instant) -> Duration {
        STILL.saturating_sub(now.saturating_duration_since(self.last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn it_is_quiet_once_nothing_changed_for_a_moment() {
        let start = Instant::now();
        let mut quiet = Quiet::since(start, &[]);
        assert_eq!(quiet.left(start), STILL);
        quiet.changed(1, start + 100 * MS);
        assert_eq!(quiet.left(start + 150 * MS), 70 * MS);
        // News can come in late and out of order.
        quiet.changed(2, start + 50 * MS);
        assert_eq!(quiet.left(start + 150 * MS), 70 * MS);
        assert_eq!(quiet.left(start + 220 * MS), Duration::ZERO);
        assert_eq!(quiet.left(start + 900 * MS), Duration::ZERO);
    }

    #[test]
    fn what_moved_before_does_not_count() {
        let (start, clock) = (Instant::now(), 7);
        let mut quiet = Quiet::since(start, &[clock, 3, clock, clock]);
        quiet.changed(clock, start + 100 * MS);
        assert_eq!(quiet.left(start + STILL), Duration::ZERO);
        // One single change before is no habit.
        quiet.changed(3, start + 100 * MS);
        assert_eq!(quiet.left(start + STILL), 100 * MS);
    }
}
