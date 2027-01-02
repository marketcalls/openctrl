//! What a person can ask the editor of pictures for. A click, a sentence and an AI all end up as the same orders, so nothing works
//! only with the mouse or only by voice. What an order does to the picture is up to `openctrl-picture`.
//!
//! What can be seen of a mark is also written into files, by the names that it has here. So whoever gives one of these another name
//! also raises the version in `openctrl-picture`, in `sheet/text.rs`, and a test there reminds them.

mod effect;
mod order;
pub(crate) mod said;
mod setting;
mod tool;

pub use effect::{Corner, EdgeForm, Effect, EffectSetting, FilterKind, Sides};
pub use order::{
    Across, At, Crop, Format, Layer, LineUp, Nth, Order, OwnStyle, Ratio, Shift, Side, Spot, Turn,
    Use, Which,
};
pub(crate) use said::begins_with_a_new_one;
pub use said::{
    Asked, Seen, Sends, answer, answered_number, has_consequences, is_for_others, is_harmless,
    is_only_for_a_picture, misses, place, request, sends, sends_video, shows_numbers, understand,
    wants_the_other,
};
pub use setting::{
    Align, Amount, Behind, BubbleForm, Count, Cover, Dashes, Direction, Form, Setting,
    ShadowSetting, Symbol, Tip,
};
pub use tool::Tool;

use serde::{Deserialize, Serialize};

/// A color as the file holds it: red, green, blue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    pub const RED: Color = Color(0xe0, 0x36, 0x2c);
    pub const AMBER: Color = Color(0xf0, 0xa3, 0x0a);
    pub const GREEN: Color = Color(0x17, 0x8a, 0x5a);
    pub const BLUE: Color = Color(0x25, 0x63, 0xd9);
    pub const INK: Color = Color(0x1f, 0x11, 0x26);
    pub const WHITE: Color = Color(0xff, 0xff, 0xff);
    /// Of the marker.
    pub const YELLOW: Color = Color(0xff, 0xe1, 0x4d);
    /// Those of the design, in the order of its buttons.
    pub const OFFERED: [Color; 6] = [
        Color::RED,
        Color::AMBER,
        Color::GREEN,
        Color::BLUE,
        Color::INK,
        Color::WHITE,
    ];
}

/// In pixels of the picture, from its top left corner. Never in points of the screen, which have a type of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// A part of the picture, in its pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    /// Between two corners, whichever of them comes first.
    pub fn between(one: Point, other: Point) -> Area {
        Area {
            x: one.x.min(other.x),
            y: one.y.min(other.y),
            width: (one.x - other.x).abs(),
            height: (one.y - other.y).abs(),
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    pub fn center(&self) -> Point {
        Point {
            x: self.x + self.width / 2.0,
            y: self.y + self.height / 2.0,
        }
    }

    pub fn has(&self, point: Point) -> bool {
        (self.x..=self.right()).contains(&point.x) && (self.y..=self.bottom()).contains(&point.y)
    }

    /// The same with so much more on every side.
    pub fn grown(&self, by: f32) -> Area {
        Area {
            x: self.x - by,
            y: self.y - by,
            width: (self.width + 2.0 * by).max(0.0),
            height: (self.height + 2.0 * by).max(0.0),
        }
    }

    /// What both have. Nothing if they do not touch.
    pub fn shared_with(&self, other: &Area) -> Option<Area> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let width = self.right().min(other.right()) - x;
        let height = self.bottom().min(other.bottom()) - y;
        (width > 0.0 && height > 0.0).then_some(Area {
            x,
            y,
            width,
            height,
        })
    }

    /// The smallest one around both.
    pub fn with(&self, other: &Area) -> Area {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Area {
            x,
            y,
            width: self.right().max(other.right()) - x,
            height: self.bottom().max(other.bottom()) - y,
        }
    }
}

/// What a sentence to the editor means.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// One after the other. Certain without an AI.
    Orders(Vec<Order>),
    /// It is about the picture, but it has to be thought about: "explain this in three steps".
    ForTheAi,
    /// Nothing of it is about the picture, so the rest of openctrl gets it.
    NotForTheEditor,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area_is_the_same_from_every_corner() {
        let (one, other) = (Point { x: 30.0, y: 5.0 }, Point { x: 10.0, y: 25.0 });
        let area = Area::between(one, other);
        assert_eq!(area, Area::between(other, one));
        assert_eq!(
            (area.x, area.y, area.width, area.height),
            (10.0, 5.0, 20.0, 20.0)
        );
        assert_eq!(area.center(), Point { x: 20.0, y: 15.0 });
        assert!(area.has(one) && !area.has(Point { x: 31.0, y: 5.0 }));
    }

    #[test]
    fn what_two_areas_share() {
        let area = |x, width| Area {
            x,
            y: 0.0,
            width,
            height: 10.0,
        };
        assert_eq!(
            area(0.0, 10.0).shared_with(&area(5.0, 10.0)),
            Some(area(5.0, 5.0))
        );
        assert_eq!(area(0.0, 10.0).shared_with(&area(10.0, 10.0)), None);
        assert_eq!(area(0.0, 10.0).with(&area(15.0, 5.0)), area(0.0, 20.0));
    }
}
