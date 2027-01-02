//! Notices that somebody has closed a window, such as the one that is recorded.
//!
//! The list of the system does not tell. Most apps only hide a window that is closed, so it stays in the list as long as the app
//! runs, and the system says the same of it as of one in the Dock, on another desktop or behind another tab. But the app itself knows
//! a window only until it is closed. For accessibility it answers about every one that it knows, wherever that is.

use super::ax::{Element, Failed};
use super::system::{Listed, running};
use super::window::Windows;
use openctrl_core::taking::ShownWindow;

/// So often its app is asked for it. One that moves is found a little later, and some apps never answer.
const TRIES: u32 = 20;
/// Some apps hide a window for a moment when they change something about it, and show it again. So it is closed only if the app has said
/// so many times in a row that there is none. A recording asks four times a second.
const IN_A_ROW: u32 = 4;

/// A window as its app knows it. Stays on its thread.
#[derive(Default)]
pub struct Itself {
    found: Option<Element>,
    tries: u32,
    gone: u32,
}

impl Itself {
    /// Ask it again and again, always about the same window. `is_seen` says whether it is on the screen now. One that nobody can find,
    /// such as without the permission for accessibility, never counts as closed.
    pub fn was_closed(&mut self, window: &Listed, title: &str, is_seen: bool) -> bool {
        if self.found.is_none() && is_seen && self.tries < TRIES {
            self.tries += 1;
            self.found = Windows::default().find(&ShownWindow {
                number: window.number.into(),
                app: running(window.pid),
                title: title.into(),
                place: window.place,
                is_beside: false,
            });
        }
        let is_gone = |it: &Element| it.get("AXRole") == Err(Failed::Gone);
        let is_gone = !is_seen && self.found.as_ref().is_some_and(is_gone);
        self.gone = if is_gone { self.gone + 1 } else { 0 };
        self.gone >= IN_A_ROW
    }
}

#[cfg(test)]
mod tests {
    use super::super::ax::Value;
    use super::super::fake::{self, APP, Fake};
    use super::*;
    use openctrl_core::screen::Place;

    fn listed(x: f32) -> Listed {
        Listed {
            number: 7,
            pid: APP,
            layer: 0,
            place: Place {
                x,
                y: 0.0,
                width: 900.0,
                height: 900.0,
            },
        }
    }

    /// Whether it was closed, by what the system says while it is at this place.
    fn was_closed(itself: &mut Itself, x: f32, is_seen: bool) -> bool {
        itself.was_closed(&listed(x), "Things", is_seen)
    }

    /// The same for a second, in which it is asked four times.
    fn stays_closed(itself: &mut Itself) -> bool {
        (0..IN_A_ROW).any(|_| was_closed(itself, 0.0, false))
    }

    fn app() -> Fake {
        let app = Fake::new();
        let all = vec![app.window.clone(), fake::window_behind(APP, "Other")];
        fake::set(&app.app, "AXWindows", Value::Many(all));
        app
    }

    #[test]
    fn a_window_that_its_app_does_not_know_any_more_was_closed() {
        let app = app();
        let mut itself = Itself::default();
        assert!(!was_closed(&mut itself, 0.0, true));
        // In the Dock, on another desktop, behind another tab, or with its whole app hidden.
        assert!(!was_closed(&mut itself, 0.0, false));
        fake::answer(&app.window, "AXRole", Err(Failed::NoAnswer));
        assert!(!was_closed(&mut itself, 0.0, false), "it only hangs");
        fake::answer(&app.window, "AXRole", Err(Failed::Gone));
        assert!(!was_closed(&mut itself, 0.0, true), "one still sees it");
        assert!(stays_closed(&mut itself));
    }

    /// Some apps do that when they change something about it. The recording would end for good.
    #[test]
    fn a_window_that_is_hidden_for_a_moment_was_not_closed() {
        let app = app();
        let mut itself = Itself::default();
        assert!(!was_closed(&mut itself, 0.0, true));
        for _ in 0..3 {
            fake::answer(&app.window, "AXRole", Err(Failed::Gone));
            assert!(!was_closed(&mut itself, 0.0, false));
            fake::set(&app.window, "AXRole", fake::text("AXWindow"));
            assert!(!was_closed(&mut itself, 0.0, true));
        }
    }

    /// While it moves, the app and the system say different places.
    #[test]
    fn a_window_that_moves_is_found_later_and_one_that_nobody_finds_was_not_closed() {
        let app = app();
        let mut itself = Itself::default();
        assert!(!was_closed(&mut itself, 400.0, true));
        assert!(!was_closed(&mut itself, 0.0, true));
        fake::answer(&app.window, "AXRole", Err(Failed::Gone));
        assert!(stays_closed(&mut itself));
        let mut unknown = Itself::default();
        for _ in 0..TRIES + 5 {
            assert!(!was_closed(&mut unknown, 400.0, true));
        }
        assert!(!was_closed(&mut unknown, 0.0, false));
    }
}
