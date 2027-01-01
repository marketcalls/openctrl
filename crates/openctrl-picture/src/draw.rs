//! Draws a sheet, for the screen and for the file, always in the same order:
//!
//! 1. the ground, with another color, light and filter, and dark around a spotlight,
//! 2. the marks from the back to the front, so an arrow stays red in a gray picture,
//! 3. what goes around it: watermark, caption, edges, border, page curl, slant, shadow and background.

mod letters;
mod marks;
mod under;
mod whole;

use crate::sheet::Sheet;
use openctrl_core::editor::Point;
use tiny_skia::{FilterQuality, IntSize, Pixmap, PixmapPaint, Transform};

pub use letters::Letters;

/// Draws one picture again and again while it is changed, and keeps what did not change.
pub struct Painter {
    letters: Letters,
}

/// How big the finished picture is, and where the sheet lies in it. Both in pixels of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    /// Where the top left corner of the sheet is.
    pub sheet: Point,
}

impl Painter {
    pub fn new(letters: Letters) -> Painter {
        Painter { letters }
    }

    /// The finished picture, `zoom` times as big. 1 is the size of the file.
    pub fn draw(&mut self, sheet: &Sheet, zoom: f32) -> Pixmap {
        let mut picture = under::ground(sheet, zoom);
        for mark in &sheet.marks {
            marks::draw(&mut picture, mark, sheet, zoom, &self.letters);
        }
        whole::dress(picture, sheet, zoom, &self.letters)
    }

    pub fn layout(&self, sheet: &Sheet) -> Layout {
        whole::layout(sheet)
    }
}

/// So many times as big. Never without any pixel.
fn scaled(picture: &Pixmap, zoom: f32) -> Pixmap {
    let side = |pixels: u32| ((pixels as f32 * zoom).round() as u32).max(1);
    let size = IntSize::from_wh(side(picture.width()), side(picture.height()));
    let Some(mut new) = size.and_then(|size| Pixmap::new(size.width(), size.height())) else {
        return picture.clone();
    };
    let transform = Transform::from_scale(
        new.width() as f32 / picture.width() as f32,
        new.height() as f32 / picture.height() as f32,
    );
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    new.draw_pixmap(0, 0, picture.as_ref(), &paint, transform, None);
    new
}
