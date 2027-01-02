//! Where something of a hidden window can be in the newest pictures. Correct comes before smooth.
//!
//! Windows says at once that a window has closed, moved or got smaller, and shows that a little later, often with an animation. So
//! every place at which one saw something of it stays covered for a moment. While it opens, closes or flies to the task bar, it can
//! be anywhere, and then nobody knows, and no picture gets in.

use crate::windows::{monitors::around, points::Area};
use std::time::Duration;

/// The animations of Windows take a quarter of a second, and a picture can be on its way for a tenth.
const STAYS: Duration = Duration::from_millis(500);
/// Around every cover, in pixels. A picture that had to become smaller mixes the pixels at an edge.
const EDGE: i32 = 1;

/// Something of these parts of the screen can be seen of a window that must not be in the video.
#[derive(Clone, Debug, PartialEq)]
pub struct Veiled {
    pub number: u64,
    pub seen: Vec<Area>,
}

#[derive(Default)]
pub struct Veil {
    /// What was there at the last looks, the newest at the end.
    past: Vec<(Duration, Vec<Veiled>)>,
    unsure_until: Duration,
}

impl Veil {
    /// Somebody looked at all windows `now`. `hidden` are those that are on the screen, also where others cover them completely.
    /// `is_unsure` if one came and went meanwhile. Nothing if nobody can say what the newest pictures show.
    pub fn looked(
        &mut self,
        now: Duration,
        hidden: Vec<Veiled>,
        is_unsure: bool,
    ) -> Option<Vec<Veiled>> {
        let numbers = |all: &[Veiled]| {
            let mut numbers: Vec<u64> = all.iter().map(|it| it.number).collect();
            numbers.sort_unstable();
            numbers
        };
        let has_changed = |last: &(_, Vec<Veiled>)| numbers(&last.1) != numbers(&hidden);
        if is_unsure || self.past.last().is_some_and(has_changed) {
            self.unsure_until = now + STAYS;
        }
        self.past.retain(|it| it.0 + STAYS >= now);
        self.past.push((now, hidden.clone()));
        let covered = hidden.into_iter().map(|it| self.covered(it));
        let covered = covered.collect();
        (now >= self.unsure_until).then_some(covered)
    }

    /// Everything that one saw of it lately.
    fn covered(&self, now: Veiled) -> Veiled {
        let Veiled { number, seen } = now;
        let past = self.past.iter().flat_map(|it| &it.1);
        let past: Vec<_> = past.filter(|it| it.number == number).collect();
        let stands_still = past.iter().all(|it| it.seen == seen);
        let seen = match stands_still {
            true => seen,
            // One area, so that it stays the same while another window moves over it.
            false => {
                let all = past.iter().flat_map(|it| &it.seen).copied();
                all.reduce(around).into_iter().collect()
            }
        };
        Veiled {
            number,
            seen: seen.into_iter().map(grown).collect(),
        }
    }
}

fn grown(area: Area) -> Area {
    Area {
        left: area.left.saturating_sub(EDGE),
        top: area.top.saturating_sub(EDGE),
        right: area.right.saturating_add(EDGE),
        bottom: area.bottom.saturating_add(EDGE),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    fn one(seen: &[Area]) -> Vec<Veiled> {
        vec![Veiled {
            number: 7,
            seen: seen.to_vec(),
        }]
    }

    fn holds(found: &[Veiled], wanted: Area) -> bool {
        let mut all = found.iter().flat_map(|it| &it.seen);
        all.any(|it| it.overlap(wanted) == Some(wanted))
    }

    #[test]
    fn a_window_that_stands_still_is_covered_with_a_narrow_edge() {
        let mut veil = Veil::default();
        // It was there before the recording began, so there is nothing unsure about it.
        let first = veil.looked(MILLI(0), one(&[area(10, 20, 110, 220)]), false);
        assert_eq!(first, Some(one(&[area(9, 19, 111, 221)])));
        let next = veil.looked(MILLI(100), one(&[area(10, 20, 110, 220)]), false);
        assert_eq!(next, first, "or the guard would refuse every picture");
    }

    #[test]
    fn nobody_knows_where_it_is_while_it_opens_and_while_it_closes() {
        let (here, mut veil) = (area(10, 20, 110, 220), Veil::default());
        let mut look = |now, hidden: &[Area]| {
            let hidden = match hidden {
                [] => Vec::new(),
                seen => one(seen),
            };
            veil.looked(MILLI(now), hidden, false)
        };
        assert_eq!(look(0, &[]), Some(Vec::new()));
        for now in [100, 200, 500] {
            assert_eq!(look(now, &[here]), None, "{now}");
        }
        assert!(holds(&look(700, &[here]).unwrap(), here));
        for now in [800, 1_200] {
            assert_eq!(look(now, &[]), None, "{now}");
        }
        assert_eq!(look(1_400, &[]), Some(Vec::new()));
    }

    #[test]
    fn a_window_that_moves_is_covered_wherever_it_was() {
        let mut veil = Veil::default();
        veil.looked(MILLI(0), one(&[area(0, 0, 50, 50)]), false);
        let moved = veil.looked(MILLI(100), one(&[area(200, 0, 250, 50)]), false);
        let moved = moved.unwrap();
        assert!(holds(&moved, area(0, 0, 50, 50)) && holds(&moved, area(200, 0, 250, 50)));
        let still = veil.looked(MILLI(700), one(&[area(200, 0, 250, 50)]), false);
        assert_eq!(still, Some(one(&[area(199, -1, 251, 51)])));
    }

    /// Somebody drags another window over it. What is covered stays the same then, and the video goes on.
    #[test]
    fn a_window_that_moves_over_a_hidden_one_does_not_stop_the_video() {
        let (mut veil, mut all) = (Veil::default(), Vec::new());
        for step in 0..10 {
            let middle = 20 + step * 5;
            let seen = [area(0, 0, middle, 100), area(middle + 10, 0, 100, 100)];
            let now = MILLI(step.unsigned_abs().into()) * 100;
            all.push(veil.looked(now, one(&seen), false).unwrap());
        }
        assert!(all[1..].windows(2).all(|it| it[0] == it[1]), "{all:?}");
    }

    /// A window above it fades in, and until then one sees through it.
    #[test]
    fn what_was_seen_just_now_stays_covered() {
        let mut veil = Veil::default();
        veil.looked(MILLI(0), one(&[area(0, 0, 50, 50)]), false);
        let covered = veil.looked(MILLI(100), one(&[]), false).unwrap();
        assert!(holds(&covered, area(0, 0, 50, 50)));
        let later = veil.looked(MILLI(700), one(&[]), false).unwrap();
        assert!(later.iter().all(|it| it.seen.is_empty()));
    }

    #[test]
    fn a_window_that_came_and_went_makes_everything_unsure() {
        let mut veil = Veil::default();
        veil.looked(MILLI(0), Vec::new(), false);
        assert_eq!(veil.looked(MILLI(100), Vec::new(), true), None);
        assert_eq!(veil.looked(MILLI(500), Vec::new(), false), None);
        let later = veil.looked(MILLI(700), Vec::new(), false);
        assert_eq!(later, Some(Vec::new()));
    }

    /// If nobody has looked for a while, such as in a pause of the computer, what was there before says nothing any more.
    #[test]
    fn the_past_is_forgotten() {
        let mut veil = Veil::default();
        for look in 0..1_000 {
            let place = area(look, 0, look + 10, 10);
            veil.looked(
                MILLI(look.unsigned_abs().into()) * 100,
                one(&[place]),
                false,
            );
        }
        assert!(veil.past.len() < 10);
    }
}
