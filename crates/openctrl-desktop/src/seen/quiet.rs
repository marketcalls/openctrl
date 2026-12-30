//! Whether an app has finished reacting, from the changes that it reports.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// What reported a change: a number for the element.
pub type Source = u64;

/// No change for this long means that it is over.
pub const STILL: Duration = Duration::from_millis(120);

/// Whatever moved by itself is known for so long.
const RECENT: Duration = Duration::from_secs(10);

/// From the first to the last time, what ticks takes at least so long.
const STEADY: Duration = Duration::from_millis(500);

/// The last thing that openctrl did, and what had moved by itself before it.
#[derive(Default)]
pub struct Deed {
    at: Option<Instant>,
    before: Vec<Source>,
    /// What moved while openctrl did nothing, before this one and before others.
    moved: Vec<(Instant, Source)>,
    /// What had moved before and did so again while openctrl waited.
    went_on: Vec<(Instant, Source)>,
}

impl Deed {
    /// The next one begins. `heard` is what has changed since the last one came to rest.
    pub fn begin(&mut self, at: Instant, heard: Vec<(Instant, Source)>) {
        let is_recent = |it: &(Instant, Source)| at.saturating_duration_since(it.0) < RECENT;
        self.moved.retain(is_recent);
        // What has not moved again since then had only come to rest late, like a page that loads.
        let mut still_moves: HashSet<_> = heard.iter().map(|it| it.1).collect();
        let went_on: HashSet<_> = self.went_on.iter().map(|it| it.1).collect();
        still_moves.extend(went_on.into_iter().filter(|it| self.is_steady(*it)));
        let earlier = self.moved.iter().filter(|it| still_moves.contains(&it.1));
        self.before = earlier.chain(&heard).map(|it| it.1).collect();
        self.moved.append(&mut self.went_on);
        self.moved.extend(heard);
        self.at = Some(at);
    }

    /// Whether it moved again and again and not all at once. Then it also was no step of openctrl that moved it.
    fn is_steady(&self, source: Source) -> bool {
        let times = self.moved.iter().filter(|it| it.1 == source).map(|it| it.0);
        let (first, last) = (times.clone().min(), times.max());
        first
            .zip(last)
            .is_some_and(|(first, last)| last - first >= STEADY)
    }

    /// One change while openctrl waits.
    pub fn hears(&mut self, quiet: &mut Quiet, source: Source, at: Instant) {
        if quiet.restless.contains(&source) {
            self.went_on.push((at, source));
        }
        quiet.changed(source, at);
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
        let mut deed = Deed::default();
        deed.begin(start, vec![(start - 90 * MS, price), (start, price)]);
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
        deed.begin(next, Vec::new());
        let mut other = deed.round(next);
        other.changed(price, next + 100 * MS);
        assert_eq!(other.left(next + STILL), 100 * MS);
    }

    /// Between two steps of one reply a clock ticks once at most, which alone says nothing.
    #[test]
    fn what_goes_on_moving_is_still_known_at_the_next_step() {
        let (start, clock, page) = (Instant::now() + 60_000 * MS, 7, 8);
        let left = |deed: &mut Deed, at: Instant, source| {
            let mut quiet = deed.round(at);
            quiet.changed(source, at + 100 * MS);
            quiet.left(at + STILL)
        };
        let mut deed = Deed::default();
        let moved = [300, 200, 100].map(|it| (start - it * MS, clock));
        deed.begin(start, moved.into_iter().chain([(start, page); 2]).collect());
        let next = start + 300 * MS;
        deed.begin(next, vec![(next - 50 * MS, clock)]);
        assert_eq!(left(&mut deed, next, clock), Duration::ZERO);
        // This one had only come to rest late. What it does now comes from the step.
        assert_eq!(left(&mut deed, next, page), 100 * MS);
        // One single time after a long rest is no habit.
        let later = next + 30_000 * MS;
        deed.begin(later, vec![(later - 50 * MS, clock)]);
        assert_eq!(left(&mut deed, later, clock), 100 * MS);
    }

    /// The next step can begin before the clock ticks again.
    #[test]
    fn what_ticked_only_while_openctrl_waited_is_still_known() {
        let start = Instant::now();
        let (clock, page) = (7, 8);
        let mut deed = Deed::default();
        // The page moved as often, but all at once.
        let ticks = (0..10).map(|it| (start + it * 100 * MS, clock));
        let burst = (0..10).map(|it| (start + it * MS, page));
        let step = start + 1000 * MS;
        deed.begin(step, ticks.chain(burst).collect());
        let mut quiet = deed.round(step);
        for source in [clock, page] {
            deed.hears(&mut quiet, source, step + 50 * MS);
        }
        assert_eq!(quiet.left(step + STILL), Duration::ZERO);
        let next = step + 200 * MS;
        deed.begin(next, Vec::new());
        let mut quiet = deed.round(next);
        deed.hears(&mut quiet, clock, next + 100 * MS);
        assert_eq!(quiet.left(next + STILL), Duration::ZERO);
        deed.hears(&mut quiet, page, next + 100 * MS);
        assert_eq!(quiet.left(next + STILL), 100 * MS);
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
