//! Where the recorded window was at which moment. Its pictures arrive a little later than Windows says where it is now. Only computes.

use std::collections::VecDeque;
use std::time::Duration;

/// In pixels over all displays.
pub type Corner = (i32, i32);

/// A picture is on its way for some tenths of a second at most, and somebody asks for the corner at every picture.
const MOST: usize = 200;

#[derive(Default)]
pub struct Corners {
    /// Since when it is there, the newest at the end.
    all: VecDeque<(Duration, Corner)>,
}

impl Corners {
    /// Say this again and again, with where it is `now`.
    pub fn read(&mut self, now: Duration, corner: Corner) {
        if self.all.back().is_some_and(|it| it.1 == corner) {
            return;
        }
        if self.all.len() >= MOST {
            self.all.pop_front();
        }
        self.all.push_back((now, corner));
    }

    /// Where it was then, as far as somebody has asked. Nothing if nobody ever did.
    pub fn at(&self, moment: Duration) -> Option<Corner> {
        let before = self.all.iter().rev().find(|it| it.0 <= moment);
        before.or(self.all.front()).map(|it| it.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn a_picture_that_comes_late_belongs_to_where_the_window_was() {
        let mut corners = Corners::default();
        assert_eq!(corners.at(MILLI(5)), None);
        corners.read(MILLI(100), (10, 20));
        assert_eq!(corners.at(MILLI(50)), Some((10, 20)), "nobody knows better");
        corners.read(MILLI(150), (10, 20));
        corners.read(MILLI(200), (50, 20));
        assert_eq!(corners.at(MILLI(190)), Some((10, 20)));
        assert_eq!(corners.at(MILLI(200)), Some((50, 20)));
        corners.read(MILLI(240), (10, 20));
        assert_eq!(corners.at(MILLI(230)), Some((50, 20)));
        assert_eq!(corners.at(MILLI(900)), Some((10, 20)), "back again");
    }

    #[test]
    fn a_window_that_is_dragged_for_an_hour_fills_no_memory() {
        let mut corners = Corners::default();
        for now in 0..10_000 {
            corners.read(MILLI(now), (now as i32, 0));
        }
        assert_eq!(corners.all.len(), MOST);
        assert_eq!(corners.at(MILLI(9_990)), Some((9_990, 0)));
    }
}
