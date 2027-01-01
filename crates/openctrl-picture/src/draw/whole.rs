//! What goes around the picture or over all of it.

use crate::draw::{Layout, Letters};
use crate::sheet::Sheet;
use openctrl_core::editor::Point;
use tiny_skia::Pixmap;

pub fn dress(picture: Pixmap, sheet: &Sheet, zoom: f32, letters: &Letters) -> Pixmap {
    let _ = (sheet, zoom, letters);
    picture
}

pub fn layout(sheet: &Sheet) -> Layout {
    Layout {
        width: sheet.ground.width() as f32,
        height: sheet.ground.height() as f32,
        sheet: Point::default(),
    }
}
