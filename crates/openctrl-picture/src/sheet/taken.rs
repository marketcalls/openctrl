//! What was taken from the screen becomes a sheet without any mark.

use super::{About, Sheet, Thing, ThingKind, Whole};
use crate::pixels::new_picture;
use openctrl_core::screen::Role;
use openctrl_core::taking::{Seen, Taken};
use std::sync::Arc;
use tiny_skia::ColorU8;

impl Sheet {
    /// Nothing if it is no picture, or a larger one than anybody can edit. Takes a moment, so never on the UI thread.
    pub fn of(taken: &Taken) -> Option<Sheet> {
        let mut ground = new_picture(taken.width, taken.height)?;
        if taken.rgba.len() != ground.data().len() {
            return None;
        }
        let pixels = ground.pixels_mut().iter_mut();
        for (pixel, cells) in pixels.zip(taken.rgba.as_chunks::<4>().0) {
            let [red, green, blue, cover] = *cells;
            *pixel = ColorU8::from_rgba(red, green, blue, cover).premultiply();
        }
        let things = taken.seen.iter().map(|seen| Thing {
            name: seen.name.clone(),
            kind: kind(seen),
            area: taken.area_of(seen),
        });
        Some(Sheet {
            ground: Arc::new(ground),
            scale: taken.scale,
            things: things.collect(),
            marks: Vec::new(),
            whole: Whole::default(),
            about: Arc::new(About {
                app: taken.app.clone(),
                title: taken.title.clone(),
                taken: taken.time,
                unread: taken.unread.clone(),
            }),
        })
    }
}

fn kind(seen: &Seen) -> ThingKind {
    match (seen.begins_line, seen.role) {
        (Some(first), _) => ThingKind::Word { first },
        (None, Role::Text | Role::Heading) => ThingKind::Text,
        (None, Role::Image) => ThingKind::Image,
        (None, _) => ThingKind::Control,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::editor::Area;
    use openctrl_core::screen::Place;

    fn seen(name: &str, role: Role, begins_line: Option<bool>) -> Seen {
        Seen {
            name: name.into(),
            role,
            place: Place {
                x: 101.0,
                y: 200.5,
                width: 1.0,
                height: 0.5,
            },
            begins_line,
        }
    }

    /// Two by one points with two pixels each, in the middle of a screen.
    fn taken() -> Taken {
        let mut rgba = vec![200; 4 * 2 * 4];
        rgba[..8].copy_from_slice(&[255, 0, 0, 255, 200, 100, 50, 0]);
        Taken {
            width: 4,
            height: 2,
            rgba,
            scale: 2.0,
            place: Place {
                x: 100.0,
                y: 200.0,
                width: 2.0,
                height: 1.0,
            },
            seen: vec![
                seen("Save", Role::Button, None),
                seen("Our cabin", Role::Heading, None),
                seen("The lake", Role::Image, None),
                seen("sleeps", Role::Text, Some(true)),
            ],
            app: "Browser".into(),
            title: "Our cabin".into(),
            time: [2026, 5, 29, 10, 42, 7],
            incomplete: None,
            unread: None,
            secrets: Vec::new(),
        }
    }

    #[test]
    fn what_was_taken_becomes_a_sheet() {
        let sheet = Sheet::of(&taken()).unwrap();
        assert_eq!((sheet.ground.width(), sheet.ground.height()), (4, 2));
        let red = sheet.ground.pixel(0, 0).unwrap();
        assert_eq!((red.red(), red.green(), red.alpha()), (255, 0, 255));
        let nothing = sheet.ground.pixel(1, 0).unwrap();
        assert_eq!(
            (nothing.red(), nothing.alpha()),
            (0, 0),
            "a color that covers nothing is none"
        );
        let half = sheet.ground.pixel(3, 1).unwrap();
        assert!(half.red() < 200 && half.alpha() == 200);
        let kinds: Vec<_> = sheet.things.iter().map(|thing| thing.kind).collect();
        let word = ThingKind::Word { first: true };
        assert_eq!(
            kinds,
            [ThingKind::Control, ThingKind::Text, ThingKind::Image, word]
        );
        let area = Area {
            x: 2.0,
            y: 1.0,
            width: 2.0,
            height: 1.0,
        };
        assert_eq!(sheet.things[0].area, area, "in pixels of the picture");
        assert_eq!(sheet.about.app, "Browser");
        assert_eq!(sheet.about.taken, [2026, 5, 29, 10, 42, 7]);
        assert!(sheet.marks.is_empty() && sheet.whole == Whole::default());
    }

    #[test]
    fn what_is_no_picture_becomes_none() {
        let empty = Taken {
            width: 0,
            rgba: Vec::new(),
            ..taken()
        };
        let mut cut = taken();
        cut.rgba.pop();
        let huge = Taken {
            width: u32::MAX,
            height: u32::MAX,
            ..taken()
        };
        for taken in [empty, cut, huge] {
            assert!(Sheet::of(&taken).is_none(), "{taken:?}");
        }
    }
}
