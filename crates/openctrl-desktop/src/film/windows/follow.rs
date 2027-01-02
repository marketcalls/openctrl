//! Says something about the pointer only if something has changed. Only computes.

use openctrl_core::film::{Pointed, Shape};

/// What one sees of the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Like(Shape),
    Nothing,
}

#[derive(Default)]
pub struct Follow {
    last: Option<((i32, i32), Look)>,
}

impl Follow {
    /// The first time it always says something.
    pub fn next(&mut self, place: (i32, i32), look: Look) -> Option<Pointed> {
        let last = self.last.replace((place, look));
        let is_same = last.is_some_and(|it| it == (place, look));
        // Where one is that nobody sees does not matter.
        let is_still_away = look == Look::Nothing && last.is_some_and(|it| it.1 == look);
        if is_same || is_still_away {
            return None;
        }
        Some(match look {
            Look::Like(shape) => Pointed::Moved(shape),
            Look::Nothing => Pointed::Away,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::draw::{Measure, place_of};
    use super::*;
    use crate::windows::points::Scale;

    #[test]
    fn it_speaks_at_once_and_then_only_if_something_changes() {
        let mut follow = Follow::default();
        let arrow = Look::Like(Shape::Arrow);
        let moved = Some(Pointed::Moved(Shape::Arrow));
        assert_eq!(follow.next((-5, 7), arrow), moved);
        assert_eq!(follow.next((-5, 7), arrow), None);
        assert_eq!(follow.next((-5, 8), arrow), moved);
        let text = follow.next((-5, 8), Look::Like(Shape::Text));
        assert_eq!(text, Some(Pointed::Moved(Shape::Text)));
        assert_eq!(follow.next((-5, 8), Look::Nothing), Some(Pointed::Away));
        assert_eq!(follow.next((90, 8), Look::Nothing), None, "nobody sees it");
        assert_eq!(follow.next((90, 8), arrow), moved);
    }

    #[test]
    fn one_that_is_hidden_from_the_beginning_is_away() {
        let mut follow = Follow::default();
        assert_eq!(follow.next((0, 0), Look::Nothing), Some(Pointed::Away));
    }

    /// The worker draws the pointer where this place is within the place of the picture. So the pixel under the tip of the pointer has
    /// to come out, on every display and in every size.
    #[test]
    fn a_click_lands_on_its_pixel_on_every_display() {
        for factor in [1.0, 1.25, 1.5, 2.0] {
            for (corner, size) in [
                ((0, 0), (1_920_u32, 1_080_u32)),
                ((-3_840, -1_200), (3_840, 2_160)),
                ((1_920, 300), (5_120, 1_440)),
            ] {
                let scale = Scale { corner, factor };
                let measure = Measure::of(size.0, size.1);
                let shows = measure.shows(size.0, size.1);
                let place = place_of(corner, shows, scale);
                for (right, down) in [(0, 0), (1_234, 567), (size.0 - 1, size.1 - 1)] {
                    let pixel = (corner.0 + right as i32, corner.1 + down as i32);
                    let (x, y) = scale.point(pixel);
                    let (width, height) = (measure.size.0 as f32, measure.size.1 as f32);
                    let in_video = (
                        (x - place.x) * width / place.width,
                        (y - place.y) * height / place.height,
                    );
                    let smaller = f64::from(width) / shows.0;
                    let wanted = (f64::from(right) * smaller, f64::from(down) * smaller);
                    let off = (f64::from(in_video.0) - wanted.0).abs();
                    let off = off.max((f64::from(in_video.1) - wanted.1).abs());
                    assert!(
                        off < 0.01,
                        "{factor} {corner:?} {pixel:?}: {in_video:?} {wanted:?}"
                    );
                }
            }
        }
    }
}
