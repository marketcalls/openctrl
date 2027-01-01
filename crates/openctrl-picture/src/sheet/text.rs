//! A sheet as a text, so that somebody can go on with it another day. Large pictures do not stand in it: whoever writes the text
//! keeps them beside it and gives each a name, and whoever reads it brings them back by that name.
//!
//! The text is JSON and says everything by the names that it has in the code. Whoever gives something another name, or adds or
//! removes something, raises [`VERSION`] and lets [`Sheet::read`] understand the older ones, too. An openctrl that is too old for a
//! text says so and leaves it alone, because it would lose what it does not know.

use super::{About, SharedPicture, Sheet, Thing, Whole};
use crate::mark::{Kind, Mark, Style};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Arc;
use tiny_skia::Pixmap;

/// 2: a part knows what stands on it.
const VERSION: u32 = 2;
/// In bytes. Nobody draws that much, so it is no file of openctrl.
const LONGEST: usize = 32 << 20;
/// Nothing on a picture is further away or larger. It is more than any number of a step.
const LARGEST: f64 = u32::MAX as f64;

/// Why a text does not become a sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRead {
    /// A newer openctrl has written it.
    Newer,
    /// It is damaged, or a picture that belongs to it is not there.
    Broken,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    #[serde(rename = "openctrl_picture")]
    _version: u32,
    ground: String,
    scale: f32,
    about: About,
    things: Vec<Thing>,
    /// From the back to the front.
    marks: Vec<Written>,
    whole: Whole,
    /// The picture of the watermark, if it has one.
    watermark: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    mark: Mark,
    /// Of a piece.
    pixels: Option<String>,
}

impl Sheet {
    /// `name` keeps a picture and says what it is called. It is asked once for each.
    pub fn as_text(&self, name: &mut dyn FnMut(&Arc<Pixmap>) -> String) -> String {
        let ground = name(&self.ground);
        let marks = self.marks.iter().filter_map(|mark| {
            let pixels = match &mark.kind {
                Kind::Piece { pixels, .. } => Some(name(pixels)),
                _ => None,
            };
            Some(json!({ "mark": written(mark)?, "pixels": pixels }))
        });
        let marks: Vec<_> = marks.collect();
        let things: Vec<_> = self.things.iter().filter_map(sound).collect();
        let watermark = self.whole.watermark.as_ref();
        let watermark = watermark.and_then(|it| it.picture.as_ref());
        let page = json!({
            "openctrl_picture": VERSION,
            "ground": ground,
            "scale": sound(&self.scale).unwrap_or(json!(1.0)),
            "about": &*self.about,
            "things": things,
            "marks": marks,
            "whole": sound(&self.whole).unwrap_or(json!(Whole::default())),
            "watermark": watermark.map(|it| name(&it.0)),
        });
        page.to_string()
    }

    /// `picture` brings what was kept under a name.
    pub fn read(
        text: &str,
        picture: &mut dyn FnMut(&str) -> Option<Arc<Pixmap>>,
    ) -> Result<Sheet, NotRead> {
        if text.len() > LONGEST {
            return Err(NotRead::Broken);
        }
        let page: Value = serde_json::from_str(text).map_err(|_| NotRead::Broken)?;
        match page["openctrl_picture"].as_u64() {
            Some(version) if version > u64::from(VERSION) => return Err(NotRead::Newer),
            Some(1..) if is_sound(&page) => {}
            _ => return Err(NotRead::Broken),
        }
        let page = Page::deserialize(page).map_err(|_| NotRead::Broken)?;
        page.sheet(picture).ok_or(NotRead::Broken)
    }
}

impl Page {
    fn sheet(self, picture: &mut dyn FnMut(&str) -> Option<Arc<Pixmap>>) -> Option<Sheet> {
        let mut ids = HashSet::new();
        let mut marks = Vec::with_capacity(self.marks.len());
        for Written { mut mark, pixels } in self.marks {
            // The editor finds a mark by its number.
            if !ids.insert(mark.id) {
                return None;
            }
            if let Kind::Piece { pixels: empty, .. } = &mut mark.kind {
                *empty = picture(&pixels?)?;
            }
            marks.push(Arc::new(mark));
        }
        let mut whole = self.whole;
        if let Some(name) = self.watermark {
            let picture = SharedPicture(picture(&name)?);
            whole.watermark.as_mut()?.picture = Some(picture);
        }
        Some(Sheet {
            ground: picture(&self.ground)?,
            scale: (self.scale > 0.0).then_some(self.scale)?,
            things: self.things.into(),
            marks,
            whole,
            about: Arc::new(self.about),
        })
    }
}

/// With an odd setting it keeps its place and gets the usual look. Without it, one could see again what it hides.
fn written(mark: &Mark) -> Option<Value> {
    sound(mark).or_else(|| {
        let style = Style {
            cover: mark.style.cover,
            words: mark.style.words.clone(),
            symbol: mark.style.symbol.clone(),
            ..Style::of(mark.kind.tool())
        };
        sound(&Mark {
            style,
            turned: 0.0,
            ..mark.clone()
        })
    })
}

/// Nothing for what could not be read again. A number that is none would make the whole text unreadable, and a mark that lies
/// nowhere cannot be seen anyway.
fn sound<T: Serialize + DeserializeOwned>(it: &T) -> Option<Value> {
    let value = serde_json::to_value(it).ok()?;
    (is_sound(&value) && T::deserialize(&value).is_ok()).then_some(value)
}

fn is_sound(value: &Value) -> bool {
    match value {
        Value::Number(number) => number.as_f64().is_some_and(|it| it.abs() <= LARGEST),
        Value::Array(all) => all.iter().all(is_sound),
        Value::Object(all) => all.values().all(is_sound),
        _ => true,
    }
}

#[cfg(test)]
mod tests;
