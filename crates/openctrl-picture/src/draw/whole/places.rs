//! Where everything lies in the finished picture, in whole pixels of the size of the file.

use super::slant::Perspective;
use super::{caption, sane};
use crate::draw::Layout;
use crate::sheet::{Sheet, WholeShadow};
use openctrl_core::editor::Point;

/// The most that somebody can want around a picture, in points.
pub(super) const MOST_ROOM: f32 = 400.0;
/// A shadow cannot be seen any more after so many times of how soft it is.
const SHADOW_ENDS: f32 = 1.25;

pub(super) struct Places {
    /// How high the caption below the picture is.
    pub caption: f32,
    /// How wide the border is on each side.
    pub border: f32,
    pub slant: Option<Perspective>,
    /// Where the picture with its caption and border begins.
    pub at: (f32, f32),
    pub all: (f32, f32),
}

/// How many pixels a point has. Nobody has a display outside of these limits.
pub(super) fn scale_of(sheet: &Sheet) -> f32 {
    sane(sheet.scale, 0.5, 8.0)
}

/// How far a shadow is moved down, and how soft it is, in points.
pub(super) fn shadow(shadow: &WholeShadow) -> (f32, f32) {
    (
        sane(shadow.distance, 0.0, MOST_ROOM),
        sane(shadow.soft, 0.0, MOST_ROOM),
    )
}

impl Places {
    pub(super) fn of(sheet: &Sheet) -> Places {
        let whole = &sheet.whole;
        let scale = scale_of(sheet);
        let pixels = |points: f32| (sane(points, 0.0, MOST_ROOM) * scale).round();
        let (width, height) = (sheet.ground.width() as f32, sheet.ground.height() as f32);
        let caption = whole.caption.as_ref();
        let caption = caption.map_or(0.0, |caption| caption::height(caption, sheet));
        let border = whole.border.map_or(0.0, |border| pixels(border.width));
        let framed = (width + 2.0 * border, height + caption + 2.0 * border);
        let slant = whole
            .slant
            .and_then(|slant| Perspective::new(&slant, framed));
        let seen = slant.map_or(framed, |slant| slant.size());
        // Without a background the picture grows by its shadow. On one, the shadow falls on what is there.
        let (side, top, bottom) = match (&whole.background, &whole.shadow) {
            (Some(background), _) => {
                let room = pixels(background.room);
                (room, room, room)
            }
            (None, Some(falls)) => {
                let (distance, soft) = shadow(falls);
                let ends = soft * SHADOW_ENDS * scale;
                let distance = distance * scale;
                (
                    ends.ceil(),
                    (ends - distance).max(0.0).ceil(),
                    (ends + distance).ceil(),
                )
            }
            (None, None) => (0.0, 0.0, 0.0),
        };
        Places {
            caption,
            border,
            slant,
            at: (side, top),
            all: (seen.0 + 2.0 * side, seen.1 + top + bottom),
        }
    }

    pub(super) fn slanted(&self) -> Slanted {
        Slanted {
            border: self.border,
            slant: self.slant,
            at: self.at,
        }
    }
}

/// What lies between a place of the sheet and the same place in the finished picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slanted {
    border: f32,
    slant: Option<Perspective>,
    at: (f32, f32),
}

impl Slanted {
    pub(super) fn seen(&self, place: Point) -> Point {
        let framed = Point {
            x: place.x + self.border,
            y: place.y + self.border,
        };
        let seen = self.slant.map_or(framed, |slant| slant.seen_at(framed));
        Point {
            x: seen.x + self.at.0,
            y: seen.y + self.at.1,
        }
    }

    fn flat(&self, place: Point) -> Point {
        let seen = Point {
            x: place.x - self.at.0,
            y: place.y - self.at.1,
        };
        let framed = self.slant.map_or(seen, |slant| slant.flat_at(seen));
        Point {
            x: framed.x - self.border,
            y: framed.y - self.border,
        }
    }
}

impl Layout {
    /// Of a picture that lies flat, with the top left corner of the sheet at this place.
    pub fn flat(width: f32, height: f32, sheet: Point) -> Layout {
        let slanted = Slanted {
            border: 0.0,
            slant: None,
            at: (sheet.x, sheet.y),
        };
        Layout {
            width,
            height,
            sheet,
            slanted,
        }
    }

    /// Where a place of the finished picture lies on the sheet. This is what the mouse needs: a place below it goes through here,
    /// and then the editor knows what is there. It may lie outside of the sheet.
    pub fn to_sheet(&self, place: Point) -> Point {
        self.slanted.flat(place)
    }

    /// Where a place of the sheet lies in the finished picture.
    pub fn from_sheet(&self, place: Point) -> Point {
        self.slanted.seen(place)
    }
}
