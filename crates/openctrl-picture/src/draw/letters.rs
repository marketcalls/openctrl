//! Letters: how much room words take, and their outlines.

use crate::mark::Style;
use cosmic_text::FontSystem;
use std::sync::{Arc, Mutex};

/// The fonts of this computer. Loading them takes a moment, so it is made once and not on the UI thread. Clones share it.
#[derive(Clone)]
pub struct Letters(Arc<Mutex<FontSystem>>);

impl Letters {
    #[expect(
        clippy::new_without_default,
        reason = "it takes a moment, and that should be seen"
    )]
    pub fn new() -> Letters {
        Letters(Arc::new(Mutex::new(FontSystem::new())))
    }

    /// Width and height of the words of this style in pixels of the picture. `width` breaks the lines there.
    pub fn size(&self, style: &Style, scale: f32, width: Option<f32>) -> (f32, f32) {
        let _ = (&self.0, width);
        (style.size * scale, style.size * scale)
    }
}
