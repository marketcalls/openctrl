//! How a mark looks, and what can be changed about it.

use super::Color;
use serde::{Deserialize, Serialize};

/// How much of something. "Wider" and "a little wider" are steps, "width 8" says it exactly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    To(f32),
    /// One step is what one press of a button does. "A little" is half of one, "much" is two, and less than nothing makes it
    /// smaller.
    Steps(f32),
}

/// One thing about a mark. Sizes are in points, so that they look the same in the picture of any display.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    /// Of a line, of letters, of the circle of a step, and of whatever has only one.
    Color(Color),
    /// "Lighter", "stronger": in steps.
    Lighter(f32),
    Stronger(f32),
    /// Nothing leaves it open.
    Inside(Option<Color>),
    Edge(Option<Color>),
    EdgeWidth(Amount),
    Width(Amount),
    Line(Dashes),
    Start(Tip),
    End(Tip),
    StartSize(Amount),
    EndSize(Amount),
    /// From 0, which covers everything, to 100, which shows nothing of the mark.
    SeeThrough(Amount),
    Curved(bool),
    Smooth(bool),
    /// A pen with a square tip.
    SquareTip(bool),
    /// A marker keeps to the line of text below it.
    FollowsText(bool),
    Shadow(ShadowSetting),
    Form(Form),
    Bubble(BubbleForm),
    GrowsWithWords(bool),
    Symbol(Symbol),
    Words(String),
    /// By its name. Without a name it is the font of the system again.
    Font(String),
    Bold(bool),
    Italic(bool),
    Underlined(bool),
    Align(Align),
    /// Of letters, of a symbol and of the circle of a step.
    Size(Amount),
    /// As a part of the size of the letters, such as 1.2.
    LineSpace(Amount),
    Count(Count),
    /// Of a step. Those that are put later go on from it.
    Number(u32),
    /// Of what stands in the circle of a step, and of the words in a bubble. `Color` is the circle or the bubble itself.
    NumberColor(Color),
    /// How many times as big a magnifier shows it.
    Bigger(Amount),
    Cover(Cover),
    /// Of the blur and the squares, from 1 to 100.
    Strength(Amount),
    /// How different a color may be and still count as the same, from 0 to 100.
    Alike(Amount),
    /// In the whole picture, or only what hangs together with the place.
    Everywhere(bool),
    Behind(Behind),
    SoftEdge(Amount),
    /// The bars of Simplify take their colors from what they cover.
    ColorsFromPicture(bool),
    /// Its boxes cover pictures, too, and not only words.
    PicturesToo(bool),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ShadowSetting {
    On(bool),
    Direction(Direction),
    Color(Color),
    Soft(Amount),
    Distance(Amount),
}

/// Where a shadow falls. Nine, because it can also lie evenly around.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    TopLeft,
    Top,
    TopRight,
    Left,
    Around,
    Right,
    BottomLeft,
    #[default]
    Bottom,
    BottomRight,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dashes {
    #[default]
    Full,
    Dashes,
    Dots,
}

/// The end of a line or of an arrow.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tip {
    /// Round, as the line is.
    #[default]
    Plain,
    Flat,
    Head,
    Dot,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    #[default]
    Box,
    Circle,
    RoundedBox,
    Triangle,
    Star,
    Hexagon,
    Diamond,
    /// A circle with its point below, for the number of a step.
    Drop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BubbleForm {
    #[default]
    Rounded,
    Box,
    Oval,
    /// With small circles that lead to it.
    Thought,
    Cloud,
    Shout,
    /// Dashed, as if it was said quietly.
    Whisper,
    /// A box with a line to the place instead of a tip.
    Callout,
    Underline,
    Banner,
    ArrowBox,
    Note,
}

impl BubbleForm {
    pub const ALL: [BubbleForm; 12] = [
        BubbleForm::Rounded,
        BubbleForm::Box,
        BubbleForm::Oval,
        BubbleForm::Thought,
        BubbleForm::Cloud,
        BubbleForm::Shout,
        BubbleForm::Whisper,
        BubbleForm::Callout,
        BubbleForm::Underline,
        BubbleForm::Banner,
        BubbleForm::ArrowBox,
        BubbleForm::Note,
    ];
}

/// Those that openctrl draws itself, and those of the person by the name of their file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Symbol {
    #[default]
    Check,
    Cross,
    Question,
    Exclamation,
    Star,
    Heart,
    Plus,
    Minus,
    Pointer,
    Hand,
    Pin,
    Flag,
    Lamp,
    Lock,
    Warning,
    Info,
    ThumbUp,
    ThumbDown,
    Smile,
    Fire,
    Clock,
    Eye,
    Person,
    Key,
    Own(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Count {
    #[default]
    Numbers,
    Capitals,
    Letters,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    /// The only one that nobody can undo from the saved picture.
    #[default]
    BlackOut,
    Blur,
    Squares,
}

/// What stays where something was taken out of the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Behind {
    /// Nothing, so one sees through.
    Empty,
    /// The colors around it.
    #[default]
    FilledIn,
}
