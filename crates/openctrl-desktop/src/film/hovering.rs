//! Keeps the pointer out of the video while it is over something hidden. Where somebody presses there can be a secret, such as on a
//! keyboard on the screen for a password, and the pointer is drawn over the pictures afterwards.
//!
//! Nobody knows at once what is under it. So what it does waits for the next look at the windows, as the pictures do. Only computes.

use super::pointing::Pointer;
use openctrl_core::film::{Check, Event, Millis, Pointed};
use openctrl_core::screen::Place;
use std::collections::VecDeque;
use std::time::Duration;

/// So far two looks may be apart and still tell what was between them. A browser that opens a page can keep everybody waiting for more
/// than a second, and just the click that opened it belongs in the video.
const APART: Duration = Duration::from_secs(3);

/// Something that happened at this moment, by the clock.
enum Deed {
    Said(Duration, (f32, f32), Pointed),
    /// What is recorded was there in a picture.
    MovedTo(Duration, Place),
}

impl Deed {
    fn at(&self) -> Duration {
        let (Deed::Said(at, ..) | Deed::MovedTo(at, _)) = self;
        *at
    }
}

pub(super) struct Hovering {
    pointer: Pointer,
    waiting: VecDeque<Deed>,
    /// Where something hidden was at the last good look, and when that began.
    hidden: Vec<Place>,
    looked: Duration,
}

impl Hovering {
    /// Somebody looks for the first time directly after this moment.
    pub fn new(pointer: Pointer, now: Duration) -> Hovering {
        Hovering {
            pointer,
            waiting: VecDeque::new(),
            hidden: Vec::new(),
            looked: now,
        }
    }

    /// See [`Pointer::records_since`].
    pub fn records_since(&mut self, since: Option<Millis>) -> Option<Event> {
        self.pointer.records_since(since)
    }

    /// The source said this, in points of the screen.
    pub fn says(&mut self, at: Duration, place: (f32, f32), what: Pointed) {
        self.waiting.push_back(Deed::Said(at, place, what));
    }

    /// A picture was taken there.
    pub fn moves_to(&mut self, at: Duration, place: Place) {
        self.waiting.push_back(Deed::MovedTo(at, place));
    }

    /// Somebody has seen where everything is. Gives back what may be written down now. `recorded` says where in the recording a moment
    /// is, if it was recorded.
    pub fn looked(
        &mut self,
        check: &Check,
        recorded: impl Fn(Duration) -> Option<Millis>,
    ) -> Vec<Event> {
        let is_sure = check.to.saturating_sub(self.looked) <= APART;
        let now = check.hidden.iter().flat_map(|it| &it.seen);
        let now: Vec<Place> = now.copied().collect();
        // Nobody knows when something came or went, so what happened in between counts with both.
        let mut both = std::mem::replace(&mut self.hidden, now.clone());
        both.extend(&now);
        self.looked = check.from;
        self.pointer.hides(is_sure.then_some(both));
        let mut events = Vec::new();
        while let Some(deed) = self.waiting.pop_front_if(|it| it.at() <= check.from) {
            events.extend(match deed {
                Deed::Said(at, place, what) => self.pointer.says(recorded(at), place, what),
                Deed::MovedTo(at, place) => self.pointer.moves_to(recorded(at), place),
            });
        }
        self.pointer.hides(Some(now));
        events.extend(self.pointer.seen_anew(recorded(check.from)));
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::film::{Button, Kept, Shape};

    const MILLI: fn(u64) -> Duration = Duration::from_millis;
    const HAND: Pointed = Pointed::Moved(Shape::Hand);
    const PRESSED: Pointed = Pointed::Pressed(Button::Left);

    /// One pixel for each point, and the recording begins with the clock.
    fn hovering() -> Hovering {
        let place = Place {
            width: 300.0,
            height: 200.0,
            ..Place::default()
        };
        let mut hovering = Hovering::new(Pointer::new(place, (300, 200)), Duration::ZERO);
        assert_eq!(hovering.records_since(Some(Millis(0))), None);
        hovering
    }

    /// Somebody hidden is there, 50 points wide.
    fn check(from: u64, hidden: Option<f32>) -> Check {
        let place = |x| Place {
            x,
            y: 0.0,
            width: 50.0,
            height: 200.0,
        };
        let hidden = hidden.map(|x| Kept {
            number: 7,
            seen: vec![place(x)],
            is_doubtful: false,
        });
        Check {
            from: MILLI(from),
            to: MILLI(from + 5),
            hidden: hidden.into_iter().collect(),
        }
    }

    fn look(it: &mut Hovering, from: u64, hidden: Option<f32>) -> Vec<(u64, f32, Pointed)> {
        let events = it.looked(&check(from, hidden), |at| Some(at.into()));
        events.iter().map(|it| (it.at.0, it.x, it.what)).collect()
    }

    fn away(events: &[(u64, f32, Pointed)], at: u64) -> bool {
        matches!(events, [(from, _, Pointed::Away)] if *from == at)
    }

    #[test]
    fn nobody_sees_what_the_pointer_does_over_something_hidden() {
        let mut it = hovering();
        assert_eq!(look(&mut it, 0, None), []);
        it.says(MILLI(10), (20.0, 50.0), HAND);
        it.says(MILLI(20), (110.0, 50.0), HAND);
        it.says(MILLI(30), (110.0, 50.0), PRESSED);
        it.says(MILLI(150), (200.0, 50.0), HAND);
        // It opened after the last look, so nobody knows since when it was there.
        let seen = look(&mut it, 100, Some(100.0));
        assert_eq!(seen[0], (10, 20.0, HAND));
        assert!(away(&seen[1..], 20), "{seen:?}");
        // It has gone away again, and may still have been there.
        it.says(MILLI(160), (120.0, 50.0), PRESSED);
        let seen = look(&mut it, 200, None);
        assert_eq!(seen[0], (150, 200.0, HAND));
        assert!(away(&seen[1..2], 160), "{seen:?}");
        // The pointer stands still there, and now one may see it.
        assert_eq!(seen[2], (200, 120.0, HAND));
        assert_eq!(look(&mut it, 300, None), []);
        // Something hidden opens under it.
        assert!(away(&look(&mut it, 400, Some(100.0)), 400));
        assert_eq!(look(&mut it, 500, Some(100.0)), []);
    }

    /// The click on a link, while the browser does not say its page for a moment.
    #[test]
    fn a_click_is_not_lost_because_a_look_takes_long() {
        for (next, is_seen) in [(1_500, true), (9_000, false)] {
            let mut it = hovering();
            it.says(MILLI(5), (20.0, 50.0), HAND);
            look(&mut it, 10, None);
            it.says(MILLI(20), (20.0, 50.0), PRESSED);
            let seen = look(&mut it, next, None);
            let is_there = seen.contains(&(20, 20.0, PRESSED));
            assert_eq!(is_there, is_seen, "{seen:?}");
        }
    }
}
