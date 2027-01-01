//! Makes things soft: shadows, and the blur that hides.
//!
//! What is very soft has no fine details, so it is counted on a coarser grid. That makes a large shadow as fast as a small one.

use super::layer::Region;
use tiny_skia::Pixmap;

/// Numbers in rows, `channels` of them for each cell, and a cell for `step` x `step` pixels.
struct Grid {
    values: Vec<f32>,
    width: usize,
    height: usize,
    channels: usize,
    step: usize,
}

/// What lies beyond the border.
#[derive(Clone, Copy, PartialEq)]
enum Beyond {
    Nothing,
    /// The same as at the border.
    Same,
}

/// How much a shadow covers each pixel of `region`, from 0 to 1. `body` is what throws it, and it lies at `at`. Nothing outside of
/// `wide` counts.
pub fn shadow(body: &Pixmap, at: Region, wide: Region, region: Region, sigma: f32) -> Vec<f32> {
    let reach = (sigma * 3.0).ceil().max(0.0) as i32 + 1;
    let all = region.grown(reach);
    let mut grid = Grid::new(all, 1, sigma);
    let shared = wide.shared(&at).shared(&all);
    let columns = body.width() as usize;
    for y in shared.top..shared.bottom {
        let start = (y - at.top) as usize * columns + (shared.left - at.left) as usize;
        let row = &body.pixels()[start..start + shared.width() as usize];
        let cells = grid.row_of((y - all.top) as usize);
        let first = (shared.left - all.left) as usize;
        for (x, pixel) in row.iter().enumerate() {
            cells.0[(first + x) / cells.1] += f32::from(pixel.alpha()) / 255.0;
        }
    }
    grid.even_out(all);
    grid.soften(sigma, Beyond::Nothing);
    let mut cover = vec![0.0; region.width() as usize * region.height() as usize];
    let rows = cover.chunks_exact_mut(region.width().max(1) as usize);
    for (row, y) in rows.zip(reach as usize..) {
        grid.read(y, reach as usize, row);
    }
    cover
}

/// The same picture, so soft that nobody can read it any more.
pub fn picture(picture: &Pixmap, sigma: f32) -> Pixmap {
    let all = Region::new(picture.width(), picture.height());
    let columns = picture.width() as usize * 4;
    let mut grid = Grid::new(all, 4, sigma);
    for (y, row) in picture.data().chunks_exact(columns).enumerate() {
        let (cells, step) = grid.row_of(y);
        for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
            let cell = x / step * 4;
            for (value, byte) in cells[cell..cell + 4].iter_mut().zip(pixel) {
                *value += f32::from(*byte);
            }
        }
    }
    grid.even_out(all);
    grid.soften(sigma, Beyond::Same);
    let mut soft = picture.clone();
    let mut numbers = vec![0.0; columns];
    for (y, row) in soft.data_mut().chunks_exact_mut(columns).enumerate() {
        grid.read(y, 0, &mut numbers);
        for (pixel, value) in row
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(numbers.as_chunks::<4>().0)
        {
            // No color may be larger than what it covers, also after rounding.
            let alpha = (value[3] + 0.5).clamp(0.0, 255.0) as u8;
            for channel in 0..3 {
                pixel[channel] = ((value[channel] + 0.5).clamp(0.0, 255.0) as u8).min(alpha);
            }
            pixel[3] = alpha;
        }
    }
    soft
}

impl Grid {
    fn new(region: Region, channels: usize, sigma: f32) -> Grid {
        let step = (sigma / 2.0).clamp(1.0, 16.0) as usize;
        let width = (region.width() as usize).div_ceil(step).max(1);
        let height = (region.height() as usize).div_ceil(step).max(1);
        Grid {
            values: vec![0.0; width * height * channels],
            width,
            height,
            channels,
            step,
        }
    }

    /// The cells for this row of pixels, and how many pixels a cell is wide.
    fn row_of(&mut self, y: usize) -> (&mut [f32], usize) {
        let count = self.width * self.channels;
        let start = y / self.step * count;
        (&mut self.values[start..start + count], self.step)
    }

    /// From sums to means. The cells at the right and at the bottom can have fewer pixels.
    fn even_out(&mut self, region: Region) {
        let size = |cell: usize, whole: u32| (whole as usize - cell * self.step).min(self.step);
        let count = self.width * self.channels;
        for (y, row) in self.values.chunks_exact_mut(count).enumerate() {
            for (x, cell) in row.chunks_exact_mut(self.channels).enumerate() {
                let pixels = size(x, region.width()) * size(y, region.height());
                cell.iter_mut().for_each(|value| *value /= pixels as f32);
            }
        }
    }

    /// Three means over a window one after the other come very close to the real thing.
    fn soften(&mut self, sigma: f32, beyond: Beyond) {
        // Counting in cells and reading between them has already made it a little softer.
        let step = self.step as f32;
        let cells = if self.step == 1 {
            0.0
        } else {
            step * step / 4.0
        };
        let sigma = (sigma * sigma - cells).max(0.0).sqrt() / step;
        for window in windows(sigma) {
            if window > 1 {
                self.along_rows(window / 2, beyond);
                self.along_columns(window / 2, beyond);
            }
        }
    }

    fn along_rows(&mut self, radius: usize, beyond: Beyond) {
        let (channels, width) = (self.channels, self.width);
        let weight = 1.0 / (2 * radius + 1) as f32;
        let mut old = vec![0.0; width * channels];
        for row in self.values.chunks_exact_mut(width * channels) {
            old.copy_from_slice(row);
            for channel in 0..channels {
                let at = |x: isize| value(&old, x, width, beyond, |x| x * channels + channel);
                let mut sum: f32 = (-(radius as isize)..=radius as isize).map(at).sum();
                for x in 0..width {
                    row[x * channels + channel] = (sum * weight).max(0.0);
                    let x = x as isize;
                    sum += at(x + radius as isize + 1) - at(x - radius as isize);
                }
            }
        }
    }

    fn along_columns(&mut self, radius: usize, beyond: Beyond) {
        let count = self.width * self.channels;
        let weight = 1.0 / (2 * radius + 1) as f32;
        let old = self.values.clone();
        let mut sums = vec![0.0f32; count];
        let add = |sums: &mut [f32], y: isize, sign: f32| {
            let inside = (0..self.height as isize).contains(&y);
            if inside || beyond == Beyond::Same {
                let y = y.clamp(0, self.height as isize - 1) as usize;
                let row = &old[y * count..(y + 1) * count];
                let pairs = sums.iter_mut().zip(row);
                pairs.for_each(|(sum, value)| *sum += sign * value);
            }
        };
        let radius = radius as isize;
        (-radius..=radius).for_each(|y| add(&mut sums, y, 1.0));
        for (y, row) in self.values.chunks_exact_mut(count).enumerate() {
            let pairs = row.iter_mut().zip(&sums);
            pairs.for_each(|(value, sum)| *value = (sum * weight).max(0.0));
            add(&mut sums, y as isize + radius + 1, 1.0);
            add(&mut sums, y as isize - radius, -1.0);
        }
    }

    /// A row of pixels from `first` on, with what lies between the middles of the cells.
    fn read(&self, y: usize, first: usize, row: &mut [f32]) {
        let between = |pixel: usize, cells: usize| {
            let place = (pixel as f32 + 0.5) / self.step as f32 - 0.5;
            let place = place.clamp(0.0, (cells - 1) as f32);
            let cell = place as usize;
            (cell, (cell + 1).min(cells - 1), place - cell as f32)
        };
        let count = self.width * self.channels;
        let (upper, lower, down) = between(y, self.height);
        let (upper, lower) = (
            &self.values[upper * count..(upper + 1) * count],
            &self.values[lower * count..(lower + 1) * count],
        );
        if self.step == 1 {
            let start = first * self.channels;
            row.copy_from_slice(&upper[start..start + row.len()]);
            return;
        }
        for (x, pixel) in row.chunks_exact_mut(self.channels).enumerate() {
            let (left, right, along) = between(first + x, self.width);
            for (channel, value) in pixel.iter_mut().enumerate() {
                let (left, right) = (
                    left * self.channels + channel,
                    right * self.channels + channel,
                );
                let above = upper[left] + (upper[right] - upper[left]) * along;
                let below = lower[left] + (lower[right] - lower[left]) * along;
                *value = above + (below - above) * down;
            }
        }
    }
}

fn value(
    row: &[f32],
    x: isize,
    width: usize,
    beyond: Beyond,
    place: impl Fn(usize) -> usize,
) -> f32 {
    if (0..width as isize).contains(&x) {
        row[place(x as usize)]
    } else if beyond == Beyond::Same {
        row[place(x.clamp(0, width as isize - 1) as usize)]
    } else {
        0.0
    }
}

/// Three uneven window sizes that together are as soft as `sigma`.
fn windows(sigma: f32) -> [usize; 3] {
    let count = 3.0;
    let ideal = (12.0 * sigma * sigma / count + 1.0).sqrt();
    let mut small = ideal.floor() as usize;
    if small.is_multiple_of(2) {
        small = small.saturating_sub(1);
    }
    let small = small.max(1);
    let size = small as f32;
    let of_small = (12.0 * sigma * sigma - count * size * size - 4.0 * count * size - 3.0 * count)
        / (-4.0 * size - 4.0);
    let of_small = of_small.round() as usize;
    [0, 1, 2].map(|at| if at < of_small { small } else { small + 2 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{Color, Paint, Rect, Transform};

    fn square(size: u32, from: f32, side: f32) -> Pixmap {
        let mut picture = Pixmap::new(size, size).expect("a picture with pixels");
        let rect = Rect::from_xywh(from, from, side, side).expect("a square");
        let mut paint = Paint::default();
        paint.set_color(Color::BLACK);
        picture.fill_rect(rect, &paint, Transform::identity(), None);
        picture
    }

    #[test]
    fn a_shadow_is_as_dark_as_its_body_in_sum_and_gets_lighter_outwards() {
        let body = square(40, 0.0, 40.0);
        let at = Region::new(40, 40).moved(60, 60);
        let all = Region::new(160, 160);
        for sigma in [0.0, 0.7, 3.0, 9.0, 15.0] {
            let cover = shadow(&body, at, all, all, sigma);
            let sum: f32 = cover.iter().sum();
            assert!((sum - 1600.0).abs() < 30.0, "{sum} with {sigma}");
            let row = &cover[80 * 160..81 * 160];
            let middle = row[80];
            assert!(row[10] <= row[50] && row[50] <= middle, "{sigma}");
            assert!((row[55] - row[160 - 56]).abs() < 0.03, "{sigma}");
        }
    }

    #[test]
    fn a_soft_picture_of_one_color_stays_as_it_is() {
        let mut picture = Pixmap::new(37, 11).expect("a picture with pixels");
        picture.fill(Color::from_rgba8(200, 30, 90, 255));
        for sigma in [1.0, 4.0, 40.0] {
            let soft = super::picture(&picture, sigma);
            let same = |(one, other): (&u8, &u8)| one.abs_diff(*other) <= 1;
            assert!(picture.data().iter().zip(soft.data()).all(same), "{sigma}");
        }
    }
}
