//! Whether an app has finished reacting, from the changes that it reports.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// What reported a change: a number for the element.
pub type Source = u64;

/// No change for this long means that it is over.
pub const STILL: Duration = Duration::from_millis(120);

/// The last thing that openctrl did, and what had moved by itself before it.
#[derive(Default)]
pub struct Deed {
    at: Option<Instant>,
    before: Vec<Source>,
}

impl Deed {
    pub fn new(at: Instant, before: Vec<Source>) -> Deed {
        Deed {
            at: Some(at),
            before,
        }
    }

    /// For one round of waiting. There can be several until everything has come to rest.
    pub fn round(&mut self, now: Instant) -> Quiet {
        // The step is over after the first round. With its time, every later one would end at once.
        Quiet::since(self.at.take().unwrap_or(now), &self.before)
    }
}

pub struct Quiet {
    /// What moved before openctrl did anything, such as a clock or a video.
    restless: HashSet<Source>,
    last: Instant,
}

impl Quiet {
    /// `before` are the changes from the time before the action.
    pub fn since(start: Instant, before: &[Source]) -> Quiet {
        let mut seen = HashMap::new();
        for source in before {
            *seen.entry(*source).or_insert(0) += 1;
        }
        let often = seen.into_iter().filter(|(_, count)| *count > 1);
        Quiet {
            restless: often.map(|(source, _)| source).collect(),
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
        assert_eq!(quiet.left(start + 220 * MS), Duration::ZERO);
        assert_eq!(quiet.left(start + 900 * MS), Duration::ZERO);
    }

    /// A slow page needs more than one round, and the prices on it go on all the time.
    #[test]
    fn what_moved_before_does_not_count_in_a_later_round_either() {
        let (start, price) = (Instant::now(), 7);
        let mut deed = Deed::new(start, vec![price, price]);
        let mut first = deed.round(start + 50 * MS);
        first.changed(price, start + 100 * MS);
        assert_eq!(first.left(start + STILL), Duration::ZERO);
        for round in 1..4 {
            let begin = start + round * 500 * MS;
            let mut later = deed.round(begin);
            // What happened long ago is no reason to stop at once.
            assert_eq!(later.left(begin), STILL);
            later.changed(price, begin + 100 * MS);
            assert_eq!(later.left(begin + STILL), Duration::ZERO, "round {round}");
        }
        let next = start + 2000 * MS;
        let mut other = Deed::new(next, Vec::new()).round(next);
        other.changed(price, next + 100 * MS);
        assert_eq!(other.left(next + STILL), 100 * MS);
    }

    #[test]
    fn what_moved_before_does_not_count() {
        let start = Instant::now();
        let clock = 7;
        let mut quiet = Quiet::since(start, &[clock, 3, clock, clock]);
        quiet.changed(clock, start + 100 * MS);
        assert_eq!(quiet.left(start + STILL), Duration::ZERO);
        // One single change before is no habit.
        quiet.changed(3, start + 100 * MS);
        assert_eq!(quiet.left(start + STILL), 100 * MS);
    }
}
