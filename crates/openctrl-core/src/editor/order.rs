//! What the editor can be told to do.

use super::{
    Amount, Area, Behind, Color, EdgeForm, Effect, EffectSetting, Form, Point, Setting, Tool,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// The next thing that is drawn with the mouse uses it.
    Take(Tool),
    /// A new mark.
    Put {
        tool: Tool,
        settings: Vec<Setting>,
        at: At,
    },
    /// Changes marks. With `Which::Chosen` and nothing chosen, it changes what the tool puts next.
    Set {
        which: Which,
        settings: Vec<Setting>,
    },
    Choose(Which),
    /// Nothing is chosen any more.
    LetGo,
    Move(Which, Shift),
    /// `Amount::To` is in percent of what it is now, so 200 makes it twice as big. Several keep their places to each other.
    Resize(Which, Amount),
    /// To the right, in degrees.
    Rotate(Which, f32),
    Delete(Which),
    /// One more of the same beside it.
    Repeat(Which),
    Layer(Which, Layer),
    LineUp(Which, LineUp),
    /// Together from now on, or each by itself again.
    Group(Which, bool),
    /// It does not move with the mouse any more.
    Fix(Which, bool),

    /// Chooses a part of the picture itself, which the next order is about.
    Area(Form, At),
    /// The same along any line.
    Corners(Vec<Point>),
    /// Everything that has this color, or the color at this place.
    SameColor(Result<Color, At>, Vec<Setting>),
    /// The chosen part leaves the picture.
    TakeOut(Behind),
    /// The chosen part becomes a mark of its own that can be moved.
    Lift(Behind),
    Crop(Crop),
    /// Takes a strip out and closes the gap.
    CutOut {
        at: At,
        across: Across,
        edge: Option<EdgeForm>,
        /// In points.
        gap: f32,
    },
    Fill(Color, At, Vec<Setting>),
    Erase(At, Vec<Setting>),

    /// Puts it on with these settings, or changes them.
    Effect(Effect, Vec<EffectSetting>),
    TakeOff(Effect),
    TrimEdges,
    /// So many pixels. Nothing for a side that follows from the other one.
    PictureSize(Option<u32>, Option<u32>),
    /// The same in percent.
    PicturePercent(f32),
    /// More room around the picture, in pixels.
    Canvas {
        width: Option<u32>,
        height: Option<u32>,
        color: Option<Color>,
    },
    TurnPicture(Turn),
    /// Another picture of the library beside this one, by its number there, or the last one.
    AddPicture(Option<usize>),

    Undo(usize),
    Redo(usize),
    /// As it was taken.
    Original,

    KeepStyle(String),
    Style(OwnStyle),
    Grid(bool),
    Snap(bool),
    /// 1 shows each pixel as one. Nothing shows the whole picture.
    Zoom(Option<Amount>),
    Use(Use),
}

impl Order {
    /// The things in the picture that it names, as they were said.
    pub fn names(&self) -> Vec<String> {
        let mut names = Vec::new();
        // Going through them needs no change, but there is only one way to do it.
        self.clone().each_place(&mut |at| {
            if let At::Named(name) = at {
                names.push(name.clone());
            }
        });
        names
    }

    /// The same with this place wherever the name stands, because nothing in the picture is called so.
    pub fn with_place(&self, name: &str, place: &At) -> Order {
        let mut order = self.clone();
        order.each_place(&mut |at| {
            if matches!(at, At::Named(it) if it == name) {
                *at = place.clone();
            }
        });
        order
    }

    fn each_place(&mut self, visit: &mut dyn FnMut(&mut At)) {
        match self {
            Order::Put { at, .. }
            | Order::Area(_, at)
            | Order::SameColor(Err(at), _)
            | Order::Crop(Crop::To(at) | Crop::Off(at))
            | Order::CutOut { at, .. }
            | Order::Fill(_, at, _)
            | Order::Erase(at, _)
            | Order::Move(_, Shift::To(at)) => at.each(visit),
            Order::Effect(_, settings) => {
                for setting in settings {
                    if let EffectSetting::At(at) = setting {
                        at.each(visit);
                    }
                }
            }
            _ => {}
        }
    }
}

impl At {
    fn each(&mut self, visit: &mut dyn FnMut(&mut At)) {
        match self {
            At::Each(all) => all.iter_mut().for_each(|at| at.each(visit)),
            At::Beside(at, _) | At::Beyond(at, _) => at.each(visit),
            At::Between(one, other) | At::FromTo(one, other) => {
                one.each(visit);
                other.each(visit);
            }
            at => visit(at),
        }
    }
}

/// Which marks.
#[derive(Clone, Debug, PartialEq)]
pub enum Which {
    /// "It": what is chosen, or else the last one that was put or changed.
    Chosen,
    /// By their numbers in the list, from 1.
    Numbers(Vec<usize>),
    /// "The second arrow", "the arrow".
    Tool(Tool, Nth),
    /// The one with these words in it.
    Saying(String),
    All,
    AllOf(Tool),
    AllOfColor(Color),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nth {
    /// The only one. If there are several, the person is asked which.
    Only,
    /// From 1.
    Number(usize),
    Last,
}

/// Where.
#[derive(Clone, Debug, PartialEq)]
pub enum At {
    /// Nothing was said. The chosen part, or a good free place.
    Free,
    /// Something in the picture by its name or by its words.
    Named(String),
    /// Each of these gets one.
    Each(Vec<At>),
    /// A corner, the middle, or a third of the picture along this side.
    Spot(Spot),
    /// Half of the picture on this side.
    Half(Side),
    Point(Point),
    Area(Area),
    /// Drawn by hand.
    Stroke(Vec<Point>),
    /// Around a mark, or on it.
    Mark(Which),
    Beside(Box<At>, Side),
    Between(Box<At>, Box<At>),
    /// From the first to the second, for an arrow and a line.
    FromTo(Box<At>, Box<At>),
    /// Everything on this side of it: "everything below Book".
    Beyond(Box<At>, Side),
    Everything,
    /// All numbers, mail addresses or words that look private.
    Private,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Left,
    Right,
    Above,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    TopLeft,
    Top,
    TopRight,
    Left,
    Middle,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shift {
    /// "A little to the left" is half a step.
    Steps(Side, f32),
    /// In points.
    By(f32, f32),
    To(At),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Front,
    Forward,
    Backward,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineUp {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
    /// The same gaps from left to right.
    GapsAcross,
    GapsDown,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Crop {
    /// Keeps this.
    To(At),
    /// Cuts this off: "everything below Book".
    Off(At),
    /// As much as fits, around the middle or around the chosen part.
    Ratio(Ratio),
    Size(u32, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ratio(pub u32, pub u32);

/// Which way the strip lies that is cut out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Across {
    /// The picture becomes less high.
    #[default]
    LeftToRight,
    /// The picture becomes less wide.
    TopToBottom,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    Right,
    Left,
    Degrees(f32),
    MirrorAcross,
    MirrorDown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OwnStyle {
    Use(String),
    Rename(String, String),
    Forget(String),
}

/// What happens with the finished picture. The editor only makes it, the app does the rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Use {
    Copy,
    /// Only the words in it, or in the chosen part.
    CopyWords,
    Save(Option<Format>),
    /// With a name.
    SaveAs(String, Option<Format>),
    Print,
    /// Into the app that was used before.
    Insert,
    Close,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Png,
    Jpeg,
    Pdf,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_can_be_given_for_a_name() {
        let named = |name: &str| At::Named(name.into());
        let corner = At::Spot(Spot::TopLeft);
        let arrow = |from, to| Order::Put {
            tool: Tool::Arrow,
            settings: Vec::new(),
            at: At::FromTo(Box::new(from), Box::new(to)),
        };
        let order = arrow(
            named("Save"),
            At::Beside(Box::new(named("Book")), Side::Left),
        );
        assert_eq!(order.names(), ["Save", "Book"]);
        let beside = At::Beside(Box::new(corner.clone()), Side::Left);
        assert_eq!(
            order.with_place("Book", &corner),
            arrow(named("Save"), beside)
        );
        assert_eq!(order.with_place("Price", &corner), order);
        let spotlight = Order::Effect(Effect::Spotlight, vec![EffectSetting::At(named("Save"))]);
        assert_eq!(spotlight.names(), ["Save"]);
        let all = [
            Order::Crop(Crop::Off(At::Beyond(Box::new(named("Save")), Side::Below))),
            Order::Erase(At::Each(vec![named("Save"), corner.clone()]), Vec::new()),
            Order::Move(Which::Chosen, Shift::To(named("Save"))),
        ];
        for order in all {
            assert_eq!(order.names(), ["Save"], "{order:?}");
            assert!(order.with_place("Save", &corner).names().is_empty());
        }
        assert!(Order::Undo(1).names().is_empty());
    }
}
