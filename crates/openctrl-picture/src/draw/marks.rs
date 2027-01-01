//! One mark.

use crate::draw::Letters;
use crate::mark::Mark;
use crate::sheet::Sheet;
use tiny_skia::Pixmap;

/// `picture` is the whole sheet, `zoom` times as big.
pub fn draw(picture: &mut Pixmap, mark: &Mark, sheet: &Sheet, zoom: f32, letters: &Letters) {
    let _ = (picture, mark, sheet, zoom, letters);
}
