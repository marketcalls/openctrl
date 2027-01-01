//! Makes things soft: shadows, and the blur that hides.
//!
//! What is very soft has no fine details, so it is counted on a coarser grid. That makes a large shadow as fast as a small one.

use super::layer::Region;
use tiny_skia::Pixmap;

/// Cells in rows, each with `N` numbers, and each for `step` x `step` pixels.
struct Grid<const N: usize> {
    cells: Vec<[f32; N]>,
    width: usize,
    height: usize,
    step: usize,
}

/// What lies beyond the border.
#[derive(Clone, Copy, PartialEq)]
enum Beyond {
    Nothing,
    /// The same as at the border.
    Same,
}

/// How much a shadow covers each pixel of `region`, from 0 to 1, given to `paint` row by row. `body` is what throws it, and it lies at
/// `at`. Nothing outside of `wide` counts.
pub fn shadow(
    body: &Pixmap,
    at: Region,
    wide: Region,
    region: Region,
    sigma: f32,
    mut paint: impl FnMut(usize, &[f32]),
) {
    let reach = (sigma * 3.0).ceil().max(0.0) as i32 + 1;
    let all = region.grown(reach);
    let mut grid = Grid::<1>::new(all, sigma);
    let shared = wide.shared(&at).shared(&all);
    let columns = body.width() as usize;
    for y in shared.top..shared.bottom {
        let start = (y - at.top) as usize * columns + (shared.left - at.left) as usize;
        let row = &body.pixels()[start..start + shared.width() as usize];
        let (cells, step) = grid.row_of((y - all.top) as usize);
        let first = (shared.left - all.left) as usize;
        // The first cell may begin before the body does.
        let (begin, rest) = row.split_at((step - first % step).min(row.len()));
        let parts = std::iter::once(begin).chain(rest.chunks(step));
        for (cell, pixels) in cells[first / step..].iter_mut().zip(parts) {
            let sum: u32 = pixels.iter().map(|pixel| u32::from(pixel.alpha())).sum();
            cell[0] += sum as f32 / 255.0;
        }
    }
    grid.even_out(all);
    grid.soften(sigma, Beyond::Nothing);
    let mut row = Vec::new();
    let first = reach as usize;
    for y in 0..region.height() as usize {
        grid.read(first + y, &mut row);
        paint(
            y,
            row[first..first + region.width() as usize].as_flattened(),
        );
    }
}

/// The same picture, so soft that nobody can read it any more.
pub fn picture(picture: &Pixmap, sigma: f32) -> Pixmap {
    let all = Region::new(picture.width(), picture.height());
    let columns = picture.width() as usize * 4;
    let mut grid = Grid::<4>::new(all, sigma);
    for (y, row) in picture.data().chunks_exact(columns).enumerate() {
        let (cells, step) = grid.row_of(y);
        for (cell, pixels) in cells.iter_mut().zip(row.as_chunks::<4>().0.chunks(step)) {
            for pixel in pixels {
                let pairs = cell.iter_mut().zip(pixel);
                pairs.for_each(|(value, byte)| *value += f32::from(*byte));
            }
        }
    }
    grid.even_out(all);
    grid.soften(sigma, Beyond::Same);
    let mut soft = picture.clone();
    let mut numbers = Vec::new();
    for (y, row) in soft.data_mut().chunks_exact_mut(columns).enumerate() {
        grid.read(y, &mut numbers);
        for (pixel, value) in row.as_chunks_mut::<4>().0.iter_mut().zip(&numbers) {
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

impl<const N: usize> Grid<N> {
    fn new(region: Region, sigma: f32) -> Grid<N> {
        let step = (sigma / 2.0).clamp(1.0, 16.0) as usize;
        let width = (region.width() as usize).div_ceil(step).max(1);
        let height = (region.height() as usize).div_ceil(step).max(1);
        Grid {
            cells: vec![[0.0; N]; width * height],
            width,
            height,
            step,
        }
    }

    /// The cells for this row of pixels, and how many pixels a cell is wide.
    fn row_of(&mut self, y: usize) -> (&mut [[f32; N]], usize) {
        let start = y / self.step * self.width;
        (&mut self.cells[start..start + self.width], self.step)
    }

    /// From sums to means. The cells at the right and at the bottom can have fewer pixels.
    fn even_out(&mut self, region: Region) {
        let size = |cell: usize, whole: u32| (whole as usize - cell * self.step).min(self.step);
        for (y, row) in self.cells.chunks_exact_mut(self.width).enumerate() {
            let high = size(y, region.height());
            for (x, cell) in row.iter_mut().enumerate() {
                let share = 1.0 / (size(x, region.width()) * high) as f32;
                cell.iter_mut().for_each(|value| *value *= share);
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
        let weight = 1.0 / (2 * radius + 1) as f32;
        // With what lies beyond, so that nobody has to ask for each cell whether it is there.
        let mut old = vec![[0.0; N]; self.width + 2 * radius + 1];
        for row in self.cells.chunks_exact_mut(self.width) {
            old[radius..radius + row.len()].copy_from_slice(row);
            if beyond == Beyond::Same {
                old[..radius].fill(row[0]);
                old[radius + row.len()..].fill(row[row.len() - 1]);
            }
            let mut sum = [0.0; N];
            old[..2 * radius + 1]
                .iter()
                .for_each(|cell| add(&mut sum, cell, 1.0));
            let (goes, comes) = (&old, &old[2 * radius + 1..]);
            for ((cell, goes), comes) in row.iter_mut().zip(goes).zip(comes) {
                *cell = mean(sum, weight);
                add(&mut sum, goes, -1.0);
                add(&mut sum, comes, 1.0);
            }
        }
    }

    fn along_columns(&mut self, radius: usize, beyond: Beyond) {
        let weight = 1.0 / (2 * radius + 1) as f32;
        let old = self.cells.clone();
        let mut sums = vec![[0.0f32; N]; self.width];
        let add_row = |sums: &mut [[f32; N]], y: isize, sign: f32| {
            let inside = (0..self.height as isize).contains(&y);
            if inside || beyond == Beyond::Same {
                let y = y.clamp(0, self.height as isize - 1) as usize;
                let row = &old[y * self.width..(y + 1) * self.width];
                let pairs = sums.iter_mut().zip(row);
                pairs.for_each(|(sum, cell)| add(sum, cell, sign));
            }
        };
        let radius = radius as isize;
        (-radius..=radius).for_each(|y| add_row(&mut sums, y, 1.0));
        for (y, row) in self.cells.chunks_exact_mut(self.width).enumerate() {
            let pairs = row.iter_mut().zip(&sums);
            pairs.for_each(|(cell, sum)| *cell = mean(*sum, weight));
            add_row(&mut sums, y as isize + radius + 1, 1.0);
            add_row(&mut sums, y as isize - radius, -1.0);
        }
    }

    /// A whole row of pixels, with what lies between the middles of the cells. It can become a little longer than the row is.
    fn read(&self, y: usize, pixels: &mut Vec<[f32; N]>) {
        let row = |cell: usize| {
            let cell = cell.min(self.height - 1);
            &self.cells[cell * self.width..(cell + 1) * self.width]
        };
        pixels.clear();
        if self.step == 1 {
            pixels.extend_from_slice(row(y));
            return;
        }
        // The middle of the first cell comes half a cell after its first pixel. Before it, and after the last middle, it goes on as
        // there.
        let (step, half) = (self.step, self.step / 2);
        let share = |pixel: usize| (pixel as f32 + 0.5 + half as f32) / step as f32 - 0.5;
        let (above, below, down) = if y < half {
            (row(0), row(0), 0.0)
        } else {
            let cell = (y - half) / step;
            (row(cell), row(cell + 1), share((y - half) % step))
        };
        let mixed = |cell: usize| {
            let cell = cell.min(self.width - 1);
            mix(&above[cell], &below[cell], down)
        };
        let mut left = mixed(0);
        // What is the same for many cells, such as nothing at all, is written at once.
        let mut same = half;
        for cell in 1..=self.width {
            let right = mixed(cell);
            if left == right {
                same += step;
                continue;
            }
            pixels.extend(std::iter::repeat_n(left, same));
            pixels.extend((0..step).map(|pixel| mix(&left, &right, share(pixel))));
            (left, same) = (right, 0);
        }
        pixels.extend(std::iter::repeat_n(left, same));
    }
}

fn add<const N: usize>(sum: &mut [f32; N], cell: &[f32; N], sign: f32) {
    for (sum, value) in sum.iter_mut().zip(cell) {
        *sum += sign * value;
    }
}

/// What is as good as nothing becomes nothing, which is faster to draw. It can come from rounding alone.
fn mean<const N: usize>(sum: [f32; N], weight: f32) -> [f32; N] {
    sum.map(|sum| {
        let mean = sum * weight;
        if mean < 0.0005 { 0.0 } else { mean }
    })
}

fn mix<const N: usize>(one: &[f32; N], other: &[f32; N], share: f32) -> [f32; N] {
    std::array::from_fn(|at| one[at] + (other[at] - one[at]) * share)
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

    fn covers(body: &Pixmap, at: Region, all: Region, sigma: f32) -> Vec<f32> {
        let mut cover = Vec::new();
        shadow(body, at, all, all, sigma, |_, row| {
            cover.extend_from_slice(row)
        });
        cover
    }

    #[test]
    fn a_shadow_lies_exactly_below_its_body() {
        let body = square(31, 0.0, 31.0);
        let all = Region::new(200, 190);
        for step in 0..30 {
            let sigma = step as f32 * 0.9;
            let at = Region::new(31, 31).moved(70 + step, 80);
            let cover = covers(&body, at, all, sigma);
            let (mut sum, mut x, mut y) = (0.0, 0.0, 0.0);
            for (place, cover) in cover.iter().enumerate() {
                sum += cover;
                x += cover * ((place % 200) as f32 + 0.5);
                y += cover * ((place / 200) as f32 + 0.5);
            }
            let (x, y) = (x / sum - at.left as f32, y / sum - at.top as f32);
            // What is very soft is counted in larger cells, and nobody can see where it is so exactly.
            let far = (x - 15.5).hypot(y - 15.5);
            assert!(far < 0.1 + sigma * 0.02, "{x}, {y} with {sigma}");
        }
    }

    #[test]
    fn a_shadow_is_as_dark_as_its_body_in_sum_and_gets_lighter_outwards() {
        let body = square(40, 0.0, 40.0);
        let at = Region::new(40, 40).moved(60, 60);
        let all = Region::new(160, 160);
        for sigma in [0.0, 0.7, 3.0, 9.0, 15.0] {
            let cover = covers(&body, at, all, sigma);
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
