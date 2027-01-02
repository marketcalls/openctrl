//! Lets a person drag a window that has no title bar.
//!
//! Windows itself drags only what it takes for a title bar, and a click on one gives that window the keyboard. The bar and the sign
//! would take it from the app that the person types in. So openctrl moves them: they go along with the mouse until its button is up.

use super::{Panel, is_pressed, pointer, scale};
use crate::panel::carry::{Carried, Mouse, carry};
use crate::panel::displays;
use crate::place::Display;
use gpui::{App, Bounds, Pixels, Point, Window};
use windows::Win32::UI::HiDpi::GetDpiForWindow;

/// The person has just pressed on it. `grip` is where, in points from its top left corner.
pub fn drag(window: &Window, grip: Point<Pixels>, cx: &App) {
    if let Some(panel) = Panel::of(window) {
        carry(panel, TheMouse, grip, cx);
    }
}

struct TheMouse;

impl Mouse for TheMouse {
    fn is_pressed(&self) -> bool {
        is_pressed()
    }

    fn pointer(&self) -> Point<Pixels> {
        pointer()
    }
}

impl Carried for Panel {
    fn is_shown(&self) -> bool {
        Panel::is_shown(self)
    }

    fn bounds(&self) -> Option<Bounds<Pixels>> {
        Panel::bounds(self)
    }

    fn scale(&self) -> f32 {
        // SAFETY: takes any window, also one that is gone.
        scale(unsafe { GetDpiForWindow(self.0) })
    }

    fn displays(&self) -> Vec<Display> {
        displays()
    }

    fn place(&self, at: Bounds<Pixels>) {
        Panel::place(self, at);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::a_window;
    use super::*;
    use crate::panel::carry::Held;
    use gpui::{point, px, size};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, GetForegroundWindow};

    #[test]
    fn it_goes_along_with_the_mouse_and_takes_no_keyboard() {
        let window = a_window();
        let panel = Panel(window);
        panel.prepare();
        let displays = displays();
        let first = displays.first().expect("a computer that shows windows");
        let corner = first.area.origin + point(px(40.0), px(60.0));
        panel.show(Bounds::new(corner, size(px(300.0), px(54.0))), false);
        let before = Panel::bounds(&panel).unwrap();
        let grip = point(px(120.0), px(20.0));
        let pressed = before.origin + grip.map(|side| side * panel.scale());
        let mut held = Held::new(&panel, grip);
        for by in [point(px(35.0), px(-12.0)), point(px(80.0), px(70.0))] {
            held.take_along(&panel, pressed + by);
            let now = Panel::bounds(&panel).unwrap();
            assert_eq!(now, Bounds::new(before.origin + by, before.size));
        }
        // SAFETY: only asks which window has the keyboard, and the window belongs to this thread.
        unsafe {
            assert_ne!(GetForegroundWindow(), window);
            DestroyWindow(window).unwrap();
        }
    }
}
