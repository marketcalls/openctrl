//! What the hands of the person do on a Mac: which window they click into, whether they go to another one, and whether they hold
//! something down.

use super::dials::window_with_the_keys;
use super::system::{self, Listed};
use crate::person::Reached;
use objc2_core_graphics::{
    CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGMouseButton,
};
use openctrl_core::drawing::Spot;
use std::process;

/// Lists all windows, shows them side by side, and has a menu for each app.
const LISTS_WINDOWS: &str = "com.apple.dock";
/// A lamp on the keyboard shows that it is on, and nobody holds it down.
const CAPS_LOCK: u16 = 57;

/// What a click at this place reaches, at the moment of the click. `named` is the window that gets it, or 0 if the system does not
/// say. Without that, what openctrl shows is passed over, because clicks go through most of it.
pub fn reached((x, y): Spot, named: i64) -> Reached {
    let listed = system::windows();
    let gets_it = listed.iter().find(|it| i64::from(it.number) == named);
    let lies_there = |it: &&Listed| it.pid != process::id() && it.place.has(x, y);
    let window = gets_it.or_else(|| listed.iter().find(lies_there));
    let Some(window) = window.filter(|it| it.pid != process::id()) else {
        return Reached::default();
    };
    // Menus, palettes and alerts are above the window that they belong to.
    let is_above = window.layer != 0;
    let below = is_above.then(|| window_with_the_keys(&listed, window.pid));
    let all = [Some(window.number), below.flatten()];
    Reached {
        windows: all.into_iter().flatten().map(u64::from).collect(),
        switches: is_above && system::bundle(window.pid).as_deref() == Some(LISTS_WINDOWS),
    }
}

/// Whether this key leads to another window or to another space: Command and Tab, or Control and an arrow.
pub fn leads_elsewhere(key: i64, flags: CGEventFlags) -> bool {
    /// Tab, and the key above it or beside the left Shift, whatever the keyboard.
    const WITH_COMMAND: [i64; 3] = [48, 50, 10];
    const ARROWS: [i64; 4] = [123, 124, 125, 126];
    flags.contains(CGEventFlags::MaskCommand) && WITH_COMMAND.contains(&key)
        || flags.contains(CGEventFlags::MaskControl) && ARROWS.contains(&key)
}

/// Whether a key or a button of the mouse is down. Nothing that goes to one app alone counts.
pub fn holds_anything() -> bool {
    #[cfg(test)]
    if super::fake::is_on() {
        return false;
    }
    let devices = CGEventSourceStateID::HIDSystemState;
    let is_down = |key| key != CAPS_LOCK && CGEventSource::key_state(devices, key);
    is_button_held() || (0..=127).any(is_down)
}

pub fn is_button_held() -> bool {
    #[cfg(test)]
    if super::fake::is_on() {
        return false;
    }
    let devices = CGEventSourceStateID::HIDSystemState;
    let all = [
        CGMouseButton::Left,
        CGMouseButton::Right,
        CGMouseButton::Center,
    ];
    all.into_iter()
        .any(|it| CGEventSource::button_state(devices, it))
}

/// Where their pointer is, in whole points. Nothing if nobody can tell.
pub fn pointer() -> Option<(i32, i32)> {
    #[cfg(test)]
    if super::fake::is_on() {
        return None;
    }
    let at = CGEvent::location(CGEvent::new(None).as_deref());
    Some((at.x as i32, at.y as i32))
}

#[cfg(test)]
mod tests {
    use super::super::fake::{self, Fake};
    use super::*;
    use openctrl_core::screen::Place;

    fn window(number: u32, pid: u32, layer: i64, x: f32) -> Listed {
        Listed {
            number,
            pid,
            layer,
            place: Place {
                x,
                y: 0.0,
                width: 400.0,
                height: 300.0,
            },
        }
    }

    fn windows(at: Spot, named: i64) -> Vec<u64> {
        reached(at, named).windows
    }

    #[test]
    fn a_click_belongs_to_the_window_that_it_reaches() {
        let _app = Fake::new();
        fake::lists_in_layers(vec![window(1, 20, 0, 0.0), window(2, 30, 0, 200.0)]);
        assert_eq!(windows((10.0, 10.0), 0), [1]);
        assert_eq!(windows((300.0, 10.0), 0), [1], "it lies above the other");
        assert_eq!(windows((500.0, 10.0), 0), [2]);
        assert_eq!(windows((900.0, 10.0), 0), [0; 0]);
        // The system knows better which one lets clicks through.
        assert_eq!(windows((300.0, 10.0), 2), [2]);
        // What is there a moment later has nothing to do with it.
        fake::lists_in_layers(vec![window(3, 40, 0, 0.0), window(1, 20, 0, 0.0)]);
        assert_eq!(windows((10.0, 10.0), 0), [3]);
    }

    #[test]
    fn a_menu_belongs_to_the_window_below_it() {
        let _app = Fake::new();
        let palette = window(4, 20, 3, 0.0);
        let menu = window(5, 20, 101, 0.0);
        let others = [window(2, 30, 0, 200.0), window(1, 20, 0, 0.0)];
        for above in [palette, menu] {
            fake::lists_in_layers([&[above][..], &others].concat());
            let number = above.number.into();
            assert_eq!(windows((10.0, 10.0), 0), [number, 1]);
        }
    }

    /// Whoever presses a button in the bar of openctrl has gone nowhere.
    #[test]
    fn a_click_into_the_bar_of_openctrl_counts_for_no_window() {
        let _app = Fake::new();
        let bar = window(7, process::id(), 25, 0.0);
        fake::lists_in_layers(vec![bar, window(1, 20, 0, 0.0)]);
        assert_eq!(reached((10.0, 10.0), 7), Reached::default());
        // A drawing over the whole screen lets all clicks through.
        assert_eq!(windows((10.0, 10.0), 0), [1]);
    }

    #[test]
    fn the_keys_that_lead_to_another_window_are_known() {
        let (command, control) = (CGEventFlags::MaskCommand, CGEventFlags::MaskControl);
        assert!(leads_elsewhere(48, command));
        assert!(leads_elsewhere(48, command | CGEventFlags::MaskShift));
        assert!(leads_elsewhere(124, control));
        for (key, flags) in [
            (48, CGEventFlags::empty()),
            (0, command),
            (124, command),
            (48, control),
        ] {
            assert!(!leads_elsewhere(key, flags), "{key} {flags:?}");
        }
    }
}
