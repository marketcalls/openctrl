//! What stands on the parts that lie on a picture: one that was lifted out of it, or another picture beside it. Each part keeps its
//! things itself, by their places in its own pixels, so they go with it. Whoever looks for something gets them here, at the places
//! where they are now.

use super::{Sheet, Thing, ThingKind};
use crate::editor::{box_of, corners, turned};
use crate::mark::{Kind, Mark};
use openctrl_core::editor::{Area, Point};
use std::borrow::Cow;

impl Sheet {
    /// Everything that has a name, in the picture itself and on the parts that lie on it. Also what a mark hides.
    pub fn everything(&self) -> Cow<'_, [Thing]> {
        let parts = self.marks.iter().flat_map(|mark| self.on_part(mark));
        let parts: Vec<Thing> = parts.collect();
        match parts.is_empty() {
            true => Cow::Borrowed(&self.things),
            false => Cow::Owned([&self.things[..], &parts].concat()),
        }
    }

    /// The same picture for whoever wants to tell what a mark is about.
    pub fn with_everything(&self) -> Cow<'_, Sheet> {
        match self.everything() {
            Cow::Borrowed(_) => Cow::Borrowed(self),
            Cow::Owned(things) => Cow::Owned(Sheet {
                things: things.into(),
                ..self.clone()
            }),
        }
    }

    /// What stands on this mark, as far as it lies in the picture. Only a part has something.
    pub(super) fn on_part(&self, mark: &Mark) -> Vec<Thing> {
        let Kind::Piece {
            pixels,
            area,
            things: Some(things),
        } = &mark.kind
        else {
            return Vec::new();
        };
        let (wide, high) = (
            area.width / pixels.width() as f32,
            area.height / pixels.height() as f32,
        );
        let here = |corner: Point| {
            let straight = Point {
                x: area.x + corner.x * wide,
                y: area.y + corner.y * high,
            };
            turned(straight, area.center(), mark.turned)
        };
        let picture = Area {
            x: 0.0,
            y: 0.0,
            width: self.ground.width() as f32,
            height: self.ground.height() as f32,
        };
        only(things, |thing| {
            box_of(&corners(&thing.area, 0.0).map(here)).shared_with(&picture)
        })
    }

    /// Whether nobody knows what stands on one of the parts.
    pub fn has_an_unread_part(&self) -> bool {
        let unread = |mark: &Mark| matches!(mark.kind, Kind::Piece { things: None, .. });
        self.marks.iter().any(|mark| unread(mark))
    }
}

/// Only those that get a place. Words that follow one that is gone do not go over to the line above.
pub(crate) fn only(things: &[Thing], place: impl Fn(&Thing) -> Option<Area>) -> Vec<Thing> {
    let mut begins = false;
    let some = things.iter().filter_map(|thing| {
        if let ThingKind::Word { first } = thing.kind {
            begins |= first;
        }
        let area = place(thing)?;
        let kind = match thing.kind {
            ThingKind::Word { .. } => ThingKind::Word {
                first: std::mem::take(&mut begins),
            },
            other => other,
        };
        Some(Thing {
            name: thing.name.clone(),
            kind,
            area,
        })
    });
    some.collect()
}
