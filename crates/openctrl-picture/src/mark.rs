//! One thing that was put on a picture. It stays what it is, so an arrow can become blue or point elsewhere at any time.
//!
//! All of it is also written into a file by the names that it has here, see `sheet/text.rs`.

use crate::sheet::Thing;
use openctrl_core::editor::{
    Align, Area, Behind, BubbleForm, Color, Count, Cover, Dashes, Direction, Form, Point, Symbol,
    Tip, Tool,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tiny_skia::Pixmap;

/// Stays the same as long as the picture is open. What the person sees is the number in the list, which changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct MarkId(pub u32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub id: MarkId,
    pub kind: Kind,
    pub style: Style,
    /// To the right around its center, in degrees.
    pub turned: f32,
    /// Marks with the same number belong together.
    pub group: Option<u32>,
    /// Does not move with the mouse.
    pub fixed: bool,
}

/// What it is and where. All places are in pixels of the picture, and nothing is rounded before it is drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Kind {
    Arrow {
        from: Point,
        to: Point,
        /// Where a curved one is pulled to.
        bend: Option<Point>,
    },
    Line {
        from: Point,
        to: Point,
        bend: Option<Point>,
    },
    Pen(Vec<Point>),
    /// One for each line of text that it covers, or one stroke by hand.
    Marker(Vec<Vec<Point>>),
    Shape(Area),
    Symbol(Area),
    /// From its top left corner. `width` only if the person made it narrower, otherwise it is as wide as its longest line.
    Text {
        at: Point,
        width: Option<f32>,
    },
    Bubble {
        area: Area,
        /// Where its tip points to.
        tip: Point,
    },
    /// The circle with the number, by its center. Which one it is stands in `Style::number`.
    Step(Point),
    Magnify {
        /// What it shows bigger.
        from: Area,
        /// Where it shows that.
        at: Area,
    },
    Hide(Vec<Area>),
    /// A bar for each word, and a box for each picture.
    Simplify {
        words: Vec<Area>,
        pictures: Vec<Area>,
    },
    /// A part of a picture that can be moved.
    Piece {
        /// `sheet/text.rs` writes them beside the text and brings them back.
        #[serde(skip, default = "no_pixels")]
        pixels: Arc<Pixmap>,
        area: Area,
        /// What can be seen on it and has a name. The places are in its own pixels, so they stay right wherever it goes. Nothing if
        /// nobody could read it, which is not the same as no words.
        #[serde(default)]
        things: Option<Arc<[Thing]>>,
    },
}

/// One that nobody sees, until the real ones are there.
fn no_pixels() -> Arc<Pixmap> {
    Arc::new(Pixmap::new(1, 1).expect("one pixel is a picture"))
}

impl Mark {
    /// The places that nobody may see any more because of this mark, before it is turned.
    pub(crate) fn hides(&self) -> Vec<Area> {
        match &self.kind {
            Kind::Hide(areas) => areas.clone(),
            Kind::Simplify { words, pictures } => [&words[..], pictures].concat(),
            _ => Vec::new(),
        }
    }
}

impl Kind {
    /// The tool that puts it. A piece belongs to the one that chooses an area.
    pub fn tool(&self) -> Tool {
        match self {
            Kind::Arrow { .. } => Tool::Arrow,
            Kind::Line { .. } => Tool::Line,
            Kind::Pen(_) => Tool::Pen,
            Kind::Marker(_) => Tool::Marker,
            Kind::Shape(_) => Tool::Shape,
            Kind::Symbol(_) => Tool::Symbol,
            Kind::Text { .. } => Tool::Text,
            Kind::Bubble { .. } => Tool::Bubble,
            Kind::Step(_) => Tool::Steps,
            Kind::Magnify { .. } => Tool::Magnify,
            Kind::Hide(_) => Tool::Hide,
            Kind::Simplify { .. } => Tool::Simplify,
            Kind::Piece { .. } => Tool::Area,
        }
    }
}

/// How a mark looks. All tools share it, and each uses what the design gives it. Sizes are in points, so a line of 4 is as thick in
/// a picture of a fine display as in one of a coarse display.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Style {
    /// Of a line, of letters (also of those in a bubble), of a symbol and of the circle of a step. Of the bars, if they do not take
    /// it from the picture.
    pub color: Color,
    pub inside: Option<Color>,
    pub edge: Option<Color>,
    pub edge_width: f32,
    pub width: f32,
    pub line: Dashes,
    pub start: Tip,
    pub end: Tip,
    /// Of the tips, in widths of the line.
    pub start_size: f32,
    pub end_size: f32,
    /// From 0, which covers everything, to 1.
    pub see_through: f32,
    pub curved: bool,
    pub smooth: bool,
    pub square_tip: bool,
    pub follows_text: bool,
    pub shadow: Option<Shadow>,
    pub form: Form,
    pub bubble: BubbleForm,
    pub grows: bool,
    pub symbol: Symbol,
    pub words: String,
    /// Nothing for the font of the system.
    pub font: Option<String>,
    pub bold: bool,
    pub italic: bool,
    pub underlined: bool,
    pub align: Align,
    /// Of letters, of a symbol and of the circle of a step.
    pub size: f32,
    /// As a part of `size`.
    pub line_space: f32,
    pub count: Count,
    pub number: u32,
    pub number_color: Color,
    /// Of a magnifier.
    pub bigger: f32,
    pub cover: Cover,
    /// Of the blur and the squares, from 1 to 100.
    pub strength: f32,
    /// From 0 to 100.
    pub alike: f32,
    pub everywhere: bool,
    pub behind: Behind,
    /// Of the eraser, from 0 to 100.
    pub soft_edge: f32,
    pub colors_from_picture: bool,
    pub pictures_too: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shadow {
    pub direction: Direction,
    pub color: Color,
    /// In points, like the distance.
    pub soft: f32,
    pub distance: f32,
}

impl Default for Shadow {
    fn default() -> Shadow {
        Shadow {
            direction: Direction::BottomRight,
            color: Color::INK,
            soft: 6.0,
            distance: 4.0,
        }
    }
}

impl Style {
    /// What a tool puts before anybody has changed anything. These are the values that the page "Every tool" of the design shows.
    pub fn of(tool: Tool) -> Style {
        let usual = Style::usual();
        let shadow = Some(Shadow::default());
        match tool {
            Tool::Area => Style {
                behind: Behind::Empty,
                ..usual
            },
            Tool::SameColor => Style {
                alike: 20.0,
                behind: Behind::Empty,
                ..usual
            },
            Tool::Arrow => Style {
                width: 7.0,
                end: Tip::Head,
                shadow,
                ..usual
            },
            Tool::Line => Style {
                color: Color::GREEN,
                ..usual
            },
            Tool::Marker => Style {
                color: Color::YELLOW,
                width: 18.0,
                see_through: 0.35,
                ..usual
            },
            Tool::Shape => Style {
                form: Form::Circle,
                edge: Some(Color::RED),
                edge_width: 6.0,
                shadow,
                ..usual
            },
            Tool::Symbol => Style {
                color: Color::GREEN,
                size: 48.0,
                ..usual
            },
            Tool::Text => Style {
                size: 24.0,
                ..usual
            },
            Tool::Bubble => Style {
                bubble: BubbleForm::Box,
                color: Color::WHITE,
                inside: Some(Color::RED),
                align: Align::Center,
                size: 17.0,
                bold: true,
                shadow,
                ..usual
            },
            Tool::Steps => Style {
                size: 30.0,
                form: Form::Circle,
                bold: true,
                shadow,
                ..usual
            },
            Tool::Magnify => Style {
                edge: Some(Color::RED),
                edge_width: 4.0,
                form: Form::Circle,
                shadow,
                ..usual
            },
            Tool::Hide | Tool::Simplify => Style {
                color: Color::INK,
                ..usual
            },
            Tool::Fill => Style {
                color: Color::BLUE,
                ..usual
            },
            Tool::Eraser => Style {
                width: 12.0,
                ..usual
            },
            _ => usual,
        }
    }

    /// Where nothing speaks for another value.
    fn usual() -> Style {
        Style {
            color: Color::RED,
            inside: None,
            edge: None,
            edge_width: 2.0,
            width: 5.0,
            line: Dashes::Full,
            start: Tip::Plain,
            end: Tip::Plain,
            start_size: 3.0,
            end_size: 3.0,
            see_through: 0.0,
            curved: false,
            smooth: true,
            square_tip: false,
            follows_text: true,
            shadow: None,
            form: Form::Box,
            bubble: BubbleForm::Rounded,
            grows: true,
            symbol: Symbol::Check,
            words: String::new(),
            font: None,
            bold: false,
            italic: false,
            underlined: false,
            align: Align::Left,
            size: 18.0,
            line_space: 1.2,
            count: Count::Numbers,
            number: 1,
            number_color: Color::WHITE,
            bigger: 2.0,
            cover: Cover::BlackOut,
            strength: 50.0,
            alike: 10.0,
            everywhere: false,
            behind: Behind::FilledIn,
            soft_edge: 20.0,
            colors_from_picture: true,
            pictures_too: true,
        }
    }
}
