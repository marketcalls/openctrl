//! The picture at one moment.

mod parts;
mod taken;
mod text;
mod words;

use crate::mark::Mark;
use openctrl_core::editor::{Area, Color, Corner, EdgeForm, FilterKind, Side, Sides};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tiny_skia::Pixmap;

pub(crate) use parts::only;
pub use text::NotRead;
pub(crate) use words::hidden_by;
pub use words::in_words;

/// A copy costs next to nothing, because what is large is shared. So every state before a change is simply kept.
#[derive(Clone, Debug)]
pub struct Sheet {
    /// What the marks lie on. Cropping, filling, erasing and the like make a new one.
    pub ground: Arc<Pixmap>,
    /// How many pixels one point had on the display that it was taken from: 1, 1.25, 1.5 or 2.
    pub scale: f32,
    /// What openctrl knows about the picture, so that "on Save" finds its place.
    pub things: Arc<[Thing]>,
    /// From the back to the front. Their numbers in the list are their places here, from 1.
    pub marks: Vec<Arc<Mark>>,
    pub whole: Whole,
    pub about: Arc<About>,
}

/// Something that can be seen in the picture and has a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thing {
    pub name: String,
    pub kind: ThingKind,
    pub area: Area,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ThingKind {
    /// Something that can be pressed or filled in.
    Control,
    /// A text that the window itself told.
    Text,
    /// A picture in the picture.
    Image,
    /// One word that was recognized. Words of a line follow each other, and a line begins with `first` set.
    Word { first: bool },
}

/// Where the picture comes from. It stays on this computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct About {
    pub app: String,
    /// The title of the window.
    pub title: String,
    /// Year, month, day, hour, minute, second, as the clock of the person shows it.
    pub taken: [i32; 6],
    /// Why nobody could read the words in it, for the person. What is private in it could be missed then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<String>,
}

/// What changes the whole picture. Nothing for what is not on it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Whole {
    pub shadow: Option<WholeShadow>,
    pub border: Option<Border>,
    pub edges: Option<Edges>,
    pub caption: Option<Caption>,
    pub slant: Option<Slant>,
    pub curl: Option<Curl>,
    pub light: Option<Light>,
    pub filter: Option<Filter>,
    pub replaced: Option<Replaced>,
    pub spotlight: Option<Spotlight>,
    pub watermark: Option<Watermark>,
    pub background: Option<Background>,
}

/// Sizes are in points, and parts of something go from 0 to 1, here and below.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WholeShadow {
    pub soft: f32,
    pub distance: f32,
    pub dark: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Border {
    pub color: Color,
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edges {
    pub form: EdgeForm,
    pub sides: Sides,
    pub size: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Caption {
    pub date: bool,
    pub app: bool,
    pub words: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slant {
    pub to: Side,
    pub much: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Curl {
    pub corner: Corner,
    pub size: f32,
}

/// Each from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    pub brightness: f32,
    pub contrast: f32,
    pub colorful: f32,
    pub tone: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    pub kind: FilterKind,
    pub strength: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replaced {
    pub from: Color,
    pub to: Color,
    pub alike: f32,
    /// Nothing for the whole picture.
    pub only_in: Option<Area>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spotlight {
    pub area: Area,
    pub round: bool,
    pub dark: f32,
    /// 1 leaves it as big as it is.
    pub bigger: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Watermark {
    pub words: String,
    /// Instead of words. `text.rs` writes it beside the text and brings it back.
    #[serde(skip)]
    pub picture: Option<SharedPicture>,
    pub corner: Corner,
    pub see_through: f32,
    /// Of the letters, or the height of the picture.
    pub size: f32,
}

/// Equal only if it is the same one, because nobody has to compare its pixels.
#[derive(Clone, Debug)]
pub struct SharedPicture(pub Arc<Pixmap>);

impl PartialEq for SharedPicture {
    fn eq(&self, other: &SharedPicture) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Background {
    pub color: Color,
    pub room: f32,
    pub corners: f32,
}
