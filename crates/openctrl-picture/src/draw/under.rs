//! What lies below the marks.

use super::scaled;
use crate::sheet::Sheet;
use tiny_skia::Pixmap;

/// The ground with what changes its colors and with the dark around a spotlight.
pub fn ground(sheet: &Sheet, zoom: f32) -> Pixmap {
    scaled(&sheet.ground, zoom)
}
