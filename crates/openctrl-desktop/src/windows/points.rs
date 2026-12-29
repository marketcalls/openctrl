//! Pixels and points.
//!
//! Windows counts in pixels over all displays together, and each display has its own scale. The rest of openctrl counts in
//! points from the top left of the first display. This is how they relate:
//!
//! - The top left corner of a display has the same numbers in both.
//! - Inside a display, a point is as many pixels as the display is scaled. At 150 percent that is one and a half.
//!
//! So the first display begins at 0, 0, displays never cover each other (in points they only get smaller), and a control has
//! the same size in points on every display. Between two displays there can be a gap that no pixel belongs to.
//!
//! Everything that belongs to one window (its controls, its menus, its picture, a click in it) is converted with the display
//! that the window is on, also where the window hangs over to the next one. So inside a window straight lines stay straight,
//! and what is found in a picture is where it was on the screen.

use super::aim;
use openctrl_core::action::{Direction, Position};
use openctrl_core::screen::Place;

/// In pixels. `right` and `bottom` are the first ones that do not belong to it any more, as Windows counts them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Area {
    pub fn width(&self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub fn height(&self) -> i32 {
        self.bottom.saturating_sub(self.top)
    }

    pub fn is_empty(&self) -> bool {
        self.width() <= 0 || self.height() <= 0
    }

    pub fn middle(&self) -> (i32, i32) {
        (self.left + self.width() / 2, self.top + self.height() / 2)
    }

    pub fn holds(&self, (x, y): (i32, i32)) -> bool {
        (self.left..self.right).contains(&x) && (self.top..self.bottom).contains(&y)
    }

    /// Where to try a click, in the order of `aim::spots`.
    pub fn spots(&self) -> [(i32, i32); 9] {
        let place = Place {
            x: self.left as f32,
            y: self.top as f32,
            width: self.width() as f32,
            height: self.height() as f32,
        };
        aim::spots(place).map(|(x, y)| (x.floor() as i32, y.floor() as i32))
    }

    /// The part that both have, if there is one.
    pub fn overlap(&self, other: Area) -> Option<Area> {
        let both = Area {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (!both.is_empty()).then_some(both)
    }
}

/// How the display that a window is on counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    /// Of the display, the same in pixels and in points.
    pub corner: (i32, i32),
    /// Pixels for each point.
    pub factor: f32,
}

impl Scale {
    pub fn point(&self, (x, y): (i32, i32)) -> (f32, f32) {
        let one = |pixel: i32, corner: i32| corner as f32 + (pixel - corner) as f32 / self.factor;
        (one(x, self.corner.0), one(y, self.corner.1))
    }

    /// The pixel that this point is in.
    pub fn pixel(&self, x: f32, y: f32) -> (i32, i32) {
        // A hair more, because three divided by one and a half and multiplied again is a little less than three.
        let one = |point: f32, corner: i32| {
            corner.saturating_add(((point - corner as f32) * self.factor + 0.01).floor() as i32)
        };
        (one(x, self.corner.0), one(y, self.corner.1))
    }

    pub fn place(&self, area: Area) -> Place {
        let (x, y) = self.point((area.left, area.top));
        Place {
            x,
            y,
            width: area.width() as f32 / self.factor,
            height: area.height() as f32 / self.factor,
        }
    }
}

impl Default for Scale {
    fn default() -> Scale {
        Scale {
            corner: (0, 0),
            factor: 1.0,
        }
    }
}

/// Where the mouse input of Windows wants a pixel: on a square of 65,536 steps over all displays together. The middle of the
/// pixel, so that rounding never leads to the one beside it.
pub fn on_square((x, y): (i32, i32), displays: Area) -> (i32, i32) {
    let one = |pixel: i32, first: i32, pixels: i32| {
        let half_steps = (i64::from(pixel) - i64::from(first)) * 2 + 1;
        (half_steps * 65_536 / (i64::from(pixels.max(1)) * 2)) as i32
    };
    (
        one(x, displays.left, displays.width()),
        one(y, displays.top, displays.height()),
    )
}

/// Where a window has to be put so that a person sees it in this position. `outer` is the window as Windows counts it, and
/// `seen` the part of it without the invisible borders to the left, to the right and below. Nothing for the positions that
/// Windows has a word of its own for.
pub fn arranged(position: Position, free: Area, outer: Area, seen: Area) -> Option<Area> {
    let middle = free.middle().0;
    let half = match position {
        Position::Left => Area {
            right: middle,
            ..free
        },
        Position::Right => Area {
            left: middle,
            ..free
        },
        _ => return None,
    };
    Some(Area {
        left: half.left - (seen.left - outer.left),
        top: half.top - (seen.top - outer.top),
        right: half.right + (outer.right - seen.right),
        bottom: half.bottom + (outer.bottom - seen.bottom),
    })
}

/// Whether the window went where it should. Some cannot get as small as half a display, but then they still begin at its edge.
pub fn is_arranged(position: Position, free: Area, seen: Area) -> bool {
    const ABOUT: u32 = 3;
    let near = |a: i32, b: i32| a.abs_diff(b) <= ABOUT;
    let middle = free.middle().0;
    let fits = match position {
        Position::Left => near(seen.left, free.left) && seen.right + 3 >= middle,
        Position::Right => near(seen.left, middle) || near(seen.right, free.right),
        _ => return true,
    };
    fits && near(seen.top, free.top)
}

/// Whether a window is alone on its display. One that is only maximized can cover all of it, too, if the task bar hides. It keeps
/// its title.
pub fn is_full_screen(seen: Area, display: Area, maximized_with_title: bool) -> bool {
    let covers = seen.left <= display.left
        && seen.top <= display.top
        && seen.right >= display.right
        && seen.bottom >= display.bottom;
    covers && !maximized_with_title
}

/// Where a scroll bar has to go, in percent of its way. `seen` is how much of the content can be seen at once, in percent.
/// Nothing if this is no distance to scroll.
pub fn scrolled(now: f64, seen: f64, pages: f32, forward: bool) -> Option<f64> {
    if !(is_a_distance(pages) && (0.0..100.0).contains(&seen) && now.is_finite()) {
        return None;
    }
    // The way of the bar is all of the content but the one page that can be seen.
    let page = seen / (100.0 - seen) * 100.0;
    let way = page * f64::from(pages);
    Some((now + if forward { way } else { -way }).clamp(0.0, 100.0))
}

pub fn is_a_distance(pages: f32) -> bool {
    pages > 0.0 && pages <= 50.0
}

/// What a wheel turns for one notch.
const NOTCH: f32 = 120.0;
/// About as far as most apps go for that, in points.
const NOTCH_GOES: f32 = 100.0;

/// The turns of a wheel for a distance in pages of this place: down, then to the right. Each is one input, so that content that
/// loads while scrolling can follow.
pub fn turns(direction: Direction, pages: f32, view: Place) -> Option<Vec<(i32, i32)>> {
    if !is_a_distance(pages) {
        return None;
    }
    let (page, down, right) = match direction {
        Direction::Up => (view.height, -1, 0),
        Direction::Down => (view.height, 1, 0),
        Direction::Left => (view.width, 0, -1),
        Direction::Right => (view.width, 0, 1),
    };
    let mut left = (page * pages / NOTCH_GOES * NOTCH).round() as i32;
    let mut turns = Vec::new();
    while left > 0 {
        let step = left.min(3 * NOTCH as i32);
        left -= step;
        turns.push((step * down, step * right));
    }
    Some(turns)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    /// A laptop at 150 percent, a display at 100 percent on its left, and one at 175 percent to the right and higher up.
    const DISPLAYS: [(Scale, (i32, i32)); 3] = [
        (scale(0, 0, 1.5), (2880, 1800)),
        (scale(-1920, 0, 1.0), (1920, 1080)),
        (scale(2880, -700, 1.75), (3840, 2160)),
    ];

    const fn scale(x: i32, y: i32, factor: f32) -> Scale {
        Scale {
            corner: (x, y),
            factor,
        }
    }

    #[test]
    fn a_pixel_comes_back_as_the_same_pixel_on_every_display() {
        for (scale, (width, height)) in DISPLAYS {
            let (left, top) = scale.corner;
            for step in 0..width.max(height) {
                let pixel = (left + step.min(width - 1), top + step.min(height - 1));
                let (x, y) = scale.point(pixel);
                assert_eq!(scale.pixel(x, y), pixel, "{scale:?}");
            }
        }
    }

    #[test]
    fn the_first_display_begins_at_zero_and_displays_never_cover_each_other() {
        assert_eq!(DISPLAYS[0].0.point((0, 0)), (0.0, 0.0));
        let places = DISPLAYS.map(|(scale, (width, height))| {
            let (x, y) = scale.corner;
            scale.place(area(x, y, x + width, y + height))
        });
        assert_eq!((places[0].width, places[0].height), (1920.0, 1200.0));
        for (index, a) in places.iter().enumerate() {
            for b in &places[index + 1..] {
                let apart = a.x + a.width <= b.x || b.x + b.width <= a.x;
                assert!(apart, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_control_has_the_same_size_in_points_on_every_display() {
        for (scale, _) in DISPLAYS {
            let side = (70.0 * scale.factor) as i32;
            let (x, y) = scale.corner;
            let place = scale.place(area(x, y, x + side, y + side));
            assert!((place.width - 70.0).abs() < 1.0, "{place:?}");
        }
    }

    /// Half of the window is on the next display, which counts differently.
    #[test]
    fn what_hangs_over_to_the_next_display_is_where_the_picture_shows_it() {
        let (laptop, _) = DISPLAYS[0];
        let window = area(2400, 300, 3600, 900);
        let place = laptop.place(window);
        let button = area(3300, 700, 3400, 740);
        // A picture has a pixel for every pixel, and what stands for a point in it is only divided.
        let (x, y) = laptop.point((button.left, button.top));
        let across = (x - place.x) / place.width;
        let down = (y - place.y) / place.height;
        assert!((across - 900.0 / 1200.0).abs() < 1e-4);
        assert!((down - 400.0 / 600.0).abs() < 1e-4);
        assert_eq!(laptop.pixel(x, y), (3300, 700));
    }

    #[test]
    fn the_mouse_goes_to_exactly_this_pixel() {
        for displays in [area(0, 0, 1024, 768), area(-1920, -700, 6720, 1800)] {
            let width = i64::from(displays.width());
            for x in displays.left..displays.right {
                let (step, _) = on_square((x, displays.top), displays);
                // Windows divides by one of these, depending on who describes it.
                for all in [65_536, 65_535] {
                    let pixel = i64::from(step) * width / all;
                    assert_eq!(pixel + i64::from(displays.left), i64::from(x));
                }
            }
        }
    }

    #[test]
    fn a_window_in_full_screen_is_told_from_a_maximized_one() {
        let display = area(0, 0, 1920, 1080);
        assert!(is_full_screen(display, display, false));
        assert!(!is_full_screen(display, display, true));
        // The task bar can be seen.
        assert!(!is_full_screen(area(0, 0, 1920, 1040), display, false));
        // The display on the left of it.
        assert!(!is_full_screen(area(-1920, 0, 0, 1080), display, false));
    }

    #[test]
    fn half_a_display_has_no_gap_from_the_invisible_borders() {
        let free = area(0, 0, 1920, 1040);
        // Windows 11 at 100 percent: 7 invisible pixels to the left, to the right and below.
        let (outer, seen) = (area(100, 100, 900, 700), area(107, 100, 893, 693));
        let left = arranged(Position::Left, free, outer, seen).unwrap();
        assert_eq!(left, area(-7, 0, 967, 1047));
        let right = arranged(Position::Right, free, outer, seen).unwrap();
        assert_eq!(right, area(953, 0, 1927, 1047));
        assert_eq!(arranged(Position::Full, free, outer, seen), None);
        assert!(is_arranged(Position::Left, free, area(0, 0, 960, 1040)));
        assert!(!is_arranged(Position::Left, free, area(107, 100, 893, 693)));
        // It refuses to get smaller than this.
        assert!(is_arranged(Position::Left, free, area(0, 0, 1200, 1040)));
        assert!(is_arranged(Position::Right, free, area(960, 0, 2160, 1040)));
        assert!(!is_arranged(Position::Right, free, area(0, 0, 960, 1040)));
    }

    #[test]
    fn half_a_page_is_half_of_what_can_be_seen() {
        // A fifth can be seen, so there are four more pages below it.
        assert_eq!(scrolled(0.0, 20.0, 1.0, true), Some(25.0));
        assert_eq!(scrolled(50.0, 20.0, 0.5, false), Some(37.5));
        assert_eq!(scrolled(90.0, 20.0, 3.0, true), Some(100.0));
        assert_eq!(scrolled(0.0, 100.0, 1.0, true), None);
        let view = Place {
            width: 300.0,
            height: 1000.0,
            ..Place::default()
        };
        let down = turns(Direction::Down, 0.5, view).unwrap();
        assert_eq!(down, [(360, 0), (240, 0)]);
        assert_eq!(turns(Direction::Left, 0.1, view).unwrap(), [(0, -36)]);
    }

    #[test]
    fn a_distance_that_makes_no_sense_scrolls_nothing() {
        for pages in [0.0, -1.0, f32::NAN, f32::INFINITY, 1e9] {
            assert_eq!(turns(Direction::Down, pages, Place::default()), None);
            assert_eq!(scrolled(0.0, 20.0, pages, true), None);
        }
    }

    #[test]
    fn what_only_touches_is_outside() {
        let view = area(0, 0, 100, 100);
        assert_eq!(view.overlap(area(100, 0, 150, 100)), None);
        assert_eq!(
            view.overlap(area(90, 0, 150, 50)),
            Some(area(90, 0, 100, 50))
        );
        assert!(view.holds((99, 0)) && !view.holds((100, 0)));
    }
}
