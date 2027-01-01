//! What exactly is recorded, and where its pictures lie on the screen. Only computes.

use crate::film::Trouble;
use crate::film::source::Subject;
use crate::seen::page::overlap;
use crate::taking::layout::layout;
use crate::video::fitting;
use openctrl_core::film::{Kind, What};
use openctrl_core::screen::{Place, Running};
use openctrl_core::taking::{Display, Of, Shown, ShownWindow, window_of};

/// More does not help anybody to follow what happens, and every picture costs time and room.
pub(super) const RATE: u32 = 30;

/// `front` is the app that has the keyboard.
pub(super) fn subject(what: &What, shown: &Shown, front: Option<u32>) -> Result<Subject, Trouble> {
    let windows = &shown.windows;
    let no_window =
        || refused("I see no window that could be recorded. Open one, and say it again");
    let no_display = || refused("The display is off. Turn it on, and say it again");
    let of_display = |it: &Display| of_place(Of::Screen, Kind::Screen, it.place, it);
    match what {
        What::Front => of_window(in_front(windows, front).ok_or_else(no_window)?, shown),
        What::App(name) => of_window(window_of(name, windows)?, shown),
        What::Window(number) => {
            let window = windows.iter().find(|it| it.number == *number);
            let closed = || refused("This window is closed. Choose another one");
            of_window(window.ok_or_else(closed)?, shown)
        }
        What::Screen => {
            let place = in_front(windows, front)
                .map(|it| it.place)
                .unwrap_or_default();
            let display = display_of(place, &shown.displays);
            display.and_then(of_display).ok_or_else(no_display)
        }
        What::Display(number) => {
            let display = number.checked_sub(1).and_then(|it| shown.displays.get(it));
            display
                .and_then(of_display)
                .ok_or_else(|| match shown.displays.len() {
                    0 => no_display(),
                    1 => refused("There is only 1 display"),
                    all => refused(&format!("There are {all} displays")),
                })
        }
        What::Area(place) => {
            let display = display_of(*place, &shown.displays).ok_or_else(no_display)?;
            let inside = overlap(display.place, *place);
            let inside = inside.and_then(|it| layout(it, &[*display]));
            let inside =
                inside.and_then(|it| of_place(Of::Area(it.place), Kind::Area, it.place, display));
            inside.ok_or_else(|| refused("This area is on no display"))
        }
        What::AreaByHand => Err(Trouble::ByHand),
        What::OnlySound => Err(Trouble::Nothing),
    }
}

fn refused(why: &str) -> Trouble {
    Trouble::Refused(why.into())
}

/// What a person calls the window in front: no menu, and of the app that has the keyboard, if that one shows any.
fn in_front(windows: &[ShownWindow], front: Option<u32>) -> Option<&ShownWindow> {
    let mut windows = windows.iter().filter(|it| !it.is_beside);
    let first = windows.clone().next();
    windows.find(|it| Some(it.app.pid) == front).or(first)
}

/// The one that shows most of it. The main one for something that is on none.
fn display_of(place: Place, displays: &[Display]) -> Option<&Display> {
    let shown = |it: &Display| overlap(it.place, place).map_or(0.0, |it| it.width * it.height);
    // Backwards, because of equals the last one counts.
    let displays = displays.iter().rev();
    displays.max_by(|a, b| shown(a).total_cmp(&shown(b)))
}

fn of_window(window: &ShownWindow, shown: &Shown) -> Result<Subject, Trouble> {
    let display = display_of(window.place, &shown.displays);
    let of = Of::Window(window.number);
    let subject = display.and_then(|it| of_place(of, Kind::Window, window.place, it));
    let subject = subject.ok_or_else(|| refused("This window cannot be recorded"))?;
    Ok(Subject {
        app: window.app.clone(),
        title: window.title.clone(),
        ..subject
    })
}

/// With all its pixels, as far as a video can have so many.
fn of_place(of: Of, kind: Kind, place: Place, display: &Display) -> Option<Subject> {
    let pixels = |points: f32| (points * display.scale).round();
    let (width, height) = (pixels(place.width), pixels(place.height));
    let is_possible = |it: f32| (1.0..1.0e6).contains(&it);
    if !is_possible(width) || !is_possible(height) {
        return None;
    }
    let (width, height) = fitting(width as u32, height as u32);
    Some(Subject {
        of,
        kind,
        app: Running::default(),
        title: String::new(),
        place,
        width,
        height,
        rate: RATE,
    })
}

/// Where the whole picture lies on the screen, in points. `content` is the part of it that shows something, in pixels, and `place` is
/// where that is on the screen. The rest of the picture is empty, and its place goes on beside it.
pub(super) fn whole(picture: (u32, u32), content: Place, place: Place) -> Option<Place> {
    let sizes = [content.width, content.height, place.width, place.height];
    let corners = [content.x, content.y, place.x, place.y];
    if !sizes.iter().all(|it| it.is_finite() && *it > 0.0)
        || !corners.iter().all(|it| it.is_finite())
    {
        return None;
    }
    let (across, down) = (place.width / content.width, place.height / content.height);
    Some(Place {
        x: place.x - content.x * across,
        y: place.y - content.y * down,
        width: picture.0 as f32 * across,
        height: picture.1 as f32 * down,
    })
}

/// The place of an area on its display, if the display is still as it was. One that moved takes its area along.
pub(super) fn moved(area: Place, display: Place, now: Place) -> Option<Place> {
    let same = |a: f32, b: f32| (a - b).abs() < 0.5;
    let is_same = same(display.width, now.width) && same(display.height, now.height);
    is_same.then_some(Place {
        x: area.x + now.x - display.x,
        y: area.y + now.y - display.y,
        ..area
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    fn window(number: u64, app: &str, pid: u32, place: Place) -> ShownWindow {
        ShownWindow {
            number,
            app: Running {
                name: app.into(),
                id: format!("com.example.{app}"),
                pid,
            },
            title: format!("{app} {number}"),
            place,
            is_beside: false,
        }
    }

    /// A fine display, and a coarse one to the right of it.
    fn shown() -> Shown {
        let menu = ShownWindow {
            is_beside: true,
            ..window(5, "Notes", 30, at(1_900.0, 30.0, 200.0, 300.0))
        };
        Shown {
            displays: vec![
                Display {
                    place: at(0.0, 0.0, 1_512.0, 982.0),
                    scale: 2.0,
                },
                Display {
                    place: at(1_512.0, 0.0, 1_920.0, 1_080.0),
                    scale: 1.0,
                },
            ],
            windows: vec![
                menu,
                window(6, "Notes", 30, at(1_600.0, 50.0, 801.0, 600.0)),
                window(7, "Chat", 40, at(100.0, 100.0, 700.0, 500.5)),
            ],
            ..Shown::default()
        }
    }

    fn of(what: &What) -> Subject {
        subject(what, &shown(), Some(30)).unwrap()
    }

    #[test]
    fn the_window_in_front_is_no_menu_and_has_the_pixels_of_its_display() {
        let front = of(&What::Front);
        assert_eq!((front.of, front.kind), (Of::Window(6), Kind::Window));
        assert_eq!((&*front.app.name, &*front.title), ("Notes", "Notes 6"));
        assert_eq!((front.width, front.height), (802, 600), "even numbers");
        let chat = of(&What::App("chat".into()));
        assert_eq!(chat.of, Of::Window(7));
        assert_eq!((chat.width, chat.height), (1_400, 1_002));
        assert_eq!(chat.place, at(100.0, 100.0, 700.0, 500.5));
        assert_eq!(chat.rate, 30);
        assert_eq!(of(&What::Window(7)).of, Of::Window(7), "chosen by hand");
        let closed = subject(&What::Window(70), &shown(), Some(30)).unwrap_err();
        assert!(closed.to_string().contains("closed"), "{closed}");
        // The app with the keyboard shows no window. Then it is the first one that somebody sees.
        let other = subject(&What::Front, &shown(), Some(99)).unwrap();
        assert_eq!(other.of, Of::Window(6));
    }

    #[test]
    fn the_screen_is_the_display_with_the_window_in_front() {
        let screen = of(&What::Screen);
        assert_eq!(screen.of, Of::Screen);
        assert_eq!(screen.kind, Kind::Screen);
        assert_eq!(screen.place, at(1_512.0, 0.0, 1_920.0, 1_080.0));
        assert_eq!((screen.width, screen.height), (1_920, 1_080));
        assert_eq!((screen.app, &*screen.title), (Running::default(), ""));
        let first = of(&What::Display(1));
        assert_eq!((first.width, first.height), (3_024, 1_964));
        let empty = Shown {
            windows: vec![],
            ..shown()
        };
        let main = subject(&What::Screen, &empty, None).unwrap();
        assert_eq!(main.place, empty.displays[0].place);
    }

    /// On one display only, because the system gives the pictures of each by itself.
    #[test]
    fn an_area_ends_at_the_edge_of_its_display() {
        let area = of(&What::Area(at(1_412.0, 10.25, 500.0, 200.0)));
        assert_eq!((area.of, area.kind), (Of::Area(area.place), Kind::Area));
        assert_eq!(area.place, at(1_512.0, 10.0, 400.0, 201.0));
        assert_eq!((area.width, area.height), (400, 202));
    }

    #[test]
    fn what_is_not_there_is_said_in_words() {
        for (what, word) in [
            (What::App("Mail".into()), "Mail"),
            (What::Display(3), "2 displays"),
            (What::Display(0), "2 displays"),
            (What::Area(at(9_000.0, 0.0, 10.0, 10.0)), "display"),
        ] {
            let why = subject(&what, &shown(), None).unwrap_err().to_string();
            assert!(why.contains(word), "{what:?}: {why}");
        }
        let nothing = Shown {
            displays: shown().displays,
            ..Shown::default()
        };
        assert!(subject(&What::Front, &nothing, None).is_err());
        let dark = Shown::default();
        let why = subject(&What::Screen, &dark, None).unwrap_err().to_string();
        assert!(why.contains("off"), "{why}");
    }

    /// Nobody needs more pixels than a video can have, and the encoder would refuse them.
    #[test]
    fn a_huge_display_becomes_smaller() {
        let huge = Shown {
            displays: vec![Display {
                place: at(0.0, 0.0, 3_008.0, 1_692.0),
                scale: 2.0,
            }],
            windows: vec![],
            ..Shown::default()
        };
        let screen = subject(&What::Screen, &huge, None).unwrap();
        assert!(screen.width <= 4_096 && screen.height <= 2_304);
        assert_eq!(screen.place, huge.displays[0].place);
    }

    #[test]
    fn the_empty_rest_of_a_picture_has_a_place_too() {
        // A window of 400 x 300 points fills half of a picture that was made for 800 x 600.
        let content = at(0.0, 0.0, 800.0, 600.0);
        let window = at(50.0, 60.0, 400.0, 300.0);
        let place = whole((1_600, 1_200), content, window);
        assert_eq!(place, Some(at(50.0, 60.0, 800.0, 600.0)));
        // A window that became larger than the picture is made smaller, and lies in the middle.
        let content = at(200.0, 0.0, 1_200.0, 1_200.0);
        let window = at(0.0, 0.0, 1_200.0, 1_200.0);
        let place = whole((1_600, 1_200), content, window);
        assert_eq!(place, Some(at(-200.0, 0.0, 1_600.0, 1_200.0)));
        for broken in [0.0, f32::NAN, f32::INFINITY] {
            let content = at(0.0, 0.0, broken, 600.0);
            assert_eq!(whole((1_600, 1_200), content, window), None);
            assert_eq!(whole((1_600, 1_200), window, content), None);
        }
    }

    #[test]
    fn a_display_that_moves_takes_its_area_along() {
        let display = at(1_512.0, 0.0, 1_920.0, 1_080.0);
        let area = at(1_600.0, 100.0, 400.0, 200.0);
        let now = at(-1_920.0, 20.0, 1_920.0, 1_080.0);
        assert_eq!(
            moved(area, display, now),
            Some(at(-1_832.0, 120.0, 400.0, 200.0))
        );
        // With another number of points the area would show something else.
        let smaller = at(1_512.0, 0.0, 1_280.0, 720.0);
        assert_eq!(moved(area, display, smaller), None);
    }
}
