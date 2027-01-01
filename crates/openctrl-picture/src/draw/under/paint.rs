//! Gives every pixel another color, that depends only on the one it has.

use crate::pixels::bands::in_bands;
use openctrl_core::editor::Area;
use tiny_skia::{ColorU8, Pixmap, PremultipliedColorU8};

/// `change` gets and gives red, green and blue from 0 to 1. Only inside of the area, if there is one.
pub(super) fn repaint(
    picture: &mut Pixmap,
    only_in: Option<Area>,
    change: impl Fn([f32; 3]) -> [f32; 3] + Sync,
) {
    let (width, height) = (picture.width() as usize, picture.height() as usize);
    let (mut columns, mut lines) = (0..width, 0..height);
    if let Some(area) = only_in {
        let pixel = |place: f32, all: usize| place.round().clamp(0.0, all as f32) as usize;
        columns = pixel(area.x, width)..pixel(area.right(), width);
        lines = pixel(area.y, height)..pixel(area.bottom(), height);
    }
    if columns.is_empty() || lines.is_empty() {
        return;
    }
    in_bands(picture.pixels_mut(), width, |first, rows| {
        // On a screen most pixels look like the one before, so most of them need no sums.
        let mut last = (
            PremultipliedColorU8::TRANSPARENT,
            PremultipliedColorU8::TRANSPARENT,
        );
        for (number, row) in rows.chunks_exact_mut(width).enumerate() {
            if !lines.contains(&(first + number)) {
                continue;
            }
            for pixel in &mut row[columns.clone()] {
                if *pixel != last.0 {
                    last = (*pixel, repainted(*pixel, &change));
                }
                *pixel = last.1;
            }
        }
    });
}

fn repainted(
    pixel: PremultipliedColorU8,
    change: impl Fn([f32; 3]) -> [f32; 3],
) -> PremultipliedColorU8 {
    let color = pixel.demultiply();
    let parts = [color.red(), color.green(), color.blue()].map(|cell| f32::from(cell) / 255.0);
    let [red, green, blue] = change(parts).map(|part| (part * 255.0 + 0.5) as u8);
    ColorU8::from_rgba(red, green, blue, color.alpha()).premultiply()
}

/// How bright a color looks.
pub(super) fn brightness([red, green, blue]: [f32; 3]) -> f32 {
    0.299 * red + 0.587 * green + 0.114 * blue
}

pub(super) fn mixed(one: [f32; 3], other: [f32; 3], part: f32) -> [f32; 3] {
    [0, 1, 2].map(|channel| one[channel] + (other[channel] - one[channel]) * part)
}
