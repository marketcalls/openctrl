//! What lies below the marks: the picture itself, with everything that changes its colors.

mod filter;
mod light;
mod paint;
mod replace;
mod spotlight;

use super::scaled;
use crate::sheet::Sheet;
use tiny_skia::Pixmap;

/// The ground with what changes its colors and with the dark around a spotlight.
pub fn ground(sheet: &Sheet, zoom: f32) -> Pixmap {
    let whole = &sheet.whole;
    let changes = whole.replaced.is_some() || whole.light.is_some() || whole.filter.is_some();
    // The colors change in the full size, so that the picture on the screen is the same one as in the file.
    let changed = changes.then(|| colors(sheet));
    let full = changed.as_ref().unwrap_or(&sheet.ground);
    let mut picture = scaled(full, zoom);
    if let Some(spotlight) = &whole.spotlight {
        spotlight::shine(&mut picture, full, spotlight, sheet);
    }
    picture
}

fn colors(sheet: &Sheet) -> Pixmap {
    let mut picture = (*sheet.ground).clone();
    if let Some(replaced) = &sheet.whole.replaced {
        replace::replace(&mut picture, replaced);
    }
    if let Some(light) = &sheet.whole.light {
        light::change(&mut picture, light);
    }
    if let Some(filter) = &sheet.whole.filter {
        filter::change(&mut picture, filter, sheet.scale);
    }
    picture
}

#[cfg(test)]
mod tests;
