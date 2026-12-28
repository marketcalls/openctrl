//! Where the bar is on the screen. All positions count from the top left of the first display.

use crate::scene_view::ECHO;
use gpui::{Bounds, Pixels, Point, Size, point, px, size};

/// Of the bar and of every card.
pub const WIDTH: Pixels = px(420.0);

/// The bar with one line of text, and the room for the lines of finished steps.
pub const SMALLEST: Size<Pixels> = size(px(433.0), px(63.0));

/// Where a person dragged the bar, from the top left of the display it was on.
pub type Moved = Option<Point<Pixels>>;

/// Where the window belongs when it opens: on the display with the pointer. `displays` are the parts that no menu bar or dock
/// covers, the first one is used when the pointer is on none.
pub fn open_at(displays: &[Bounds<Pixels>], pointer: Point<Pixels>, moved: Moved) -> Point<Pixels> {
    let with_pointer = displays.iter().find(|display| display.contains(&pointer));
    let display = with_pointer.or(displays.first());
    let display = display.copied().unwrap_or_default();
    let from_corner = moved.unwrap_or_else(|| {
        // The bar itself is in the middle, a third from the top. The room for finished steps does not count.
        let left = (display.size.width - WIDTH) / 2.0;
        point(left - ECHO, display.size.height / 3.0 - ECHO)
    });
    inside(display, display.origin + from_corner, SMALLEST)
}

/// The window with `corner` as its top left, moved only as far as needed to show all of it.
pub fn fit(
    displays: &[Bounds<Pixels>],
    corner: Point<Pixels>,
    size: Size<Pixels>,
) -> Bounds<Pixels> {
    let origin = match display_of(displays, corner) {
        Some(display) => inside(display, corner, size),
        None => corner,
    };
    Bounds::new(origin, size)
}

/// What to remember after the person dragged the window to `corner`.
pub fn moved(displays: &[Bounds<Pixels>], corner: Point<Pixels>) -> Moved {
    display_of(displays, corner).map(|display| corner - display.origin)
}

/// The display that shows the middle of the bar, or else the nearest one.
fn display_of(displays: &[Bounds<Pixels>], corner: Point<Pixels>) -> Option<Bounds<Pixels>> {
    let middle = Bounds::new(corner, SMALLEST).center();
    let away = |display: &Bounds<Pixels>| {
        let nearest = middle.max(&display.origin).min(&display.bottom_right());
        f32::from((middle.x - nearest.x).abs() + (middle.y - nearest.y).abs())
    };
    let nearest = |a: &&Bounds<Pixels>, b: &&Bounds<Pixels>| away(a).total_cmp(&away(b));
    displays.iter().min_by(nearest).copied()
}

/// If there is not enough room, the top left corner is what a person has to see.
fn inside(display: Bounds<Pixels>, corner: Point<Pixels>, size: Size<Pixels>) -> Point<Pixels> {
    let last = display.bottom_right() - point(size.width, size.height);
    corner.min(&last).max(&display.origin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    /// The second display is to the right of the first and higher up.
    fn displays() -> [Bounds<Pixels>; 2] {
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
}
