//! Where a window goes when it is put on one half of the display.

use super::page::overlap;
use crate::seen::places::side;
use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_core_foundation::CGRect;
use objc2_core_graphics::{
    CGDisplayBounds, CGDisplayCopyDisplayMode, CGDisplayMode, CGError, CGGetActiveDisplayList,
    CGMainDisplayID,
};
use openctrl_core::action::Position;
use openctrl_core::screen::{Place, Window};
use openctrl_core::taking::Display;
use std::sync::mpsc::channel;
use std::time::Duration;

/// Longer than the UI ever takes for one picture.
const UI_ANSWERS: Duration = Duration::from_millis(500);

/// On the display that shows most of the window. `displays` without the menu bar and the Dock.
pub fn goal(window: Place, displays: &[Place], position: Position) -> Option<Place> {
    let display = display_of(window, displays).or(displays.first().copied())?;
    let at = |it: &Place| *it == display;
    let left = (display.width / 2.0).floor();
    match position {
        Position::Left => Some(Place {
            width: left,
            ..display
        }),
        Position::Right | Position::RightOf(_) => Some(Place {
            x: display.x + left,
            width: display.width - left,
            ..display
        }),
        Position::Full => Some(display),
        Position::NextDisplay => {
            let next = displays.iter().cycle().skip_while(|it| !at(it)).nth(1)?;
            (*next != display).then(|| same_share(window, display, *next))
        }
        Position::Minimized | Position::FullScreen | Position::NoFullScreen => None,
    }
}

/// Notes for every other window on which side its display is, seen from the one of the window in front.
pub fn say_where(front: &Window, others: &mut [Window], displays: &[Place]) {
    let Some(here) = display_of(front.place, displays) else {
        return;
    };
    for window in others.iter_mut().filter(|it| !it.minimized) {
        window.away = display_of(window.place, displays).and_then(|there| side(here, there));
    }
}

/// The one that shows most of the window, if any does.
fn display_of(window: Place, displays: &[Place]) -> Option<Place> {
    let shown = |display: &Place| {
        let part = overlap(window, *display)?;
        Some((part.width * part.height, *display))
    };
    let all = displays.iter().filter_map(shown);
    let most = all.reduce(|best, it| if it.0 > best.0 { it } else { best });
    most.map(|it| it.1)
}

/// What was the left half stays the left half, however large the other display is.
fn same_share(window: Place, from: Place, to: Place) -> Place {
    let (wide, high) = (to.width / from.width, to.height / from.height);
    let (width, height) = (
        (window.width * wide).min(to.width),
        (window.height * high).min(to.height),
    );
    // One that reaches over an edge comes in.
    let inside = |at: f32, first: f32, last: f32| at.max(first).min(last.max(first));
    Place {
        x: inside(
            to.x + (window.x - from.x) * wide,
            to.x,
            to.x + to.width - width,
        )
        .round(),
        y: inside(
            to.y + (window.y - from.y) * high,
            to.y,
            to.y + to.height - height,
        )
        .round(),
        width: width.round(),
        height: height.round(),
    }
}

/// The part of every display that windows can use, the first display first.
pub fn displays() -> Vec<Place> {
    #[cfg(test)]
    if let Some(displays) = super::fake::displays() {
        return displays;
    }
    if let Some(main) = MainThreadMarker::new() {
        return areas(main);
    }
    // Only the UI thread may ask for the part without the menu bar and the Dock.
    let (send, answer) = channel();
    DispatchQueue::main().exec_async(move || {
        if let Some(main) = MainThreadMarker::new() {
            let _ = send.send(areas(main));
        }
    });
    let known = answer.recv_timeout(UI_ANSWERS).unwrap_or_default();
    if known.is_empty() {
        // The system itself keeps windows out of the menu bar.
        return vec![from_top(CGDisplayBounds(CGMainDisplayID()), None)];
    }
    known
}

/// All of every display. This waits for nobody.
pub fn whole_displays() -> Vec<Place> {
    displays_with_scale().iter().map(|it| it.place).collect()
}

/// The same, with the number of pixels for a point. The main one first.
pub fn displays_with_scale() -> Vec<Display> {
    #[cfg(test)]
    if let Some(displays) = super::fake::displays() {
        let with_scale = |place| Display { place, scale: 1.0 };
        return displays.into_iter().map(with_scale).collect();
    }
    let (mut numbers, mut count) = ([0; 16], 0);
    // SAFETY: the system writes at most as many numbers as there is room for, and how many it wrote.
    let error =
        unsafe { CGGetActiveDisplayList(numbers.len() as u32, numbers.as_mut_ptr(), &mut count) };
    if error != CGError::Success {
        return Vec::new();
    }
    let numbers = numbers.iter().take(count as usize);
    let displays = numbers.map(|it| {
        let mode = CGDisplayCopyDisplayMode(*it);
        let points = CGDisplayMode::width(mode.as_deref());
        let pixels = CGDisplayMode::pixel_width(mode.as_deref());
        let is_known = points > 0 && pixels > 0;
        Display {
            place: from_top(CGDisplayBounds(*it), None),
            scale: if is_known {
                pixels as f32 / points as f32
            } else {
                1.0
            },
        }
    });
    displays.collect()
}

fn areas(main: MainThreadMarker) -> Vec<Place> {
    let height = CGDisplayBounds(CGMainDisplayID()).size.height;
    let screens = NSScreen::screens(main);
    let areas = screens
        .iter()
        .map(|it| from_top(it.visibleFrame(), Some(height)));
    areas.collect()
}

/// AppKit measures from the bottom of the first display, whose height that is. Everything else measures from its top.
fn from_top(area: CGRect, first: Option<f64>) -> Place {
    let top = match first {
        Some(first) => first - area.origin.y - area.size.height,
        None => area.origin.y,
    };
    Place {
        x: area.origin.x as f32,
        y: top as f32,
        width: area.size.width as f32,
        height: area.size.height as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_foundation::{CGPoint, CGSize};
    use openctrl_core::action::Direction::{Down, Left, Right, Up};

    fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_window_goes_to_a_half_of_the_display_that_it_is_on() {
        let first = place(0.0, 30.0, 1001.0, 700.0);
        let second = place(1001.0, 0.0, 800.0, 600.0);
        let displays = [first, second];
        let window = place(100.0, 100.0, 300.0, 200.0);
        let left = goal(window, &displays, Position::Left).unwrap();
        let right = goal(window, &displays, Position::Right).unwrap();
        assert_eq!(left, place(0.0, 30.0, 500.0, 700.0));
        // No gap and nothing on top of each other, also with an odd width.
        assert_eq!(right, place(500.0, 30.0, 501.0, 700.0));
        assert_eq!(goal(window, &displays, Position::Full), Some(first));

        // Most of it is on the second one.
        let window = place(950.0, 100.0, 300.0, 200.0);
        let right = goal(window, &displays, Position::Right).unwrap();
        assert_eq!(right, place(1401.0, 0.0, 400.0, 600.0));
    }

    #[test]
    fn whoever_looks_at_two_windows_hears_on_which_side_the_other_one_is() {
        let display = |x: f32, y: f32| place(x, y, 1000.0, 700.0);
        let first = display(0.0, 0.0);
        let window = |x: f32, y: f32| Window {
            place: place(x, y, 300.0, 200.0),
            ..Window::default()
        };
        let front = window(100.0, 100.0);
        for (second, there, away) in [
            (display(1000.0, 0.0), window(1200.0, 100.0), Some(Right)),
            (display(-1000.0, 300.0), window(-500.0, 400.0), Some(Left)),
            (display(0.0, -700.0), window(100.0, -500.0), Some(Up)),
            (display(200.0, 700.0), window(300.0, 900.0), Some(Down)),
            // Beside and below.
            (display(1000.0, 700.0), window(1200.0, 900.0), Some(Right)),
            // Most of it is still here.
            (display(1000.0, 0.0), window(800.0, 100.0), None),
            // Nobody knows where that is.
            (display(1000.0, 0.0), window(5000.0, 100.0), None),
            // They lie on each other in part.
            (display(0.0, 100.0), window(500.0, 600.0), None),
            // The second one shows the same as the first.
            (first, window(500.0, 100.0), None),
        ] {
            let mut others = [there.clone(), there];
            others[1].minimized = true;
            say_where(&front, &mut others, &[first, second]);
            assert_eq!(others[0].away, away, "{second:?}");
            assert_eq!(others[1].away, None, "it is nowhere");
        }
        // Seen from the other one.
        let mut others = [front];
        let displays = [first, display(1000.0, 0.0)];
        say_where(&window(1200.0, 100.0), &mut others, &displays);
        assert_eq!(others[0].away, Some(Left));
    }

    #[test]
    fn a_window_keeps_its_share_on_the_next_display() {
        let first = place(0.0, 30.0, 1000.0, 700.0);
        let second = place(1000.0, 0.0, 2000.0, 1400.0);
        let displays = [first, second];
        let next = |window| goal(window, &displays, Position::NextDisplay).unwrap();
        let left = place(0.0, 30.0, 500.0, 700.0);
        assert_eq!(next(left), place(1000.0, 0.0, 1000.0, 1400.0));
        // And back again.
        assert_eq!(next(next(left)), left);
        // Half of it was out of sight.
        let edge = place(-100.0, 600.0, 400.0, 400.0);
        assert_eq!(next(edge), place(1000.0, 600.0, 800.0, 800.0));
        assert_eq!(goal(left, &[first], Position::NextDisplay), None);
        // A display that mirrors the first one is at the same place.
        assert_eq!(goal(left, &[first, first], Position::NextDisplay), None);
    }

    #[test]
    fn a_window_that_nobody_can_see_comes_back_to_the_first_display() {
        let first = place(0.0, 30.0, 1000.0, 700.0);
        let lost = place(-5000.0, 0.0, 300.0, 200.0);
        assert_eq!(goal(lost, &[first], Position::Full), Some(first));
        assert_eq!(goal(lost, &[], Position::Full), None);
        assert_eq!(goal(lost, &[first], Position::Minimized), None);
    }

    #[test]
    fn places_are_measured_from_the_top() {
        // The Dock takes 80 points at the bottom, the menu bar 30 at the top.
        let free = CGRect::new(CGPoint::new(0.0, 80.0), CGSize::new(1440.0, 790.0));
        assert_eq!(from_top(free, Some(900.0)), place(0.0, 30.0, 1440.0, 790.0));
        // A display above the first one.
        let free = CGRect::new(CGPoint::new(0.0, 900.0), CGSize::new(1440.0, 870.0));
        assert_eq!(from_top(free, Some(900.0)).y, -870.0);
    }
}
