//! From what the source says about the pointer to what stands in its file. Only computes.
//!
//! The source speaks only if something changes, also while nothing is recorded. So what it said last is remembered, and it is written
//! down where the recording begins, where it goes on after a pause, and if the window moves away under a pointer that stands still.

use openctrl_core::film::{Event, Millis, Pointed, Shape};
use openctrl_core::screen::Place;

pub(super) struct Pointer {
    /// What was said last, in points of the screen. Nothing if nobody sees it.
    newest: Option<((f32, f32), Shape)>,
    /// Where the newest picture of the screen was taken, and its size in pixels.
    place: Place,
    size: (f32, f32),
    /// Where it must not be seen, in points of the screen. Nothing if nobody knows that.
    hidden: Option<Vec<Place>>,
    /// Where in the recording that begins which is recorded now. Nothing if nothing is recorded now.
    since: Option<Millis>,
    /// The last thing in the file.
    last: Millis,
    is_away: bool,
}

impl Pointer {
    pub fn new(place: Place, (width, height): (u32, u32)) -> Pointer {
        Pointer {
            newest: None,
            place,
            size: (width as f32, height as f32),
            hidden: Some(Vec::new()),
            since: None,
            last: Millis(0),
            is_away: true,
        }
    }

    /// Ask this again and again, and before everything else here.
    pub fn records_since(&mut self, since: Option<Millis>) -> Option<Event> {
        let is_new = self.since != since;
        self.since = since;
        is_new.then(|| self.stands(since?)).flatten()
    }

    /// The source said this. Without a time it was not recorded.
    pub fn says(&mut self, at: Option<Millis>, place: (f32, f32), what: Pointed) -> Option<Event> {
        self.newest = match what {
            Pointed::Away => None,
            Pointed::Moved(shape) => Some((place, shape)),
            Pointed::Pressed(_) | Pointed::Released(_) => {
                Some((place, self.newest.map_or(Shape::default(), |it| it.1)))
            }
        };
        match at {
            Some(at) => self.event(at, place, what),
            // From just before it went on, and it arrives only now.
            None => self.stands(self.since?),
        }
    }

    /// The newest picture was taken there. Without a time it was not recorded.
    pub fn moves_to(&mut self, at: Option<Millis>, place: Place) -> Option<Event> {
        let is_new = self.place != place;
        self.place = place;
        is_new.then(|| self.stands(at?)).flatten()
    }

    /// From now on it counts as away over these places, or everywhere.
    pub fn hides(&mut self, hidden: Option<Vec<Place>>) {
        self.hidden = hidden;
    }

    /// If one sees it now and did not before, or the other way round, although it stands still.
    pub fn seen_anew(&mut self, at: Option<Millis>) -> Option<Event> {
        let is_seen = self.newest.is_some_and(|it| self.is_seen(it.0));
        (is_seen == self.is_away)
            .then(|| self.stands(at?))
            .flatten()
    }

    fn is_seen(&self, (x, y): (f32, f32)) -> bool {
        // A place that is no number is everywhere, as in the pictures.
        let is_over = |it: &Place| {
            let is_beside = x < it.x || y < it.y || x > it.x + it.width || y > it.y + it.height;
            !is_beside
        };
        let (x_in, y_in) = self.in_picture((x, y));
        let (width, height) = self.size;
        let is_inside = (0.0..width).contains(&x_in) && (0.0..height).contains(&y_in);
        let hidden = self.hidden.as_ref();
        is_inside && hidden.is_some_and(|it| !it.iter().any(is_over))
    }

    /// From points of the screen to pixels of the picture.
    fn in_picture(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let (place, (width, height)) = (self.place, self.size);
        (
            (x - place.x) * width / place.width,
            (y - place.y) * height / place.height,
        )
    }

    fn stands(&mut self, at: Millis) -> Option<Event> {
        match self.newest {
            Some((place, shape)) => self.event(at, place, Pointed::Moved(shape)),
            None => self.event(at, (0.0, 0.0), Pointed::Away),
        }
    }

    fn event(&mut self, at: Millis, place: (f32, f32), what: Pointed) -> Option<Event> {
        let (what, (x, y)) = match self.is_seen(place) {
            true => (what, self.in_picture(place)),
            // Nor does its place stand in the file.
            false => (Pointed::Away, (0.0, 0.0)),
        };
        let was_away = std::mem::replace(&mut self.is_away, what == Pointed::Away);
        if was_away && self.is_away {
            return None;
        }
        // A picture takes longer to get here than the pointer, and the file is in the order of time.
        self.last = self.last.max(at);
        Some(Event {
            at: self.last,
            x,
            y,
            what,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::film::Button;

    const HAND: Pointed = Pointed::Moved(Shape::Hand);
    const PRESSED: Pointed = Pointed::Pressed(Button::Left);

    /// Two pixels for each point.
    fn pointer() -> Pointer {
        let place = Place {
            x: 100.0,
            y: 50.0,
            width: 160.0,
            height: 120.0,
        };
        Pointer::new(place, (320, 240))
    }

    fn event(at: u64, x: f32, what: Pointed) -> Option<Event> {
        Some(Event {
            at: Millis(at),
            x,
            y: 20.0,
            what,
        })
    }

    #[test]
    fn what_was_said_before_it_began_or_in_a_pause_counts_from_there_on() {
        let mut pointer = pointer();
        assert_eq!(pointer.records_since(None), None);
        assert_eq!(pointer.says(None, (110.0, 60.0), HAND), None);
        assert_eq!(pointer.says(None, (120.0, 60.0), PRESSED), None);
        let begins = pointer.records_since(Some(Millis(0)));
        assert_eq!(begins, event(0, 40.0, HAND), "a click is no place");
        assert_eq!(pointer.records_since(Some(Millis(0))), None, "once");
        // One that was on its way.
        let late = pointer.says(None, (130.0, 60.0), HAND);
        assert_eq!(late, event(0, 60.0, HAND));
        let pressed = pointer.says(Some(Millis(70)), (130.0, 60.0), PRESSED);
        assert_eq!(pressed, event(70, 60.0, PRESSED));
        assert_eq!(pointer.records_since(None), None);
        assert_eq!(pointer.says(None, (10.0, 60.0), HAND), None);
        let away = pointer.records_since(Some(Millis(90))).unwrap();
        assert_eq!((away.at, away.what), (Millis(90), Pointed::Away));
        assert_eq!(pointer.says(Some(Millis(95)), (20.0, 60.0), HAND), None);
    }

    #[test]
    fn a_window_that_moves_leaves_the_pointer_where_it_is() {
        let mut pointer = pointer();
        let moved = Place {
            x: 105.0,
            ..pointer.place
        };
        pointer.records_since(Some(Millis(0)));
        assert_eq!(pointer.moves_to(Some(Millis(10)), moved), None, "nobody");
        pointer.says(Some(Millis(80)), (110.0, 60.0), HAND);
        let same = pointer.moves_to(Some(Millis(90)), moved);
        assert_eq!(same, None);
        let back = Place { x: 100.0, ..moved };
        // The picture is older than what the pointer did, and the file is in the order of time.
        let back = pointer.moves_to(Some(Millis(60)), back);
        assert_eq!(back, event(80, 20.0, HAND));
        assert_eq!(pointer.moves_to(None, moved), None, "in a pause");
        let goes_on = pointer.records_since(Some(Millis(100)));
        assert_eq!(goes_on, event(100, 10.0, HAND));
    }
}
