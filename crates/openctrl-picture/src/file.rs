//! The bytes of a saved picture, and its name.

use tiny_skia::Pixmap;

/// Nothing if it cannot be read, or if it is larger than any display.
pub fn read(bytes: &[u8]) -> Option<Pixmap> {
    let _ = bytes;
    None
}

/// `scale` says how many pixels a point has, so that other programs show it in its real size.
pub fn png(picture: &Pixmap, scale: f32) -> Option<Vec<u8>> {
    let _ = (picture, scale);
    None
}

/// What can be seen through becomes white. `quality` goes from 1 to 100.
pub fn jpeg(picture: &Pixmap, quality: u8) -> Option<Vec<u8>> {
    let _ = (picture, quality);
    None
}

/// One page as big as the picture.
pub fn pdf(picture: &Pixmap, scale: f32) -> Option<Vec<u8>> {
    let _ = (picture, scale);
    None
}

/// A name that every system allows, without its ending, from what the person said. Nothing if nothing of it is left.
pub fn name(words: &str) -> Option<String> {
    let _ = words;
    None
}
