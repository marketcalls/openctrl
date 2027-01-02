//! Softness: one value for each pixel, such as how bright it is or how much of it can be seen, mixed with what is around it.

use super::bands::in_bands;
use super::size::Beyond;
use tiny_skia::Pixmap;

/// A value of 255 is stored as so much, because rounding three times would leave steps in a soft shadow.
const FINE: u32 = 256;
/// How many lines are turned around at once. Otherwise each line goes through the whole memory.
const TILE: usize = 32;

/// One value for each pixel.
pub(crate) struct Plane {
    pub width: usize,
    pub height: usize,
    cells: Vec<u16>,
}

impl Plane {
    /// How much of each pixel can be seen.
    #[cfg(test)]
    pub(crate) fn of_alpha(picture: &Pixmap) -> Plane {
        Plane::of(picture, |pixel| pixel[3])
    }

    /// The same with room around it: the picture begins at this place. What goes beyond the room is left out.
    pub(crate) fn placed(picture: &Pixmap, size: (u32, u32), at: (usize, usize)) -> Plane {
        let (width, height) = (size.0 as usize, size.1 as usize);
        let (old_width, old) = (picture.width() as usize, picture.pixels());
        let mut cells = vec![0; width * height];
        in_bands(&mut cells, width.max(1), |first, rows| {
            for (number, row) in rows.chunks_exact_mut(width.max(1)).enumerate() {
                let Some(line) = (first + number).checked_sub(at.1) else {
                    continue;
                };
                let Some(old) = old.chunks_exact(old_width).nth(line) else {
                    break;
                };
                for (cell, pixel) in row.iter_mut().skip(at.0).zip(old) {
                    *cell = u16::from(pixel.alpha()) * FINE as u16;
                }
            }
        });
        Plane {
            width,
            height,
            cells,
        }
    }

    pub(crate) fn of(picture: &Pixmap, value: impl Fn(&[u8; 4]) -> u8 + Sync) -> Plane {
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let pixels = picture.data().as_chunks::<4>().0;
        let mut cells = vec![0; width * height];
        in_bands(&mut cells, width, |first, rows| {
            for (cell, pixel) in rows.iter_mut().zip(&pixels[first * width..]) {
                *cell = u16::from(value(pixel)) * FINE as u16;
            }
        });
        Plane {
            width,
            height,
            cells,
        }
    }

    /// From 0 to 255.
    pub(crate) fn at(&self, place: usize) -> f32 {
        f32::from(self.cells[place]) / FINE as f32
    }

    /// `soft` is how far two thirds of the softness reach, in pixels.
    pub(crate) fn blurred(self, soft: f32, beyond: Beyond) -> Plane {
        if soft.is_nan() || soft <= 0.0 {
            return self;
        }
        // Three even windows, one after the other, look like a bell. This is the reach of each.
        let reach = (((4.0 * soft * soft + 1.0).sqrt() - 1.0) / 2.0).min(4_000.0);
        let once = self.rows_blurred(reach, beyond).turned_over();
        once.rows_blurred(reach, beyond).turned_over()
    }

    fn rows_blurred(mut self, reach: f32, beyond: Beyond) -> Plane {
        let whole = reach.floor() as usize + 1;
        let width = self.width;
        in_bands(&mut self.cells, width, |_, rows| {
            let mut line = vec![0; width + 6 * whole];
            for row in rows.chunks_exact_mut(width) {
                let (first, last) = match beyond {
                    Beyond::IsEmpty => (0, 0),
                    Beyond::IsLikeTheEdge => (row[0], row[width - 1]),
                };
                line[..3 * whole].fill(first);
                line[3 * whole..][..width].copy_from_slice(row);
                line[3 * whole + width..].fill(last);
                for round in 1..=3 {
                    window(&mut line[..width + (8 - 2 * round) * whole], reach);
                }
                row.copy_from_slice(&line[..width]);
            }
        });
        self
    }

    /// Rows become columns.
    fn turned_over(self) -> Plane {
        let (width, height) = (self.width, self.height);
        let mut cells = vec![0; self.cells.len()];
        in_bands(&mut cells, height, |first, rows| {
            for (number, tile) in rows.chunks_mut(TILE * height).enumerate() {
                let left = first + number * TILE;
                for (y, old) in self.cells.chunks_exact(width).enumerate() {
                    for (line, cell) in tile.chunks_exact_mut(height).zip(&old[left..]) {
                        line[y] = *cell;
                    }
                }
            }
        });
        Plane {
            width: height,
            height: width,
            cells,
        }
    }
}

/// Every cell becomes the mean of its window, and moves to the place where the window began. So nothing has to be copied. The last
/// cells of the line have no window any more.
fn window(line: &mut [u16], reach: f32) {
    let whole = reach.floor() as usize + 1;
    // The cells at both ends of the window count only in part, so any softness is possible.
    let part = reach - reach.floor();
    let share = 1.0 / (2.0 * reach + 1.0);
    let mut sum: u32 = line[1..2 * whole].iter().map(|cell| u32::from(*cell)).sum();
    for place in 0..line.len() - 2 * whole {
        let (first, last) = (line[place], line[place + 2 * whole]);
        let ends = f32::from(first) + f32::from(last);
        let mean = (sum as f32 + part * ends) * share + 0.5;
        sum = sum + u32::from(last) - u32::from(line[place + 1]);
        line[place] = mean as u16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dot(width: u32, height: u32) -> Plane {
        let mut picture = Pixmap::new(width, height).unwrap();
        let middle = (height / 2 * width + width / 2) as usize;
        picture.data_mut()[middle * 4 + 3] = 255;
        Plane::of_alpha(&picture)
    }

    #[test]
    fn softness_spreads_evenly_and_loses_nothing() {
        for soft in [0.3, 1.0, 2.5, 6.0] {
            let plane = dot(81, 61).blurred(soft, Beyond::IsEmpty);
            let at = |x: usize, y: usize| plane.at(y * 81 + x);
            let sum: f32 = (0..81 * 61).map(|place| plane.at(place)).sum();
            assert!((sum - 255.0).abs() < 12.0, "{soft}: {sum}");
            assert!((at(38, 30) - at(42, 30)).abs() < 0.02);
            assert!((at(40, 28) - at(42, 30)).abs() < 0.02);
            assert!(at(40, 30) > at(42, 30));
        }
    }

    #[test]
    fn a_plain_picture_stays_as_it_is() {
        let mut picture = Pixmap::new(30, 20).unwrap();
        picture.data_mut().fill(200);
        for (soft, beyond) in [(3.0, true), (900.0, true), (0.0, false), (f32::NAN, false)] {
            let beyond = if beyond {
                Beyond::IsLikeTheEdge
            } else {
                Beyond::IsEmpty
            };
            let plane = Plane::of_alpha(&picture).blurred(soft, beyond);
            assert!((0..600).all(|place| (plane.at(place) - 200.0).abs() < 0.1));
        }
        // With nothing around it, the edge becomes soft.
        let plane = Plane::of_alpha(&picture).blurred(3.0, Beyond::IsEmpty);
        assert!(plane.at(0) < 80.0 && plane.at(10 * 30 + 15) > 180.0);
    }
}
