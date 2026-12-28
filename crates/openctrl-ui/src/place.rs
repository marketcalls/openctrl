//! Where the bar is on the screen. Positions count from the top left of the first display, in the units of the system: points on
//! macOS, pixels on Windows. Sizes are always in points.

use crate::scene_view::ECHO;
use gpui::{Bounds, Pixels, Point, Size, point, px, size};

/// Of the bar and of every card.
pub const WIDTH: Pixels = px(420.0);

/// The bar with one line of text, and the room for the lines of finished steps.
pub const SMALLEST: Size<Pixels> = size(px(433.0), px(63.0));

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    /// The part that no menu bar, dock or task bar covers.
    pub area: Bounds<Pixels>,
    /// Units of the system per point. Always 1 on macOS.
    pub scale: f32,
}

/// Where a person dragged the bar, in points from the top left of the display it was on.
pub type Moved = Option<Point<Pixels>>;

/// Where the window belongs when it opens: on the display with the pointer, or else on the first one.
pub fn open_at(displays: &[Display], pointer: Point<Pixels>, moved: Moved) -> Point<Pixels> {
    let with_pointer = displays.iter().find(|d| d.area.contains(&pointer));
    let Some(display) = with_pointer.or(displays.first()) else {
        return Point::default();
    };
    let area = display.area;
    let from_corner = moved.unwrap_or_else(|| {
        // The bar itself is in the middle, a third from the top. The room for finished steps does not count.
        let left = (area.size.width / display.scale - WIDTH) / 2.0;
        point(left - ECHO, area.size.height / display.scale / 3.0 - ECHO)
    });
    let corner = area.origin + from_corner.map(|side| side * display.scale);
    inside(area, corner, in_units(SMALLEST, display.scale))
}

/// How far from the edge, in points.
const FROM_BOTTOM: Pixels = px(72.0);

/// In the middle above the bottom of the display with the pointer, where it hides little of what a person writes.
pub fn at_bottom(
    displays: &[Display],
    pointer: Point<Pixels>,
    size: Size<Pixels>,
) -> Bounds<Pixels> {
    let with_pointer = displays.iter().find(|d| d.area.contains(&pointer));
    let Some(display) = with_pointer.or(displays.first()) else {
        return Bounds::new(Point::default(), size);
    };
    let (area, size) = (display.area, in_units(size, display.scale));
    let left = area.origin.x + (area.size.width - size.width) / 2.0;
    let top = area.bottom() - size.height - FROM_BOTTOM * display.scale;
    Bounds::new(inside(area, point(left, top), size), size)
}

/// The window with `corner` as its top left, moved only as far as needed to show all of it.
pub fn fit(displays: &[Display], corner: Point<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    let Some(display) = display_of(displays, corner) else {
        return Bounds::new(corner, size);
    };
    let size = in_units(size, display.scale);
    Bounds::new(inside(display.area, corner, size), size)
}

/// What to remember after the person dragged the window to `corner`.
pub fn moved(displays: &[Display], corner: Point<Pixels>) -> Moved {
    let display = display_of(displays, corner)?;
    Some((corner - display.area.origin).map(|side| side / display.scale))
}

/// The display that shows the middle of the bar, or else the nearest one.
fn display_of(displays: &[Display], corner: Point<Pixels>) -> Option<Display> {
    let away = |display: &Display| {
        let middle = Bounds::new(corner, in_units(SMALLEST, display.scale)).center();
        let nearest = middle
            .max(&display.area.origin)
            .min(&display.area.bottom_right());
        f32::from((middle.x - nearest.x).abs() + (middle.y - nearest.y).abs())
    };
    let nearest = |a: &&Display, b: &&Display| away(a).total_cmp(&away(b));
    displays.iter().min_by(nearest).copied()
}

fn in_units(size: Size<Pixels>, scale: f32) -> Size<Pixels> {
    size.map(|side| side * scale)
}

/// If there is not enough room, the top left corner is what a person has to see.
fn inside(area: Bounds<Pixels>, corner: Point<Pixels>, size: Size<Pixels>) -> Point<Pixels> {
    let last = area.bottom_right() - point(size.width, size.height);
    corner.min(&last).max(&area.origin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f32, y: f32, width: f32, height: f32) -> Display {
        Display {
            area: Bounds::new(point(px(x), px(y)), size(px(width), px(height))),
            scale: 1.0,
        }
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    /// The second display is to the right of the first and higher up.
    fn displays() -> [Display; 2] {
        [
            area(0.0, 30.0, 1500.0, 900.0),
            area(1500.0, -300.0, 2000.0, 1200.0),
        ]
    }

    #[test]
    fn opens_in_the_middle_of_the_display_with_the_pointer() {
        // The bar itself is in the middle, not the window with its room for finished steps.
        let first = at(1500.0 / 2.0 - 210.0 - 13.0, 30.0 + 300.0 - 13.0);
        let second = at(2500.0 - 210.0 - 13.0, -300.0 + 400.0 - 13.0);
        assert_eq!(open_at(&displays(), at(10.0, 40.0), None), first);
        assert_eq!(open_at(&displays(), at(1600.0, -200.0), None), second);
        // Between two displays, or while one is being unplugged.
        assert_eq!(open_at(&displays(), at(-50.0, 5000.0), None), first);
    }

    #[test]
    fn opens_again_where_the_person_put_it_on_every_display() {
        let put = moved(&displays(), at(100.0, 700.0));
        assert_eq!(open_at(&displays(), at(10.0, 40.0), put), at(100.0, 700.0));
        assert_eq!(
            open_at(&displays(), at(1600.0, 0.0), put),
            at(1600.0, 370.0)
        );
        // From the far corner of a large display it still opens inside a small one.
        let put = moved(&displays(), at(3000.0, 800.0));
        let small = [area(0.0, 30.0, 1000.0, 600.0)];
        assert_eq!(
            open_at(&small, at(10.0, 40.0), put),
            at(1000.0 - 433.0, 630.0 - 63.0)
        );
    }

    #[test]
    fn a_bubble_stands_above_the_bottom_and_grows_upwards() {
        let mut displays = displays();
        let wide = |height| size(px(360.0), px(height));
        let low = at_bottom(&displays, at(10.0, 40.0), wide(60.0));
        assert_eq!(low.origin, at(570.0, 930.0 - 60.0 - 72.0));
        let high = at_bottom(&displays, at(10.0, 40.0), wide(160.0));
        assert_eq!(high.bottom(), low.bottom());
        displays[1].scale = 2.0;
        let large = at_bottom(&displays, at(1600.0, 0.0), wide(60.0));
        assert_eq!(large.size, size(px(720.0), px(120.0)));
        assert_eq!(large.origin, at(2500.0 - 360.0, 900.0 - 120.0 - 144.0));
    }

    #[test]
    fn a_card_that_does_not_fit_below_grows_upwards() {
        let displays = displays();
        let tall = size(px(433.0), px(300.0));
        let fits = fit(&displays, at(100.0, 200.0), tall);
        assert_eq!(fits.origin, at(100.0, 200.0));
        let low = fit(&displays, at(100.0, 800.0), tall);
        assert_eq!(low.origin, at(100.0, 930.0 - 300.0));
        assert_eq!(low.size, tall);
        // Half over the edge to the right, and there is no other display there.
        let beside = fit(&displays[..1], at(1400.0, 200.0), tall);
        assert_eq!(beside.origin, at(1500.0 - 433.0, 200.0));
    }

    #[test]
    fn a_card_higher_than_the_display_shows_its_top() {
        let high = size(px(433.0), px(2000.0));
        let window = fit(&displays(), at(100.0, 200.0), high);
        assert_eq!(window.origin, at(100.0, 30.0));
    }

    #[test]
    fn a_display_with_larger_text_gets_a_larger_window_at_the_same_place() {
        let mut displays = displays();
        displays[1].scale = 1.5;
        let on_second = open_at(&displays, at(1600.0, 0.0), None);
        let middle = 1500.0 + 1000.0 - (210.0 + 13.0) * 1.5;
        assert_eq!(on_second, at(middle, -300.0 + 400.0 - 13.0 * 1.5));
        let window = fit(&displays, on_second, SMALLEST);
        assert_eq!(window.size, size(px(433.0 * 1.5), px(63.0 * 1.5)));

        // Dragged there, it is at the same place in points on the other one.
        let put = moved(&displays, at(1500.0 + 150.0, -300.0 + 300.0));
        assert_eq!(open_at(&displays, at(10.0, 40.0), put), at(100.0, 230.0));
    }
}
