//! Lets a person drag a window that has no title bar.
//!
//! Windows itself drags only what it takes for a title bar, and a click on one gives that window the keyboard. The bar and the sign
//! would take it from the app that the person types in. So openctrl moves them: they go along with the mouse until its button is up.

use super::{Panel, pointer};
use gpui::{App, Bounds, Pixels, Point, Window};
use std::time::Duration;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_SWAPBUTTON, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos,
};

/// So often that it looks like one movement.
const GOES_ALONG: Duration = Duration::from_millis(10);

/// The person has just pressed on it.
pub fn drag(window: &Window, cx: &App) {
    let Some(panel) = Panel::of(window) else {
        return;
    };
    let Some(grip) = Grip::of(&panel, pointer()) else {
        return;
    };
    cx.spawn(async move |cx| {
        while is_held() && panel.is_shown() {
            panel.goes_along(&grip, pointer());
            cx.background_executor().timer(GOES_ALONG).await;
        }
    })
    .detach();
}

/// Where the mouse holds the window, from its top left corner.
struct Grip {
    held: Point<Pixels>,
    /// On a display with another scale it gets another size, and has to stay under the mouse.
    width: Pixels,
}

impl Grip {
    fn of(panel: &Panel, pointer: Point<Pixels>) -> Option<Grip> {
        let now = panel.bounds()?;
        Some(Grip {
            held: pointer - now.origin,
            width: now.size.width,
        })
    }

    fn corner(&self, now: Bounds<Pixels>, pointer: Point<Pixels>) -> Point<Pixels> {
        pointer - self.held * (now.size.width / self.width)
    }
}

impl Panel {
    fn goes_along(&self, grip: &Grip, pointer: Point<Pixels>) {
        let Some(now) = self.bounds() else {
            return;
        };
        let corner = grip.corner(now, pointer);
        if corner == now.origin {
            return;
        }
        let round = |side: Pixels| f32::from(side).round() as i32;
        let only_the_place = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
        // SAFETY: our own window. If it fails, the window stays where it was.
        let _ = unsafe {
            SetWindowPos(
                self.0,
                None,
                round(corner.x),
                round(corner.y),
                0,
                0,
                only_the_place,
            )
        };
    }
}

/// The button with which the person clicks. Some have swapped the two, and this question is about the real ones.
fn is_held() -> bool {
    // SAFETY: both only ask the system for a number.
    unsafe {
        let button = match GetSystemMetrics(SM_SWAPBUTTON) {
            0 => VK_LBUTTON,
            _ => VK_RBUTTON,
        };
        GetAsyncKeyState(i32::from(button.0)) < 0
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::a_window;
    use super::*;
    use gpui::{point, px, size};
    use windows::Win32::UI::WindowsAndMessaging::{DestroyWindow, GetForegroundWindow};

    #[test]
    fn it_goes_along_with_the_mouse_and_takes_no_keyboard() {
        let window = a_window();
        let panel = Panel(window);
        panel.prepare();
        panel.show(
            Bounds::new(point(px(40.0), px(60.0)), size(px(300.0), px(54.0))),
            false,
        );
        let before = panel.bounds().unwrap();
        let held = before.origin + point(px(120.0), px(20.0));
        let grip = Grip::of(&panel, held).unwrap();
        for by in [point(px(35.0), px(-12.0)), point(px(80.0), px(70.0))] {
            panel.goes_along(&grip, held + by);
            let now = panel.bounds().unwrap();
            assert_eq!(now, Bounds::new(before.origin + by, before.size));
        }
        // SAFETY: only asks which window has the keyboard, and the window belongs to this thread.
        unsafe {
            assert_ne!(GetForegroundWindow(), window);
            DestroyWindow(window).unwrap();
        }
    }

    #[test]
    fn it_stays_under_the_mouse_on_a_display_with_another_scale() {
        let grip = Grip {
            held: point(px(1_000.0), px(40.0)),
            width: px(1_120.0),
        };
        let smaller = Bounds::new(point(px(0.0), px(0.0)), size(px(560.0), px(54.0)));
        let corner = grip.corner(smaller, point(px(3_000.0), px(300.0)));
        assert_eq!(corner, point(px(2_500.0), px(280.0)));
    }
}
