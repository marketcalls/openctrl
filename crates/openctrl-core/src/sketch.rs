//! What openctrl draws over the screen for the person: marks on what is there, and a board to explain something on. It presses
//! nothing and changes no app.

use crate::drawing::Spot;
use crate::screen::{ControlId, Place};

/// More than that hides what it is about.
pub const MOST_MARKS: usize = 20;
/// A chart or a diagram takes more of them.
pub const MOST_ON_BOARD: usize = 60;
/// In letters, beside one mark.
pub const LONGEST_WORDS: usize = 120;
pub const LONGEST_TITLE: usize = 80;
/// In letters and in lines, for the text of a board. A longer one would not fit on a small display.
pub const LONGEST_TEXT: (usize, usize) = (900, 18);
/// The same below a drawing.
pub const LONGEST_TEXT_BELOW: (usize, usize) = (600, 12);
/// Of the part of a board that is drawn on, in points.
pub const BOARD: (f32, f32) = (440.0, 280.0);

/// `At` says how a mark knows its place: as the AI wrote it, or where it really is.
#[derive(Clone, Debug, PartialEq)]
pub struct Sketch<At> {
    pub marks: Vec<Mark<At>>,
    pub board: Option<Board>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark<At> {
    pub shape: Shape<At>,
    pub color: Color,
    /// Beside it, or in it on a board. Can be empty.
    pub words: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape<At> {
    Frame(At),
    Circle(At),
    Arrow {
        /// Nothing if it can come from where there is room.
        from: Option<Spot>,
        to: At,
    },
    Lines(Vec<Vec<Spot>>),
    /// Only words, from this corner.
    Words(Spot),
}

/// The colors of the design by name, so that each of them can be seen on light and on dark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    #[default]
    Pink,
    Red,
    Orange,
    Green,
    Gray,
}

/// What a mark is about, as an AI says it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    Control(ControlId),
    /// In the newest picture. A point is a place without a size.
    Picture(Place),
}

/// A clean place beside everything else.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub title: String,
    /// In points from the corner of the part that is drawn on.
    pub marks: Vec<Mark<Place>>,
    pub text: String,
    /// Nothing if it can be where it covers the least.
    pub corner: Option<Corner>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// What stands on the screen besides the bar.
#[derive(Clone, Debug, PartialEq)]
pub enum OnScreen {
    /// Instead of what was there.
    Draw(Box<Drawn>),
    /// openctrl works on, so the marks may stand on something else soon. A board stays.
    WithoutMarks,
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub sketch: Sketch<Place>,
    /// The window that the marks are about.
    pub window: Option<Place>,
    /// What is in that window. A board leaves it free if it can.
    pub things: Vec<Place>,
}

impl<At> Shape<At> {
    pub fn at(&self) -> Option<&At> {
        match self {
            Shape::Frame(at) | Shape::Circle(at) | Shape::Arrow { to: at, .. } => Some(at),
            Shape::Lines(_) | Shape::Words(_) => None,
        }
    }

    /// The points in it that are no `At`.
    pub fn spots(&self) -> Vec<Spot> {
        match self {
            Shape::Frame(_) | Shape::Circle(_) => vec![],
            Shape::Arrow { from, .. } => from.iter().copied().collect(),
            Shape::Lines(lines) => lines.iter().flatten().copied().collect(),
            Shape::Words(spot) => vec![*spot],
        }
    }
}

impl<At> Mark<At> {
    /// The same mark with other places. Nothing if one of them is nowhere.
    pub fn moved<To>(
        self,
        at: impl FnOnce(At) -> Option<To>,
        spot: impl Fn(Spot) -> Spot,
    ) -> Option<Mark<To>> {
        let shape = match self.shape {
            Shape::Frame(it) => Shape::Frame(at(it)?),
            Shape::Circle(it) => Shape::Circle(at(it)?),
            Shape::Arrow { from, to } => Shape::Arrow {
                from: from.map(spot),
                to: at(to)?,
            },
            Shape::Lines(lines) => {
                let line = |line: Vec<Spot>| line.into_iter().map(&spot).collect();
                Shape::Lines(lines.into_iter().map(line).collect())
            }
            Shape::Words(it) => Shape::Words(spot(it)),
        };
        Some(Mark {
            shape,
            color: self.color,
            words: self.words,
        })
    }
}
