//! Which pictures of the screen may be in a video. Correct comes before smooth: what nobody can be sure about is left out.
//!
//! openctrl's own windows, password managers and what the person hid are in no video, as they are in no picture. But in a video they
//! can open and move at any moment, and the system gives its pictures faster than anybody can ask for the windows. So every picture
//! waits until somebody has looked at the windows once more after it. It gets in only if both looks, the one before and the one after
//! it, found the same: then nothing that is hidden can have been where it is not covered.
//!
//! What the system left out by itself counts as gone. On a Mac that is the usual case, and nothing has to be covered. Windows leaves
//! out only openctrl's own windows, so there the places of the others are painted over.

use crate::safety::Rules;
use crate::screen::{Look, Place, Running, Window};
use crate::taking::{self, Shown};
use std::collections::{BTreeMap, VecDeque};
use std::time::Duration;

/// The numbers of the windows that must be in no video, by the same rules as for a picture. `look` tells the addresses of open pages.
/// Without it a hidden page is not noticed, so whoever has hidden one needs it, or has to count every browser as hidden.
pub fn must_be_hidden(rules: &Rules, shown: &Shown, look: Option<&Look>) -> Vec<u64> {
    taking::hidden(rules, shown, look)
}

/// Whether a window that is recorded alone must not be seen now. It counts like the one in front, because there is nothing else in the
/// picture: if nobody can tell its page, it goes, also if the person has hidden nothing. It could be the page of a password manager.
pub fn must_be_hidden_alone(rules: &Rules, window: &Window) -> bool {
    rules.hides(&window.app, Some(window)).is_some()
}

/// Whether nobody may hear this app in a video, by the same rules. Nobody can tell the pages of a browser apart by their sound, so a
/// hidden page is not seen, and can be heard.
pub fn must_be_silent(rules: &Rules, app: &Running) -> bool {
    rules.hides(app, None).is_some()
}

/// What somebody saw who looked at all windows once. Times are those of the clock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Check {
    /// Before they began to look, and after they had seen everything.
    pub from: Duration,
    pub to: Duration,
    /// Those that must not be in the video and could be in it. A window that is recorded alone is the only one in its pictures, so
    /// then the others do not count. One that came and went since the last look belongs in it too, if the system tells of such.
    pub hidden: Vec<Kept>,
}

/// A window that is kept out of the video.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub number: u64,
    /// Where one sees something of it, in points of the screen. What lies under other windows needs no cover.
    pub seen: Vec<Place>,
    /// Nobody can tell whether it has to go, such as of a browser that does not say its page. Once somebody can, the same picture of it
    /// may be seen again.
    pub is_doubtful: bool,
}

/// A picture that may be in the video.
#[derive(Clone, Debug, PartialEq)]
pub struct Allowed<F> {
    pub at: Duration,
    /// These places have to be painted over before it goes anywhere, in points of the screen.
    pub cover: Vec<Place>,
    pub frame: F,
}

struct Waiting<F> {
    at: Duration,
    drawn: Duration,
    without: Vec<u64>,
    frame: F,
}

/// Holds every picture back until it is certain.
pub struct Guard<F> {
    checks: VecDeque<Check>,
    /// When somebody looked the last time who still saw something of these windows, for every one that surely had to be hidden.
    last_seen: BTreeMap<u64, Duration>,
    waiting: VecDeque<Waiting<F>>,
    most: usize,
    left_out: u64,
}

impl<F> Guard<F> {
    /// At most so many pictures wait, because each can take 30 MB. If there are more, they are thinned out.
    pub fn new(most: usize) -> Guard<F> {
        Guard {
            checks: VecDeque::new(),
            last_seen: BTreeMap::new(),
            waiting: VecDeque::new(),
            most: most.max(1),
            left_out: 0,
        }
    }

    /// A picture of this moment. It can be an older one, if nothing has changed since it was `drawn`. `without` are the windows that
    /// the system did not draw in it.
    pub fn add(&mut self, at: Duration, drawn: Duration, without: Vec<u64>, frame: F) {
        self.waiting.push_back(Waiting {
            at,
            drawn,
            without,
            frame,
        });
        if self.waiting.len() > self.most {
            self.waiting.remove(self.least_missed());
            self.left_out += 1;
        }
    }

    /// The one whose neighbors are the closest together. If always the oldest one went, a slow look would never find one that was there
    /// before it began, and the whole video would stand still.
    fn least_missed(&self) -> usize {
        let at = |place: usize| self.waiting[place].at;
        let between = 1..self.waiting.len() - 1;
        let gap = |place: &usize| at(place + 1).saturating_sub(at(place - 1));
        between.min_by_key(gap).unwrap_or(0)
    }

    /// Gives back the pictures about which this look makes certain that they may be in the video. They come in the order of `add`.
    pub fn checked(&mut self, check: Check) -> Vec<Allowed<F>> {
        let seen = check.hidden.iter();
        let seen = seen.filter(|it| !it.seen.is_empty() && !it.is_doubtful);
        self.last_seen
            .extend(seen.map(|it| (it.number, check.from)));
        self.checks.push_back(check);
        let last = self.checks.back().map_or(Duration::ZERO, |it| it.from);
        let mut allowed = Vec::new();
        while let Some(next) = self.waiting.pop_front_if(|it| it.at <= last) {
            match self.cover(&next) {
                Some(cover) => allowed.push(Allowed {
                    at: next.at,
                    cover,
                    frame: next.frame,
                }),
                None => self.left_out += 1,
            }
        }
        // Whatever comes next was taken after a look that is over, or nobody can judge it anyway.
        while self.checks.len() > MOST_CHECKS {
            self.checks.pop_front();
        }
        allowed
    }

    /// Somebody wanted to look, and nobody can say what was there. Nothing that is from before the next look gets in.
    pub fn unknown(&mut self) {
        self.left_out += self.waiting.len() as u64;
        self.waiting.clear();
        self.checks.clear();
    }

    /// So many pictures will never be in the video.
    pub fn left_out(&self) -> u64 {
        self.left_out
    }

    /// What has to be painted over. Nothing if the picture must not be used.
    fn cover(&self, picture: &Waiting<F>) -> Option<Vec<Place>> {
        let before = self.checks.iter().rposition(|it| it.to <= picture.at)?;
        let after = self.checks.iter().position(|it| it.from >= picture.at)?;
        let checks = self.checks.range(before..=after);
        let pairs = checks.clone().zip(self.checks.range(before + 1..));
        if pairs
            .take(after - before)
            .any(|(one, next)| next.to.saturating_sub(one.from) > APART)
        {
            return None;
        }
        let must_go = |check: &Check| {
            let hidden = check.hidden.iter();
            let mut left: Vec<Kept> = hidden
                .filter(|it| !picture.without.contains(&it.number) && !it.seen.is_empty())
                .cloned()
                .collect();
            left.sort_by_key(|it| it.number);
            left
        };
        let mut all = checks.map(must_go);
        let first = all.next()?;
        // One that came, went or moved between two looks was in the picture at a place that nobody knows.
        if !all.all(|it| it == first) {
            return None;
        }
        // And one that was still seen after the picture was drawn is in it, although it has gone meanwhile.
        let is_covered = |number: &u64| first.iter().any(|it| it.number == *number);
        let mut still_there = self.last_seen.iter().filter(|it| *it.1 >= picture.drawn);
        let is_known = still_there.all(|(it, _)| picture.without.contains(it) || is_covered(it));
        is_known.then(|| first.into_iter().flat_map(|it| it.seen).collect())
    }
}

/// If nobody looked for so long, such as on a computer that stood still, a window may have come and gone.
const APART: Duration = Duration::from_secs(1);
/// A picture comes at most some seconds late, and somebody looks ten times a second.
const MOST_CHECKS: usize = 100;

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    fn place(x: f32) -> Place {
        Place {
            x,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        }
    }

    /// Takes 10 ms.
    fn check(from: u64, hidden: &[(u64, f32)]) -> Check {
        let kept = |(number, x): &(u64, f32)| Kept {
            number: *number,
            seen: vec![place(*x)],
            is_doubtful: false,
        };
        Check {
            from: MILLI(from),
            to: MILLI(from + 10),
            hidden: hidden.iter().map(kept).collect(),
        }
    }

    fn frames(allowed: &[Allowed<&'static str>]) -> Vec<&'static str> {
        allowed.iter().map(|it| it.frame).collect()
    }

    #[test]
    fn a_picture_waits_until_somebody_looked_after_it() {
        let mut guard = Guard::new(9);
        guard.add(MILLI(5), MILLI(5), vec![], "before the first look");
        assert_eq!(guard.checked(check(0, &[])), []);
        guard.add(MILLI(50), MILLI(50), vec![], "one");
        guard.add(MILLI(60), MILLI(60), vec![], "two");
        let allowed = guard.checked(check(100, &[]));
        assert_eq!(frames(&allowed), ["one", "two"]);
        assert!(allowed.iter().all(|it| it.cover.is_empty()));
        assert_eq!(guard.left_out(), 1);
    }

    /// The picture is from the time in which somebody looked, so that look may have seen the screen before it or after it.
    #[test]
    fn a_picture_from_during_a_look_needs_the_next_one() {
        let mut guard = Guard::new(9);
        guard.checked(check(0, &[]));
        guard.add(MILLI(105), MILLI(105), vec![], "during");
        assert_eq!(guard.checked(check(100, &[])), []);
        let allowed = guard.checked(check(200, &[(7, 0.0)]));
        assert_eq!(allowed, [], "the hidden window may have been there already");
        assert_eq!(guard.left_out(), 1);
        guard.checked(check(300, &[]));
        guard.add(MILLI(405), MILLI(405), vec![], "during");
        assert_eq!(guard.checked(check(400, &[])), []);
        let allowed = guard.checked(check(500, &[]));
        assert_eq!(frames(&allowed), ["during"], "it only had to wait");
    }

    #[test]
    fn a_hidden_window_that_stands_still_is_covered() {
        let mut guard = Guard::new(9);
        guard.checked(check(0, &[(7, 5.0)]));
        guard.add(MILLI(50), MILLI(50), vec![], "one");
        let allowed = guard.checked(check(100, &[(7, 5.0)]));
        assert_eq!(allowed[0].cover, [place(5.0)]);
    }

    #[test]
    fn a_hidden_window_that_opens_moves_or_closes_costs_the_picture() {
        for (before, after) in [
            (vec![], vec![(7, 5.0)]),
            (vec![(7, 5.0)], vec![]),
            (vec![(7, 5.0)], vec![(7, 6.0)]),
            (vec![(7, 5.0)], vec![(7, 5.0), (8, 20.0)]),
        ] {
            let mut guard = Guard::new(9);
            guard.checked(check(0, &before));
            guard.add(MILLI(50), MILLI(50), vec![], "one");
            guard.add(MILLI(60), MILLI(60), vec![7, 8], "without both");
            let allowed = guard.checked(check(100, &after));
            assert_eq!(frames(&allowed), ["without both"], "{before:?} {after:?}");
            assert!(allowed[0].cover.is_empty());
        }
    }

    #[test]
    fn too_many_pictures_do_not_fill_the_memory() {
        let mut guard = Guard::new(2);
        guard.checked(check(0, &[]));
        for (at, name) in [(20, "one"), (30, "two"), (40, "three")] {
            guard.add(MILLI(at), MILLI(at), vec![], name);
        }
        assert_eq!(frames(&guard.checked(check(100, &[]))), ["one", "three"]);
        assert_eq!(guard.left_out(), 1);
    }

    /// A browser that answers slowly makes each look long, and the next one begins at once. The video moves less smoothly then, but it
    /// never stands still.
    #[test]
    fn however_long_a_look_takes_some_pictures_get_in() {
        for look in [30, 100, 150, 200, 250, 300, 350, 450] {
            let (mut guard, mut times) = (Guard::new(8), Vec::new());
            let mut count = 0;
            for now in 1..10_000 {
                if now % 33 == 0 {
                    count += 1;
                    guard.add(MILLI(now), MILLI(now), vec![], now);
                }
                if now % look == 0 {
                    let allowed = guard.checked(Check {
                        from: MILLI(now - look),
                        to: MILLI(now),
                        hidden: Vec::new(),
                    });
                    times.extend(allowed.iter().map(|it| it.frame));
                }
            }
            let apart = times.windows(2).map(|it| it[1] - it[0]).max();
            println!(
                "looks of {look} ms: {} of {count}, at most {apart:?} apart",
                times.len()
            );
            // The first one is from after the first look, and the last ones still wait.
            let ends = times.first().zip(times.last());
            let is_whole =
                |(first, last): (&u64, &u64)| *first < look + 99 && *last + 2 * look + 99 > 10_000;
            assert!(ends.is_some_and(is_whole), "{look}: {ends:?}");
            assert!(apart <= Some(look / 2 + 99), "{look}: {times:?}");
        }
    }

    /// The browser says another address already, and has not painted its page yet. What was drawn while the page had to be hidden shows
    /// that one, however long ago it was.
    #[test]
    fn a_picture_that_stands_still_shows_what_was_hidden_when_it_was_drawn() {
        let mut guard = Guard::new(9);
        guard.checked(check(0, &[(7, 5.0)]));
        for turn in 1..200 {
            guard.add(MILLI(turn * 100 - 50), MILLI(50), vec![], "hidden");
            let hidden = match turn {
                ..10 => vec![(7, 5.0)],
                _ => vec![],
            };
            let allowed = guard.checked(check(turn * 100, &hidden));
            assert_eq!(allowed.len(), usize::from(turn < 10), "{turn}");
            assert!(allowed.iter().all(|it| it.cover == [place(5.0)]));
        }
        guard.add(MILLI(19_950), MILLI(19_940), vec![], "the next page");
        guard.add(MILLI(19_960), MILLI(50), vec![7], "without it");
        let allowed = guard.checked(check(20_000, &[]));
        assert_eq!(frames(&allowed), ["the next page", "without it"]);
    }

    /// A browser was too slow for a moment, and its page stands still. Or the video would stay black until something moves on it.
    #[test]
    fn what_was_only_doubtful_is_seen_again_although_nothing_has_changed() {
        let (mut guard, mut doubtful) = (Guard::new(9), check(100, &[(7, 5.0)]));
        doubtful.hidden[0].is_doubtful = true;
        guard.checked(check(0, &[]));
        guard.checked(doubtful);
        guard.checked(check(200, &[]));
        guard.add(MILLI(250), MILLI(50), vec![], "the same");
        let allowed = guard.checked(check(300, &[]));
        assert_eq!(frames(&allowed), ["the same"]);
        assert!(allowed[0].cover.is_empty());
    }

    #[test]
    fn a_hidden_app_is_not_heard_and_a_browser_is() {
        let rules = Rules {
            hidden: vec!["com.example.diary".into(), "private.example.com".into()],
            agent: None,
        };
        let app = |id: &str| Running {
            name: "Some".into(),
            id: id.into(),
            pid: 7,
        };
        assert!(must_be_silent(&rules, &app("com.example.diary")));
        assert!(!must_be_silent(&rules, &app("com.example.browser")));
        assert!(!must_be_silent(
            &Rules::default(),
            &app("com.example.diary")
        ));
    }

    /// Nobody can look any more, for example because the system does not answer. Then there is no picture either.
    #[test]
    fn without_a_look_nothing_gets_in() {
        let mut guard = Guard::new(3);
        guard.checked(check(0, &[]));
        for at in 20..90 {
            guard.add(MILLI(at), MILLI(at), vec![], "one");
        }
        assert_eq!(guard.left_out(), 67);
    }

    /// A window can have opened and closed while nobody looked, or while nobody could say what was there.
    #[test]
    fn a_picture_from_a_long_gap_is_not_used() {
        let mut guard = Guard::new(9);
        guard.checked(check(0, &[]));
        guard.add(MILLI(500), MILLI(500), vec![], "in the gap");
        assert_eq!(guard.checked(check(1_200, &[])), []);
        guard.add(MILLI(1_250), MILLI(1_250), vec![], "before nobody knew");
        guard.unknown();
        guard.add(MILLI(1_270), MILLI(1_270), vec![], "after it");
        assert_eq!(guard.checked(check(1_300, &[])), []);
        guard.add(MILLI(1_350), MILLI(1_350), vec![], "good again");
        let allowed = guard.checked(check(1_400, &[]));
        assert_eq!(frames(&allowed), ["good again"]);
        assert_eq!(guard.left_out(), 3);
    }
}
