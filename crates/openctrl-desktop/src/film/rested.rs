//! What the screen looked like when a recording begins or goes on after a pause. If nothing changes, the next picture comes only after
//! half a second, and until then the video would show what was there before the pause. Only computes.

use openctrl_core::film::{Allowed, Piece};
use std::time::Duration;

/// A screen that stands still is told again so often, and a little more for the way. What is older says nothing about now.
const STILL: Duration = Duration::from_millis(600);

/// Holds the newest picture from before.
pub(super) struct Rested<F> {
    /// When the newest one was taken that came.
    came: Duration,
    newest: Option<Allowed<F>>,
}

impl<F> Rested<F> {
    pub fn new() -> Rested<F> {
        Rested {
            came: Duration::ZERO,
            newest: None,
        }
    }

    /// One came from this moment, which is not recorded, and nobody knows yet whether it may be in the video.
    pub fn came(&mut self, at: Duration) {
        self.came = self.came.max(at);
    }

    /// It may be.
    pub fn may_be_seen(&mut self, picture: Allowed<F>) {
        self.newest = Some(picture);
    }

    /// Now it is recorded again. Gives back the picture with which that begins, and its time in the recording. `recorded` says what
    /// of the time between two moments is recorded.
    pub fn goes_on(
        &mut self,
        recorded: impl Fn(Duration, Duration) -> Vec<Piece>,
    ) -> Option<(Duration, Allowed<F>)> {
        // If a newer one was refused or has not been looked at, something may have changed since this one.
        let picture = self.newest.take().filter(|it| it.at == self.came)?;
        let parts = recorded(picture.at, picture.at + STILL);
        Some((parts.first()?.at, picture))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::film::Course;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    fn picture(at: u64) -> Allowed<u64> {
        Allowed {
            at: MILLI(at),
            cover: Vec::new(),
            frame: at,
        }
    }

    /// Began after a second, and had a pause from 3 to 5 seconds.
    fn course() -> Course {
        let mut course = Course::new(MILLI(1_000));
        assert!(course.begin(MILLI(1_000)));
        assert!(course.pause(MILLI(3_000)));
        assert!(course.go_on(MILLI(5_000)));
        course
    }

    /// Those that came in the pause, and those of them that may be seen.
    fn goes_on(came: &[u64], allowed: &[u64]) -> Option<(Duration, u64)> {
        let mut rested = Rested::new();
        came.iter().for_each(|it| rested.came(MILLI(*it)));
        allowed
            .iter()
            .for_each(|it| rested.may_be_seen(picture(*it)));
        let course = course();
        let first = rested.goes_on(|from, to| course.pieces(from, to));
        assert!(rested.goes_on(|from, to| course.pieces(from, to)).is_none());
        first.map(|(at, it)| (at, it.frame))
    }

    #[test]
    fn it_goes_on_with_the_newest_picture_of_the_pause() {
        let all = [4_100, 4_500, 4_900];
        assert_eq!(goes_on(&all, &all), Some((MILLI(2_000), 4_900)));
        assert_eq!(goes_on(&[700], &[700]), Some((MILLI(0), 700)));
    }

    /// Or something from the pause would be in the video that was gone when it went on.
    #[test]
    fn a_picture_that_may_be_out_of_date_is_not_used() {
        assert_eq!(goes_on(&[4_500, 4_900], &[4_500]), None, "a newer one");
        assert_eq!(goes_on(&[4_300], &[4_300]), None, "too old");
        assert_eq!(goes_on(&[], &[]), None);
    }
}
