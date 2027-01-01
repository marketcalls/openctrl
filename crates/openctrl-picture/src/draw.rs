//! Draws a sheet, for the screen and for the file, always in the same order:
//!
//! 1. the ground, with another color, light and filter, and dark around a spotlight,
//! 2. the marks from the back to the front, so an arrow stays red in a gray picture,
//! 3. what goes around it: watermark, caption, edges, border, page curl, slant, shadow and background.

mod cut;
mod damage;
mod fit;
mod ground;
mod hidden;
mod layer;
mod letters;
#[cfg(test)]
mod look;
mod marks;
mod part;
#[cfg(test)]
pub(crate) mod samples;
mod seen;
mod soft;
#[cfg(test)]
mod speed;
mod stack;
#[cfg(test)]
mod tests;
mod trace;
mod under;
mod whole;

use crate::sheet::Sheet;
use ground::Ground;
use layer::Region;
use marks::Paper;
use openctrl_core::editor::{Area, Color, Point, Symbol};
use stack::Stack;
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::Pixmap;

pub(crate) use ground::as_it_may_be_seen;
pub use letters::{Letters, Lines, Shaped};
pub(crate) use marks::bubbles::{needed as bubble_around, room as room_in_a_bubble};
pub(crate) use marks::washed;
pub(crate) use part::{light, round_stroke};
pub(crate) use trace::round_box;
pub(crate) use whole::layout;

/// Draws one picture again and again while it is changed, and keeps what did not change. It remembers one size, so whoever needs
/// another one beside it, such as the file beside the screen, makes a second painter with the same letters.
pub struct Painter {
    letters: Letters,
    own: HashMap<String, Arc<Pixmap>>,
    ground: Option<Ground>,
    stack: Option<Stack>,
    /// What lies below the part that is in view, if only that is drawn.
    cut: Option<seen::Cut>,
}

/// How big the finished picture is, and where the sheet lies in it. Both in pixels of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    /// Where the top left corner of the sheet is.
    pub sheet: Point,
    /// What `to_sheet` and `from_sheet` need, which also work with a slant.
    slanted: whole::Slanted,
}

impl Painter {
    pub fn new(letters: Letters) -> Painter {
        Painter {
            letters,
            own: HashMap::new(),
            ground: None,
            stack: None,
            cut: None,
        }
    }

    /// The finished picture, `zoom` times as big. 1 is the size of the file. A zoom that no computer has the memory for becomes
    /// smaller, so the size of the result counts.
    pub fn draw(&mut self, sheet: &Sheet, zoom: f32) -> Pixmap {
        let zoom = stack::sound_zoom(sheet.ground.width(), sheet.ground.height(), zoom);
        let kept = self.ground.take().and_then(|mut ground| {
            let changed = ground.follow(sheet, zoom, &self.letters)?;
            Some((ground, changed))
        });
        let anew = kept.is_none();
        let (ground, changed) = kept.unwrap_or_else(|| {
            let ground = Ground::new(sheet, zoom, &self.letters);
            (ground, Region::default())
        });
        let limit = Region::new(ground.picture.width(), ground.picture.height());
        let paper = Paper {
            zoom,
            scale: part::sound_scale(sheet.scale),
            letters: &self.letters,
            own: &self.own,
            limit,
        };
        let stack = match self.stack.take().filter(|stack| stack.fits(&paper)) {
            Some(mut stack) => {
                let changed = if anew { limit } else { changed };
                stack.follow(sheet, &paper, &ground, changed);
                stack
            }
            None => Stack::new(sheet, &paper, &ground),
        };
        let picture = stack.picture().clone();
        self.ground = Some(ground);
        self.stack = Some(stack);
        whole::dress(picture, sheet, zoom, &self.letters)
    }

    pub fn letters(&self) -> &Letters {
        &self.letters
    }

    /// The picture for a symbol of the person, which a mark calls by this name.
    pub fn keep_symbol(&mut self, name: &str, picture: Arc<Pixmap>) {
        self.own.insert(name.to_owned(), picture);
        self.stack = None;
    }

    /// A symbol for a button, `size` pixels wide and high.
    pub fn icon(symbol: &Symbol, size: u32, color: Color) -> Pixmap {
        marks::icon(symbol, size, color)
    }

    pub fn layout(&self, sheet: &Sheet) -> Layout {
        whole::layout(sheet)
    }
}

/// So many times as big. Never without any pixel. In the same way as every part that is drawn anew later, or the two would not fit
/// together, and a black-out would get a light line around it.
fn scaled(picture: &Pixmap, zoom: f32) -> Pixmap {
    let side = |pixels: u32| ((pixels as f32 * zoom).round() as u32).max(1);
    let (width, height) = (side(picture.width()), side(picture.height()));
    let area = Area {
        x: 0.0,
        y: 0.0,
        width: width as f32,
        height: height as f32,
    };
    fit::part(picture, area, Region::new(width, height)).unwrap_or_else(|| picture.clone())
}
