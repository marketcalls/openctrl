//! How an area becomes another one: moved, pulled at one of its sides, or larger and smaller around its middle.

use super::Part;
use super::ground::Ground;
use crate::screen::Place;

/// How far one step goes, in points. "A little" is a quarter of it.
const STEP: f32 = 40.0;
/// Nobody wants a picture of less, and nobody could pull at it any more. In points.
const SMALLEST: f32 = 8.0;

/// So far each side goes, to the right and down. 1 is as far as [`Much`] says.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Much {
    Steps(f32),
    /// Of the picture, as its size is shown.
    Pixels(f32),
    /// Of the system, as the mouse counts.
    Units(f32),
}

impl Much {
    pub const LITTLE: Much = Much::Steps(0.25);
    pub const ONE: Much = Much::Steps(1.0);
    pub const FAR: Much = Much::Steps(4.0);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub sides: Sides,
    pub much: Much,
}

impl Change {
    pub fn moved(right: f32, down: f32, much: Much) -> Change {
        let sides = Sides {
            left: right,
            top: down,
            right,
            bottom: down,
        };
        Change { sides, much }
    }

    /// So much wider and higher in all, and the middle stays.
    pub fn grown(width: f32, height: f32, much: Much) -> Change {
        let sides = Sides {
            left: -width / 2.0,
            top: -height / 2.0,
            right: width / 2.0,
            bottom: height / 2.0,
        };
        Change { sides, much }
    }
}

impl Ground {
    pub fn changed(&self, area: Place, change: Change) -> Place {
        let screen = &self.screens()[self.here(Some(area))];
        let much = match change.much {
            Much::Steps(steps) => steps * STEP * screen.unit,
            Much::Pixels(pixels) => pixels / screen.pixels,
            Much::Units(units) => units,
        };
        let Sides {
            left,
            top,
            right,
            bottom,
        } = change.sides;
        let all = self.all();
        if (left, top) == (right, bottom) {
            let (x, y) = (area.x + left * much, area.y + top * much);
            return self.inside(Place { x, y, ..area });
        }
        let smallest = SMALLEST * screen.unit;
        let (x, width) = pulled(
            (area.x, area.width),
            (left * much, right * much),
            (all.x, all.width),
            smallest,
        );
        let (y, height) = pulled(
            (area.y, area.height),
            (top * much, bottom * much),
            (all.y, all.height),
            smallest,
        );
        rounded(Place {
            x,
            y,
            width,
            height,
        })
    }

    /// With the same middle, and as large as this in pixels of the picture.
    pub fn sized(&self, area: Place, width: f32, height: f32) -> Place {
        let screen = &self.screens()[self.here(Some(area))];
        let smallest = SMALLEST * screen.unit;
        let (width, height) = (
            (width / screen.pixels).max(smallest),
            (height / screen.pixels).max(smallest),
        );
        self.inside(Place {
            x: area.x + (area.width - width) / 2.0,
            y: area.y + (area.height - height) / 2.0,
            width,
            height,
        })
    }

    pub fn part(&self, of: Place, part: Part) -> Place {
        rounded(Place {
            x: of.x + of.width * part.left,
            y: of.y + of.height * part.top,
            width: of.width * part.width,
            height: of.height * part.height,
        })
    }

    /// As large as before if there is room, and moved so that all of it is on the screen.
    pub fn inside(&self, area: Place) -> Place {
        let all = self.all();
        let (width, height) = (area.width.min(all.width), area.height.min(all.height));
        rounded(Place {
            x: area.x.min(all.x + all.width - width).max(all.x),
            y: area.y.min(all.y + all.height - height).max(all.y),
            width,
            height,
        })
    }
}

/// Where a line begins and how long it is after both of its ends were moved by so much. It stays in `all` and is never shorter than
/// `smallest`.
fn pulled(
    (from, length): (f32, f32),
    (first, last): (f32, f32),
    (begin, all): (f32, f32),
    smallest: f32,
) -> (f32, f32) {
    let low = (from + first).max(begin);
    let high = (from + length + last).min(begin + all);
    if high - low >= smallest {
        return (low, high - low);
    }
    // The end that nobody moves stays where it is.
    let low = match (first == 0.0, last == 0.0) {
        (true, _) => from,
        (_, true) => from + length - smallest,
        _ => from + (length - smallest) / 2.0,
    };
    (low.min(begin + all - smallest).max(begin), smallest)
}

/// Whole units, or a line would be between two pixels.
pub fn rounded(area: Place) -> Place {
    let (x, y) = (area.x.round(), area.y.round());
    Place {
        x,
        y,
        width: (area.x + area.width).round() - x,
        height: (area.y + area.height).round() - y,
    }
}
