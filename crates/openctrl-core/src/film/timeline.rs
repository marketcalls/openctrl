//! From the clock of the computer to the time in the recording: when it began, and when it paused.
//!
//! Everything that is recorded carries the time at which it happened. So a pause is exact, also for a sound that arrives a moment
//! after it, and picture, sounds, camera and pointer stay together whatever each of them needs to get here.

use super::{Millis, Part};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// A gap in the recording.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pause {
    /// Where it is in the recording, which goes on there without a gap.
    pub at: Millis,
    /// How long nothing was recorded.
    pub length: Millis,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    /// What was recorded, by the clock. Only the last one has no end yet, and they never touch.
    parts: Vec<(Duration, Option<Duration>)>,
    is_over: bool,
}

/// A part of something longer that is in the recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    /// So much of its beginning is not.
    pub skip: Duration,
    /// Where the rest begins in the recording.
    pub at: Duration,
    pub length: Duration,
}

impl Timeline {
    /// Begins, or goes on after a pause. What happened before this moment is in no recording.
    pub fn go_on(&mut self, now: Duration) {
        let last = self.parts.last();
        // The clock never goes back, but two threads can be a hair apart.
        let now = last.and_then(|it| it.1).map_or(now, |end| end.max(now));
        if !self.is_over && last.is_none_or(|it| it.1.is_some()) {
            self.parts.push((now, None));
        }
    }

    pub fn pause(&mut self, now: Duration) {
        if let Some((from, to @ None)) = self.parts.last_mut() {
            *to = Some(now.max(*from));
        }
    }

    /// Nothing that happens later is in it.
    pub fn end(&mut self, now: Duration) {
        self.pause(now);
        self.is_over = true;
    }

    pub fn has_begun(&self) -> bool {
        !self.parts.is_empty()
    }

    pub fn is_paused(&self) -> bool {
        self.parts.last().is_some_and(|it| it.1.is_some())
    }

    /// How long the pause lasts that is not over yet.
    pub fn rests(&self, now: Duration) -> Duration {
        let since = self.parts.last().and_then(|it| it.1);
        let since = since.filter(|_| !self.is_over);
        since.map_or(Duration::ZERO, |it| now.saturating_sub(it))
    }

    /// Where this moment is in the recording. Nothing if it was not recorded.
    pub fn recorded(&self, moment: Duration) -> Option<Duration> {
        let mut before = Duration::ZERO;
        for (from, to) in &self.parts {
            if moment < *from {
                return None;
            }
            if to.is_none_or(|to| moment < to) {
                return Some(before + (moment - *from));
            }
            before += to.unwrap_or(*from) - *from;
        }
        None
    }

    /// The same, and for a moment in a pause the place where the pause is.
    pub fn nearest(&self, moment: Duration) -> Duration {
        let until = |it: &(Duration, Option<Duration>)| {
            let to = it.1.map_or(moment, |to| to.min(moment));
            to.saturating_sub(it.0)
        };
        self.parts.iter().map(until).sum()
    }

    /// How long the recording is now.
    pub fn length(&self, now: Duration) -> Duration {
        self.nearest(now)
    }

    /// Which pieces of something that went on for a while are in the recording, such as a sound in which a pause began.
    pub fn pieces(&self, from: Duration, to: Duration) -> Vec<Piece> {
        let mut before = Duration::ZERO;
        let mut pieces = Vec::new();
        for (begin, end) in &self.parts {
            let until = end.unwrap_or(to);
            let (first, last) = (from.max(*begin), to.min(until));
            if first < last {
                pieces.push(Piece {
                    skip: first - from,
                    at: before + (first - *begin),
                    length: last - first,
                });
            }
            before += until.saturating_sub(*begin);
        }
        pieces
    }

    /// The same as one part of the recording, for a sentence that was said from one moment to another.
    pub fn part(&self, from: Duration, to: Duration) -> Part {
        Part {
            from: self.nearest(from).into(),
            to: self.nearest(to).into(),
        }
    }

    /// Those that are over.
    pub fn pauses(&self) -> Vec<Pause> {
        let mut at = Duration::ZERO;
        let mut pauses = Vec::new();
        for pair in self.parts.windows(2) {
            let [(from, Some(to)), (next, _)] = pair else {
                continue;
            };
            at += *to - *from;
            pauses.push(Pause {
                at: at.into(),
                length: (*next - *to).into(),
            });
        }
        pauses
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::{frames, time};
    use crate::task::random::Chance;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    /// Begins at 1 s, pauses from 3 s to 5 s, and ends at 6 s.
    fn timeline() -> Timeline {
        let mut timeline = Timeline::default();
        timeline.go_on(MILLI(1_000));
        timeline.pause(MILLI(3_000));
        timeline.go_on(MILLI(5_000));
        timeline.end(MILLI(6_000));
        timeline
    }

    #[test]
    fn nothing_from_before_the_beginning_or_from_a_pause_is_recorded() {
        let timeline = timeline();
        for (moment, recorded) in [
            (0, None),
            (999, None),
            (1_000, Some(0)),
            (2_999, Some(1_999)),
            (3_000, None),
            (4_999, None),
            (5_000, Some(2_000)),
            (5_999, Some(2_999)),
            (6_000, None),
            (9_000, None),
        ] {
            assert_eq!(
                timeline.recorded(MILLI(moment)),
                recorded.map(MILLI),
                "{moment}"
            );
        }
        assert_eq!(timeline.length(MILLI(9_000)), MILLI(3_000));
        assert_eq!(timeline.nearest(MILLI(4_000)), MILLI(2_000));
        let pause = Pause {
            at: Millis(2_000),
            length: Millis(2_000),
        };
        assert_eq!(timeline.pauses(), [pause]);
    }

    /// A sound of ten seconds that began before everything.
    #[test]
    fn a_long_sound_loses_only_what_lies_in_a_pause() {
        let piece = |skip, at, length| Piece {
            skip: MILLI(skip),
            at: MILLI(at),
            length: MILLI(length),
        };
        let timeline = timeline();
        assert_eq!(
            timeline.pieces(MILLI(0), MILLI(10_000)),
            [piece(1_000, 0, 2_000), piece(5_000, 2_000, 1_000)]
        );
        assert_eq!(timeline.pieces(MILLI(3_200), MILLI(4_800)), []);
        let part = timeline.part(MILLI(2_500), MILLI(5_500));
        assert_eq!((part.from, part.to), (Millis(1_500), Millis(2_500)));
    }

    #[test]
    fn what_is_said_twice_changes_nothing() {
        let mut timeline = Timeline::default();
        timeline.pause(MILLI(1));
        assert!(!timeline.has_begun());
        timeline.go_on(MILLI(10));
        timeline.go_on(MILLI(20));
        assert!(!timeline.is_paused());
        timeline.pause(MILLI(30));
        timeline.pause(MILLI(40));
        assert!(timeline.is_paused());
        // A hair before the pause began, as another thread sees the clock
        timeline.go_on(MILLI(29));
        assert_eq!(timeline.length(MILLI(50)), MILLI(40));
        timeline.end(MILLI(50));
        timeline.go_on(MILLI(60));
        assert_eq!(timeline.length(MILLI(100)), MILLI(40));
    }

    /// A voice and the sound of the computer arrive in pieces of other lengths, and some seconds later than the pictures. Whatever is
    /// paused and when, each track loses the same: the pieces lie side by side without a gap, and the same sample as in a slow and
    /// simple model is at every place. All of it in samples, because that is the smallest thing that a person can hear.
    #[test]
    fn a_pause_takes_the_same_out_of_every_track() {
        const END: u64 = 400_000;
        for seed in 0..60 {
            let chance = Chance::new(seed);
            let mut timeline = Timeline::default();
            let mut is_recorded = vec![false; END as usize];
            let mut now = chance.below(3_000) as u64;
            while now < END {
                let length = 1 + chance.below(90_000) as u64;
                let until = (now + length).min(END);
                timeline.go_on(time(now));
                timeline.pause(time(until));
                is_recorded[now as usize..until as usize].fill(true);
                now = until + 1 + chance.below(40_000) as u64;
            }
            timeline.end(time(END));
            let model: Vec<u64> = (0..END).filter(|it| is_recorded[*it as usize]).collect();
            for longest in [480, 1_024, 9_000] {
                let mut track: Vec<u64> = Vec::new();
                let mut from = 0;
                while from < END {
                    let to = (from + 1 + chance.below(longest) as u64).min(END);
                    for piece in timeline.pieces(time(from), time(to)) {
                        assert_eq!(frames(piece.at), track.len() as u64, "no gap, {seed}");
                        let first = from + frames(piece.skip);
                        track.extend(first..first + frames(piece.length));
                    }
                    from = to;
                }
                assert!(track == model, "{seed} {longest}");
            }
            for _ in 0..50 {
                let moment = chance.below(END as usize);
                let place = model.binary_search(&(moment as u64));
                let recorded = timeline.recorded(time(moment as u64)).map(frames);
                assert_eq!(recorded, place.ok().map(|it| it as u64), "{seed} {moment}");
                let nearest = place.unwrap_or_else(|next| next) as u64;
                assert_eq!(frames(timeline.nearest(time(moment as u64))), nearest);
            }
            let pauses = timeline.pauses().into_iter();
            assert!(pauses.map(|it| it.at).is_sorted());
        }
    }
}
