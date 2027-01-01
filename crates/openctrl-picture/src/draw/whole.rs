//! What goes around the picture or over all of it. Each part gets the picture as the one before it left it, and all sizes come from
//! the picture itself, so that it looks the same on the screen and in the file.

mod caption;
mod curl;
mod frame;
mod places;
mod slant;
mod under_it;
mod watermark;

use crate::draw::{Layout, Letters};
use crate::pixels::sane;
use crate::sheet::Sheet;
use openctrl_core::editor::Point;
use places::Places;
use tiny_skia::Pixmap;

pub use places::Slanted;

/// How much in a picture a point is, and how much bigger than the file it is drawn.
#[derive(Clone, Copy)]
struct Size {
    /// Pixels of the picture in a point.
    scale: f32,
    zoom: f32,
}

impl Size {
    /// So many points in pixels of what is drawn.
    fn points(self, points: f32) -> f32 {
        points * self.scale * self.zoom
    }

    /// So many pixels of the picture in whole pixels of what is drawn. What is there stays there, also in a tiny picture.
    fn pixels(self, pixels: f32) -> usize {
        let drawn = (pixels * self.zoom).round() as usize;
        if pixels > 0.0 { drawn.max(1) } else { 0 }
    }
}

pub fn dress(picture: Pixmap, sheet: &Sheet, zoom: f32, letters: &Letters) -> Pixmap {
    let whole = &sheet.whole;
    let places = Places::of(sheet);
    let (drawn, full) = (picture.width() as f32, sheet.ground.width() as f32);
    // A picture that would be too large or too small for any screen was drawn in another size than asked for.
    let as_asked = (drawn - full * zoom).abs() <= 0.51;
    let size = Size {
        scale: places::scale_of(sheet),
        zoom: if as_asked { zoom } else { drawn / full },
    };
    let mut picture = picture;
    if let Some(watermark) = &whole.watermark {
        watermark::stamp(&mut picture, watermark, size, letters);
    }
    if let Some(caption) = &whole.caption {
        picture = caption::write_below(picture, caption, sheet, &places, size, letters);
    }
    picture = frame::shape(picture, whole, &places, size);
    if let Some(curl) = &whole.curl {
        curl::curl(&mut picture, curl);
    }
    if let Some(slant) = &places.slant {
        picture = slant.drawn(picture);
    }
    under_it::lay(picture, whole, &places, size)
}

pub fn layout(sheet: &Sheet) -> Layout {
    let places = Places::of(sheet);
    let slanted = places.slanted();
    Layout {
        width: places.all.0,
        height: places.all.1,
        sheet: slanted.seen(Point::default()),
        slanted,
    }
}

#[cfg(test)]
mod tests;
