//! Which window the person means by the name of an app, if it has several. Each that they can see gets a number on the screen, and they
//! say it. One that is wholly behind others has no place for a number, and nobody sees it, so nobody means it.

use crate::screen::Place;
use crate::spoken::plain_words;
use crate::taking::{Shown, ShownWindow};

/// A window with the part of it that can be seen, where its number goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice {
    /// Of the system, see [`What::Window`](super::What::Window).
    pub window: u64,
    pub place: Place,
}

/// All windows with this name that can be seen, the one in front first. The whole name counts more than a word of it.
pub fn windows_called(name: &str, shown: &Shown) -> Vec<Choice> {
    let said = plain_words(name);
    let windows = || {
        let all = shown.windows.iter().enumerate();
        all.filter(|(_, it)| !it.is_beside)
            .map(|(at, it)| (at, it, plain_words(&it.app.name)))
    };
    let mut found: Vec<_> = windows().filter(|(.., words)| *words == said).collect();
    if found.is_empty() {
        let has_all = |words: &[String]| said.iter().all(|it| words.contains(it));
        found.extend(windows().filter(|(.., words)| has_all(words)));
    }
    if said.is_empty() {
        return Vec::new();
    }
    let choices = found.into_iter().filter_map(|(at, window, _)| {
        Some(Choice {
            window: window.number,
            place: seen(window, &shown.windows[..at], shown)?,
        })
    });
    choices.collect()
}

/// In so many parts a window is looked at, across and down. That is enough to find a place for a number.
const PARTS: usize = 24;
/// In points. A number has no room on less, and nobody would know what it stands for.
const LEAST: f32 = 48.0;

/// The largest part of the window that nothing covers and that is on a display. `before` are the windows in front of it.
fn seen(window: &ShownWindow, before: &[ShownWindow], shown: &Shown) -> Option<Place> {
    let Place {
        x,
        y,
        width,
        height,
    } = window.place;
    let (across, down) = (width / PARTS as f32, height / PARTS as f32);
    let is_free = |column: usize, row: usize| {
        let at = (
            x + (column as f32 + 0.5) * across,
            y + (row as f32 + 0.5) * down,
        );
        let is_on = |place: &Place| {
            (place.x..place.x + place.width).contains(&at.0)
                && (place.y..place.y + place.height).contains(&at.1)
        };
        shown.displays.iter().any(|it| is_on(&it.place))
            && !before.iter().any(|it| is_on(&it.place))
    };
    let mut free_above = [0; PARTS];
    let mut largest: Option<(f32, Place)> = None;
    for row in 0..PARTS {
        for (column, free) in free_above.iter_mut().enumerate() {
            *free = if is_free(column, row) { *free + 1 } else { 0 };
        }
        for left in 0..PARTS {
            let mut rows = usize::MAX;
            for (right, free) in free_above.iter().enumerate().skip(left) {
                rows = rows.min(*free);
                let place = Place {
                    x: x + left as f32 * across,
                    y: y + (row + 1).saturating_sub(rows) as f32 * down,
                    width: (right + 1 - left) as f32 * across,
                    height: rows as f32 * down,
                };
                let size = place.width * place.height;
                let has_room = place.width >= LEAST && place.height >= LEAST;
                if has_room && largest.is_none_or(|(other, _)| size > other) {
                    largest = Some((size, place));
                }
            }
        }
    }
    largest.map(|(_, place)| place)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Running;
    use crate::taking::Display;

    fn at(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    fn window(number: u64, app: &str, place: Place) -> ShownWindow {
        ShownWindow {
            number,
            app: Running {
                name: app.into(),
                ..Running::default()
            },
            title: String::new(),
            place,
            is_beside: false,
        }
    }

    fn shown(windows: Vec<ShownWindow>) -> Shown {
        Shown {
            displays: vec![Display {
                place: at(0.0, 0.0, 1_440.0, 900.0),
                scale: 2.0,
            }],
            windows,
            ..Shown::default()
        }
    }

    fn numbers(name: &str, shown: &Shown) -> Vec<u64> {
        let all = windows_called(name, shown);
        all.iter().map(|it| it.window).collect()
    }

    #[test]
    fn every_window_with_the_name_can_be_chosen() {
        let menu = ShownWindow {
            is_beside: true,
            ..window(1, "Notes", at(0.0, 0.0, 100.0, 100.0))
        };
        let shown = shown(vec![
            menu,
            window(2, "Notes", at(0.0, 200.0, 400.0, 400.0)),
            window(3, "Mail", at(500.0, 200.0, 400.0, 400.0)),
            window(4, "Notes", at(950.0, 200.0, 400.0, 400.0)),
            window(5, "Notes for work", at(0.0, 650.0, 400.0, 200.0)),
        ]);
        assert_eq!(numbers("notes", &shown), [2, 4]);
        assert_eq!(numbers("work", &shown), [5]);
        assert!(numbers("diary", &shown).is_empty() && numbers("", &shown).is_empty());
        let first = windows_called("Notes", &shown)[0];
        assert_eq!(first.place, at(0.0, 200.0, 400.0, 400.0));
    }

    #[test]
    fn a_number_stands_where_the_window_can_be_seen() {
        let shown = shown(vec![
            window(1, "Mail", at(100.0, 100.0, 600.0, 600.0)),
            // Only its right half can be seen.
            window(2, "Notes", at(400.0, 100.0, 600.0, 600.0)),
            // Nothing of it, and nothing that somebody would see.
            window(3, "Notes", at(150.0, 150.0, 300.0, 300.0)),
            window(4, "Notes", at(90.0, 100.0, 300.0, 300.0)),
            // Most of it is beyond the edge.
            window(5, "Notes", at(1_240.0, 800.0, 400.0, 400.0)),
        ]);
        let all = windows_called("notes", &shown);
        let places: Vec<_> = all.iter().map(|it| (it.window, it.place)).collect();
        assert_eq!(places.len(), 2, "{places:?}");
        assert_eq!(places[0], (2, at(700.0, 100.0, 300.0, 600.0)));
        let (number, place) = places[1];
        assert_eq!(number, 5);
        assert!(place.x + place.width <= 1_440.0 + 17.0 && place.y + place.height <= 917.0);
    }
}
