//! Parts that are left out of a video. So there are two times: the one in the file, and the one that a person sees, which goes on
//! without a gap where something was cut out.

use super::sample::{frames, time};
use std::ops::Range;
use std::time::Duration;

/// What is left of a video. All borders lie exactly on a sample of the sound, so that nothing adds up over many cuts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cuts {
    /// In the order of the file, and never empty ones.
    kept: Vec<Span>,
}

/// A part of the file that is in the finished video, in samples of one channel: from this one, up to the other without it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: u64,
    pub to: u64,
}

impl Span {
    /// How many samples it has in the finished video.
    pub fn length(&self) -> u64 {
        self.to - self.from
    }
}

impl Cuts {
    /// `parts` are cut out of a video of this length. They may come in any order, lie over each other, and reach beyond the end.
    pub fn new(length: Duration, parts: &[Range<Duration>]) -> Cuts {
        let length = frames(length);
        let mut parts: Vec<Range<u64>> = parts
            .iter()
            .map(|part| frames(part.start).min(length)..frames(part.end).min(length))
            .filter(|part| part.start < part.end)
            .collect();
        parts.sort_by_key(|part| part.start);
        let mut kept = Vec::new();
        let mut from = 0;
        for part in parts {
            if part.start > from {
                let to = part.start;
                kept.push(Span { from, to });
            }
            from = from.max(part.end);
        }
        if from < length {
            kept.push(Span { from, to: length });
        }
        Cuts { kept }
    }

    /// How long the video is without the parts that are cut out.
    pub fn length(&self) -> Duration {
        time(self.frames())
    }

    /// Where something in the file is, if one watches it. Inside of a cut, it is where the cut is.
    pub fn seen_at(&self, in_file: Duration) -> Duration {
        let in_file = frames(in_file);
        let before = |part: &Span| in_file.clamp(part.from, part.to) - part.from;
        time(self.kept.iter().map(before).sum())
    }

    /// Which place of the file one sees then. After the end it is the end.
    pub fn in_file(&self, seen: Duration) -> Duration {
        let (part, place) = self.find(frames(seen));
        match self.kept.get(part) {
            Some(_) => time(place),
            None => time(self.kept.last().map_or(0, |part| part.to)),
        }
    }

    /// The same in samples of one channel.
    pub fn frames(&self) -> u64 {
        self.kept.iter().map(Span::length).sum()
    }

    /// Whether nothing is seen that is cut out there.
    pub fn is_within(&self, other: &Cuts) -> bool {
        let is_in = |it: &Span| {
            let mut others = other.kept.iter();
            others.any(|other| other.from <= it.from && it.to <= other.to)
        };
        self.kept.iter().all(is_in)
    }

    /// What is left, in the order of the finished video.
    pub fn parts(&self) -> &[Span] {
        &self.kept
    }

    /// Which part that is, and the place in the file. There is no such part after the end.
    pub fn find(&self, seen: u64) -> (usize, u64) {
        let mut left = seen;
        for (index, part) in self.kept.iter().enumerate() {
            if left < part.length() {
                return (index, part.from + left);
            }
            left -= part.length();
        }
        (self.kept.len(), 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: fn(u64) -> Duration = Duration::from_secs;

    fn cuts(parts: &[(u64, u64)]) -> Cuts {
        let parts: Vec<_> = parts.iter().map(|it| SECOND(it.0)..SECOND(it.1)).collect();
        Cuts::new(SECOND(20), &parts)
    }

    fn kept(cuts: &Cuts) -> Vec<(u64, u64)> {
        let seconds = |part: &Span| (time(part.from).as_secs(), time(part.to).as_secs());
        cuts.parts().iter().map(seconds).collect()
    }

    #[test]
    fn more_cuts_never_show_more() {
        let before = cuts(&[(5, 9)]);
        for (parts, is_within) in [
            (&[(5, 9)][..], true),
            (&[(5, 9), (1, 2), (15, 20)], true),
            (&[(0, 20)], true),
            (&[(6, 9)], false),
            (&[(0, 4), (10, 20)], false),
            (&[], false),
        ] {
            assert_eq!(cuts(parts).is_within(&before), is_within, "{parts:?}");
        }
    }

    #[test]
    fn what_is_left_after_cuts_in_any_order() {
        assert_eq!(kept(&cuts(&[])), [(0, 20)]);
        assert_eq!(kept(&cuts(&[(12, 18)])), [(0, 12), (18, 20)]);
        assert_eq!(kept(&cuts(&[(12, 18), (0, 3)])), [(3, 12), (18, 20)]);
        // Over each other, side by side, one in the other, and beyond the end
        assert_eq!(kept(&cuts(&[(5, 9), (7, 12)])), [(0, 5), (12, 20)]);
        assert_eq!(kept(&cuts(&[(5, 7), (7, 12)])), [(0, 5), (12, 20)]);
        assert_eq!(kept(&cuts(&[(5, 15), (7, 9)])), [(0, 5), (15, 20)]);
        assert_eq!(kept(&cuts(&[(15, 9_000)])), [(0, 15)]);
        // Nothing, and backwards
        assert_eq!(kept(&cuts(&[(5, 5), (9, 7), (30, 40)])), [(0, 20)]);
        assert_eq!(cuts(&[(0, 20)]).length(), Duration::ZERO);
    }

    #[test]
    fn both_times_fit_together() {
        let cuts = cuts(&[(0, 2), (12, 18)]);
        assert_eq!(cuts.length(), SECOND(12));
        for (in_file, seen) in [(2, 0), (5, 3), (11, 9), (18, 10), (19, 11)] {
            assert_eq!(cuts.seen_at(SECOND(in_file)), SECOND(seen));
            assert_eq!(cuts.in_file(SECOND(seen)), SECOND(in_file));
        }
        assert_eq!(cuts.seen_at(SECOND(1)), Duration::ZERO);
        assert_eq!(cuts.seen_at(SECOND(15)), SECOND(10));
        assert_eq!(cuts.in_file(Duration::MAX), SECOND(20));
        assert_eq!(cuts.seen_at(Duration::MAX), SECOND(12));
    }

    #[test]
    fn a_video_of_which_nothing_is_left_has_no_place() {
        let cuts = cuts(&[(0, 20)]);
        assert_eq!(cuts.in_file(SECOND(3)), Duration::ZERO);
        assert_eq!(cuts.seen_at(SECOND(3)), Duration::ZERO);
        assert_eq!(cuts.find(0).0, 0);
        assert!(cuts.parts().is_empty());
    }
}
