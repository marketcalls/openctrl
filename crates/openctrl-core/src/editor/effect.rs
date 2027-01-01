//! What changes the whole picture. Nothing of it is final: each can be changed or taken off at any time.

use super::{Amount, At, Color, Side};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Effect {
    Shadow,
    Border,
    Edges,
    Caption,
    Slant,
    PageCurl,
    LightAndColor,
    Filter,
    ReplaceColor,
    Spotlight,
    Watermark,
    Background,
}

impl Effect {
    /// In the order of the design.
    pub const ALL: [Effect; 12] = [
        Effect::Shadow,
        Effect::Border,
        Effect::Edges,
        Effect::Caption,
        Effect::Slant,
        Effect::PageCurl,
        Effect::LightAndColor,
        Effect::Filter,
        Effect::ReplaceColor,
        Effect::Spotlight,
        Effect::Watermark,
        Effect::Background,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Effect::Shadow => "Shadow",
            Effect::Border => "Border",
            Effect::Edges => "Edges",
            Effect::Caption => "Caption",
            Effect::Slant => "Slant",
            Effect::PageCurl => "Page curl",
            Effect::LightAndColor => "Light and color",
            Effect::Filter => "Filter",
            Effect::ReplaceColor => "Replace a color",
            Effect::Spotlight => "Spotlight",
            Effect::Watermark => "Watermark",
            Effect::Background => "Background",
        }
    }
}

/// Which of them an effect takes stands in `docs/design/pictures-and-videos.md`. It passes over the others.
#[derive(Clone, Debug, PartialEq)]
pub enum EffectSetting {
    Color(Color),
    Width(Amount),
    Soft(Amount),
    Distance(Amount),
    /// From 0 to 100.
    Dark(Amount),
    Edge(EdgeForm),
    Sides(Sides),
    /// Of edges and of a watermark in points, and of a page curl from 0 to 100.
    Size(Amount),
    Date(bool),
    App(bool),
    Words(String),
    /// Away to this side.
    To(Side),
    /// From 0 to 100.
    Much(Amount),
    Corner(Corner),
    /// From -100 to 100, like the three below.
    Brightness(Amount),
    Contrast(Amount),
    Colorful(Amount),
    /// Less than nothing is colder, more is warmer.
    Tone(Amount),
    Filter(FilterKind),
    /// From 0 to 100.
    Strength(Amount),
    /// The color that is replaced, and by `Color`.
    From(Color),
    /// From 0 to 100.
    Alike(Amount),
    /// What a spotlight is on, or where a color is replaced.
    At(At),
    Round(bool),
    /// How many times as big: 1.5 is one and a half times.
    Bigger(Amount),
    /// From 0 to 100.
    SeeThrough(Amount),
    /// The name of a picture of the person, for a watermark.
    Picture(String),
    /// Around the picture, in points.
    Room(Amount),
    /// How round the corners are, in points.
    Corners(Amount),
}

/// Of the edges of a picture, and of both sides of a strip that was cut out. Nothing for a straight one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeForm {
    #[default]
    Torn,
    Waves,
    Fade,
    Zigzag,
    /// Half circles side by side.
    Round,
}

impl EdgeForm {
    pub const ALL: [EdgeForm; 5] = [
        EdgeForm::Torn,
        EdgeForm::Waves,
        EdgeForm::Fade,
        EdgeForm::Zigzag,
        EdgeForm::Round,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sides {
    #[default]
    All,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
    Middle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterKind {
    #[default]
    Gray,
    Old,
    Pencil,
    Sharp,
}
