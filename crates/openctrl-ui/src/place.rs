//! Where the window opens.

use gpui::{Bounds, Pixels, Point, Size, point, px, size};

pub const SIZE: Size<Pixels> = size(px(640.0), px(64.0));

/// In the middle of the display with the pointer, a third from its top. All positions count from the top left of the first
/// display, which is the one that is used when the pointer is on none.
pub fn place(displays: &[Bounds<Pixels>], pointer: Point<Pixels>) -> Bounds<Pixels> {
    let with_pointer = displays.iter().find(|display| display.contains(&pointer));
    let display = with_pointer
        .or(displays.first())
        .copied()
        .unwrap_or_default();
    let left = display.origin.x + (display.size.width - SIZE.width) / 2.0;
    let top = display.origin.y + display.size.height / 3.0;
    Bounds::new(point(left, top), SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, point, px, size};

    fn display(x: f32, y: f32, width: f32, height: f32) -> Bounds<gpui::Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[test]
    fn opens_on_the_display_with_the_pointer() {
        let displays = [
            display(0.0, 0.0, 1500.0, 900.0),
            display(1500.0, -300.0, 2000.0, 1200.0),
        ];
        let first = display(430.0, 300.0, 640.0, 64.0);
        let second = display(2180.0, 100.0, 640.0, 64.0);

        assert_eq!(place(&displays, point(px(10.0), px(10.0))), first);
        assert_eq!(place(&displays, point(px(1600.0), px(-200.0))), second);
        // Between two displays, or while one is being unplugged.
        assert_eq!(place(&displays, point(px(-50.0), px(5000.0))), first);
    }
}
