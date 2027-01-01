//! The tools of the editor.

/// In the order of the buttons. The name of each is the word to say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Tool {
    #[default]
    Move,
    Area,
    SameColor,
    Crop,
    CutOut,
    MyStyles,
    Arrow,
    Line,
    Pen,
    Marker,
    Shape,
    Symbol,
    Text,
    Bubble,
    Steps,
    Magnify,
    Hide,
    Simplify,
    Fill,
    Eraser,
}

impl Tool {
    pub const ALL: [Tool; 20] = [
        Tool::Move,
        Tool::Area,
        Tool::SameColor,
        Tool::Crop,
        Tool::CutOut,
        Tool::MyStyles,
        Tool::Arrow,
        Tool::Line,
        Tool::Pen,
        Tool::Marker,
        Tool::Shape,
        Tool::Symbol,
        Tool::Text,
        Tool::Bubble,
        Tool::Steps,
        Tool::Magnify,
        Tool::Hide,
        Tool::Simplify,
        Tool::Fill,
        Tool::Eraser,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Tool::Move => "Move",
            Tool::Area => "Area",
            Tool::SameColor => "Same color",
            Tool::Crop => "Crop",
            Tool::CutOut => "Cut out",
            Tool::MyStyles => "My styles",
            Tool::Arrow => "Arrow",
            Tool::Line => "Line",
            Tool::Pen => "Pen",
            Tool::Marker => "Marker",
            Tool::Shape => "Shape",
            Tool::Symbol => "Symbol",
            Tool::Text => "Text",
            Tool::Bubble => "Bubble",
            Tool::Steps => "Steps",
            Tool::Magnify => "Magnify",
            Tool::Hide => "Hide",
            Tool::Simplify => "Simplify",
            Tool::Fill => "Fill",
            Tool::Eraser => "Eraser",
        }
    }

    /// Whether it leaves something on the picture that has a number and can be changed later.
    pub fn leaves_a_mark(self) -> bool {
        use Tool::*;
        matches!(
            self,
            Arrow
                | Line
                | Pen
                | Marker
                | Shape
                | Symbol
                | Text
                | Bubble
                | Steps
                | Magnify
                | Hide
                | Simplify
        )
    }
}
