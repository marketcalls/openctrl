//! Finds everything of one color.

use super::bands::in_bands;
use openctrl_core::editor::{Color, Point};
use tiny_skia::{Mask, Pixmap, PremultipliedColorU8};

/// The largest distance that two colors can have.
const FARTHEST: f32 = 765.0;
/// What does not have the color, what has it, and what has it and hangs together with the place.
const OTHER: u8 = 0;
const SAME: u8 = 1;
const FOUND: u8 = 255;

/// Every pixel with about this color. `from` only takes what hangs together with that place. `alike` goes from 0 to 100.
pub fn same_color(picture: &Pixmap, color: Color, from: Option<Point>, alike: f32) -> Option<Mask> {
    let mut mask = Mask::new(picture.width(), picture.height())?;
    let width = picture.width() as usize;
    let start = from.map(|place| super::index_of(picture, place));
    if start == Some(None) {
        // Beside the picture is nothing.
        return Some(mask);
    }
    let start = start.flatten();
    let pixels = picture.pixels();
    // Where one sees through there is no color, so the whole hole is the same.
    let hole = start.is_some_and(|index| pixels[index].alpha() == 0);
    let wanted = Wanted {
        color,
        hole,
        farthest: FARTHEST * super::sane(alike, 0.0, 100.0) / 100.0,
    };
    let found = if start.is_some() { SAME } else { FOUND };
    in_bands(mask.data_mut(), width, |first, rows| {
        let pixels = &pixels[first * width..][..rows.len()];
        let mut last = (pixels[0], wanted.has(pixels[0]));
        for (covered, pixel) in rows.iter_mut().zip(pixels) {
            // On a screen most pixels look like the one before.
            if *pixel != last.0 {
                last = (*pixel, wanted.has(*pixel));
            }
            *covered = if last.1 { found } else { OTHER };
        }
    });
    if let Some(index) = start {
        spread(mask.data_mut(), width, index);
    }
    if !hole {
        soften(&mut mask, picture, &wanted);
    }
    Some(mask)
}

struct Wanted {
    color: Color,
    hole: bool,
    farthest: f32,
}

impl Wanted {
    fn has(&self, pixel: PremultipliedColorU8) -> bool {
        if self.hole {
            return pixel.alpha() == 0;
        }
        pixel.alpha() > 0 && self.distance(pixel) <= self.farthest
    }

    /// Weighs the channels about as an eye does, and is quick enough for the picture of a large display.
    fn distance(&self, pixel: PremultipliedColorU8) -> f32 {
        let pixel = if pixel.is_opaque() {
            (pixel.red(), pixel.green(), pixel.blue())
        } else {
            let pixel = pixel.demultiply();
            (pixel.red(), pixel.green(), pixel.blue())
        };
        let apart = |one: u8, other: u8| f32::from(one) - f32::from(other);
        let (red, green, blue) = (
            apart(pixel.0, self.color.0),
            apart(pixel.1, self.color.1),
            apart(pixel.2, self.color.2),
        );
        let warm = (f32::from(pixel.0) + f32::from(self.color.0)) / 512.0;
        let sum = (2.0 + warm) * red * red + 4.0 * green * green + (3.0 - warm) * blue * blue;
        sum.sqrt()
    }
}

/// Marks everything as found that hangs together with this place, and takes the mark from the rest. Corners that only touch do not
/// count, or it would leak through a thin slanted line.
fn spread(mask: &mut [u8], width: usize, start: usize) {
    if mask[start] == SAME {
        let mut open = vec![start];
        while let Some(place) = open.pop() {
            if mask[place] != SAME {
                continue;
            }
            let row = place / width * width;
            let left = mask[row..place].iter().rposition(|cell| *cell != SAME);
            let left = row + left.map_or(0, |other| other + 1);
            let right = mask[place..row + width]
                .iter()
                .position(|cell| *cell != SAME);
            let right = place + right.unwrap_or(row + width - place);
            mask[left..right].fill(FOUND);
            for next in [row.checked_sub(width), Some(row + width)]
                .into_iter()
                .flatten()
            {
                if next >= mask.len() {
                    continue;
                }
                let begin = next + left - row;
                let cells = &mask[begin..next + right - row];
                let mut before = OTHER;
                for (number, cell) in cells.iter().enumerate() {
                    if *cell == SAME && before != SAME {
                        open.push(begin + number);
                    }
                    before = *cell;
                }
            }
        }
    }
    in_bands(mask, width, |_, rows| {
        rows.iter_mut()
            .filter(|cell| **cell == SAME)
            .for_each(|cell| *cell = OTHER);
    });
}

/// Letters and round forms have soft edges, and their pixels are half of one color and half of the other. They belong to both, by
/// how much of the color is in them.
fn soften(mask: &mut Mask, picture: &Pixmap, wanted: &Wanted) {
    let width = picture.width() as usize;
    let found = mask.data().to_vec();
    let pixels = picture.pixels();
    let near = |place: usize, reach: usize| {
        let (x, y) = (place % width, place / width);
        let rows = y.saturating_sub(reach)..=(y + reach).min(pixels.len() / width - 1);
        let columns = x.saturating_sub(reach)..(x + reach + 1).min(width);
        rows.flat_map(move |row| row * width + columns.start..row * width + columns.end)
    };
    let found = &found;
    in_bands(mask.data_mut(), width, |first, rows| {
        for (number, covered) in rows.iter_mut().enumerate() {
            let place = first * width + number;
            if *covered == FOUND || !touches(found, width, place) {
                continue;
            }
            let here = wanted.distance(pixels[place]);
            let others = near(place, 2).filter(|other| found[*other] != FOUND);
            let other = others
                .map(|other| wanted.distance(pixels[other]))
                .fold(here, f32::max);
            if other > 0.0 {
                *covered = ((1.0 - here / other) * 254.0) as u8;
            }
        }
    });
}

/// Whether what was found is beside this place, also at a corner.
fn touches(found: &[u8], width: usize, place: usize) -> bool {
    let column = place % width;
    let (from, to) = (column.saturating_sub(1), (column + 2).min(width));
    let row = place - column;
    let rows = [row.checked_sub(width), Some(row), Some(row + width)];
    let rows = rows.into_iter().flatten().filter(|row| *row < found.len());
    rows.into_iter()
        .any(|row| found[row + from..row + to].contains(&FOUND))
}
