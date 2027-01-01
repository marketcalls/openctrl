//! Letters: how much room words take, and their outlines.
//!
//! Lines are set once, in points and without regard to any zoom, and only their outlines are made bigger or smaller. So they break
//! at the same places on the screen and in the file, and are sharp in both.

mod fonts;
mod lines;
mod signs;
#[cfg(test)]
pub mod test_font;
#[cfg(test)]
mod tests;

use crate::draw::layer::{Fall, Layer, Region};
use crate::draw::marks;
use crate::draw::part::{self, Part};
use crate::mark::{Mark, Style};
use cosmic_text::FontSystem;
use fonts::Fonts;
use lines::Wish;
use openctrl_core::editor::{Area, Point};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tiny_skia::{Path, Pixmap, Transform};

/// The fonts of this computer. Loading them takes a moment, so it is made once and not on the UI thread. Clones share it.
#[derive(Clone)]
pub struct Letters(Arc<Mutex<Fonts>>);

/// Words in their lines, ready to be drawn. Everything is in points, from the top left corner of the first line.
#[derive(Debug, Default)]
pub struct Words {
    pub width: f32,
    pub height: f32,
    pub outline: Option<Path>,
    /// Those of a font without bold letters. They get a line around them as wide as `made_bold`.
    pub bolder: Option<Path>,
    pub made_bold: f32,
    pub underline: Option<Path>,
    pub colored: Vec<ColoredSign>,
}

/// How words break into lines.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lines {
    pub count: usize,
    /// How wide the longest one is, without the blanks around it.
    pub longest: f32,
}

/// An emoji. It brings its own colors.
#[derive(Clone, Debug)]
pub struct ColoredSign {
    pub pixels: Arc<Pixmap>,
    pub area: Area,
}

impl Letters {
    #[expect(
        clippy::new_without_default,
        reason = "it takes a moment, and that should be seen"
    )]
    pub fn new() -> Letters {
        Letters::with(FontSystem::new())
    }

    /// Without any font, at once. Words only keep a place as large as they probably are, until the real ones come.
    pub fn none() -> Letters {
        let nothing = cosmic_text::fontdb::Database::new();
        Letters::with(FontSystem::new_with_locale_and_db("en-US".into(), nothing))
    }

    fn with(system: FontSystem) -> Letters {
        Letters(Arc::new(Mutex::new(Fonts::new(system))))
    }

    /// Width and height of the words of this style in pixels of the picture. `width` breaks the lines there.
    pub fn size(&self, style: &Style, scale: f32, width: Option<f32>) -> (f32, f32) {
        let scale = part::sound_scale(scale);
        let words = self.set(&style.words, style, width.map(|width| width / scale));
        (words.width * scale, words.height * scale)
    }

    /// Into how many lines the words of this style break at this width. For whoever writes them into a file that another app shows, and
    /// so has to know before whether they fit. All of it is in the unit of the size of the letters.
    pub fn lines(&self, style: &Style, width: Option<f32>) -> Lines {
        let wish = Wish::new(&style.words, style, width);
        self.fonts().count(&wish)
    }

    /// Where a mark is, in pixels of the picture: without its edge and its shadow, and before it is turned. It is turned around the
    /// middle of this area. A bubble counts with the size that it needs for its words. `scale` belongs to the sheet.
    pub fn area_of(&self, mark: &Mark, scale: f32) -> Option<Area> {
        marks::area(mark, scale, self)
    }

    /// The names of all fonts for a list, in the order of the alphabet.
    pub fn names(&self) -> Vec<String> {
        self.fonts().names()
    }

    /// One or more lines in the color and with the edge of this style. `at` is the top left corner in pixels of the output, and
    /// `scale` says how many of them a point has there.
    pub fn write(&self, picture: &mut Pixmap, words: &str, style: &Style, at: Point, scale: f32) {
        if !(at.x.is_finite() && at.y.is_finite() && scale.is_finite() && scale > 0.0) {
            return;
        }
        let words = self.set(words, style, None);
        let parts = words.parts(style, Transform::from_scale(scale, scale), scale);
        let place = Transform::from_translate(at.x, at.y);
        let whole = Region::new(picture.width(), picture.height());
        let fall = style.shadow.as_ref().map(|shadow| Fall::of(shadow, scale));
        if let Some(layer) = Layer::whole(&parts, place, fall.as_ref(), style.see_through, whole) {
            layer.onto(picture, whole, whole);
        }
    }

    #[cfg(test)]
    fn only(fonts: Vec<Vec<u8>>) -> Letters {
        let mut all = cosmic_text::fontdb::Database::new();
        fonts.into_iter().for_each(|font| all.load_font_data(font));
        Letters::with(FontSystem::new_with_locale_and_db("en-US".to_owned(), all))
    }

    /// `width` in points.
    pub(super) fn set(&self, words: &str, style: &Style, width: Option<f32>) -> Arc<Words> {
        let wish = Wish::new(words, style, width);
        let mut fonts = self.fonts();
        fonts.words(wish)
    }

    /// A panic in another thread leaves nothing half done in here, so the fonts stay useful after one.
    fn fonts(&self) -> MutexGuard<'_, Fonts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Words {
    /// Where there really is something, without the free room of the lines.
    pub fn ink(&self) -> Option<Area> {
        let paths = [&self.outline, &self.bolder].into_iter().flatten();
        let signs = self.colored.iter().map(|sign| sign.area);
        paths
            .map(part::area_of)
            .chain(signs)
            .reduce(|all, one| all.with(&one))
    }

    /// What has to be drawn for them, with the edge below. `place` takes points to where the other parts of a mark are, and `scale`
    /// is the size of a point there.
    pub fn parts(&self, style: &Style, place: Transform, scale: f32) -> Vec<Part> {
        let paths = |path: &Option<Path>| path.clone().and_then(|path| path.transform(place));
        let (outline, bolder) = (paths(&self.outline), paths(&self.bolder));
        let underline = paths(&self.underline);
        let bold = self.made_bold * scale;
        let mut parts = Vec::new();
        let edge = part::size(style.edge_width, 0.0, 200.0) * scale;
        if let Some(color) = style.edge.filter(|_| edge > 0.0) {
            let all = [(&outline, 0.0), (&underline, 0.0), (&bolder, bold)];
            for (path, more) in all {
                let line = |path: &Path| Part::line(path.clone(), color, 2.0 * edge + more);
                parts.extend(path.as_ref().map(line));
            }
        }
        parts.extend(
            bolder
                .as_ref()
                .map(|path| Part::line(path.clone(), style.color, bold)),
        );
        for path in [outline, bolder, underline].into_iter().flatten() {
            parts.push(Part::fill(path, style.color));
        }
        parts.extend(self.colored.iter().map(|sign| Part::Picture {
            pixels: sign.pixels.clone(),
            area: part::moved(sign.area, place),
            inside: None,
        }));
        parts
    }
}
