//! Lets the colors around a hole flow into it, as evenly as a sheet of rubber that is held at its edge. First in a tiny picture,
//! where that takes a few steps, and then finer and finer.

use super::ground::Ground;
use crate::pixels::bands::in_bands;

/// So often the finer picture is evened out. More of it changes nothing that can be seen.
const ROUNDS: usize = 4;

/// The picture in one size. What is known has the weight 1, and what nobody knows yet has none.
struct Level {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
}

#[derive(Clone, Copy, Default)]
struct Cell {
    color: [f32; 4],
    weight: f32,
}

/// How far each place is from the even ground.
pub(super) fn spread(ground: &Ground, width: usize, height: usize) -> Vec<[f32; 4]> {
    let mut first = Level {
        width,
        height,
        cells: vec![Cell::default(); width * height],
    };
    for (place, color) in &ground.known {
        first.cells[*place] = Cell {
            color: *color,
            weight: 1.0,
        };
    }
    let mut levels = vec![first];
    while let Some(last) = levels.last()
        && last.width.max(last.height) > 1
    {
        let smaller = last.smaller();
        levels.push(smaller);
    }
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut before = (1, 1);
    for level in levels.iter().rev() {
        colors = level.finer(&colors, before);
        for _ in 0..ROUNDS {
            colors = level.evened(&colors);
        }
        before = (level.width, level.height);
    }
    colors
}

impl Level {
    fn smaller(&self) -> Level {
        let (width, height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        let mut cells = vec![Cell::default(); width * height];
        in_bands(&mut cells, width, |first, rows| {
            for (number, cell) in rows.iter_mut().enumerate() {
                let (x, y) = (number % width * 2, (first + number / width) * 2);
                let mut sum = [0.0; 4];
                let mut weight = 0.0;
                for (x, y) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
                    if x >= self.width || y >= self.height {
                        continue;
                    }
                    let old = &self.cells[y * self.width + x];
                    weight += old.weight;
                    sum.iter_mut()
                        .zip(old.color)
                        .for_each(|(sum, c)| *sum += c * old.weight);
                }
                if weight > 0.0 {
                    *cell = Cell {
                        color: sum.map(|sum| sum / weight),
                        weight: weight.min(1.0),
                    };
                }
            }
        });
        Level {
            width,
            height,
            cells,
        }
    }

    /// Takes over what the smaller picture knows, where nothing is known here.
    fn finer(&self, small: &[[f32; 4]], (width, height): (usize, usize)) -> Vec<[f32; 4]> {
        let mut colors = vec![[0.0; 4]; self.cells.len()];
        in_bands(&mut colors, self.width, |first, rows| {
            for (number, color) in rows.iter_mut().enumerate() {
                let cell = &self.cells[first * self.width + number];
                if cell.weight >= 1.0 || small.is_empty() {
                    *color = cell.color;
                    continue;
                }
                let (x, y) = (number % self.width, first + number / self.width);
                let (left, right, part_x) = between(x, width);
                let (top, bottom, part_y) = between(y, height);
                let row = |row: usize| {
                    let (one, other) = (&small[row * width + left], &small[row * width + right]);
                    mixed(one, other, part_x)
                };
                let guess = mixed(&row(top), &row(bottom), part_y);
                *color = mixed(&guess, &cell.color, cell.weight);
            }
        });
        colors
    }

    /// Every place that is not known becomes the mean of its neighbors.
    fn evened(&self, colors: &[[f32; 4]]) -> Vec<[f32; 4]> {
        let mut new = vec![[0.0; 4]; colors.len()];
        let (width, last) = (self.width, self.width - 1);
        in_bands(&mut new, width, |first, rows| {
            for (number, color) in rows.iter_mut().enumerate() {
                let place = first * width + number;
                let cell = &self.cells[place];
                if cell.weight >= 1.0 {
                    *color = cell.color;
                    continue;
                }
                let x = number % width;
                let above = if place >= width { place - width } else { place };
                let below = if place + width < colors.len() {
                    place + width
                } else {
                    place
                };
                let left = if x > 0 { place - 1 } else { place };
                let right = if x < last { place + 1 } else { place };
                let around = [
                    &colors[above],
                    &colors[below],
                    &colors[left],
                    &colors[right],
                ];
                let mean = [0, 1, 2, 3]
                    .map(|channel| around.iter().map(|color| color[channel]).sum::<f32>() / 4.0);
                *color = mixed(&mean, &cell.color, cell.weight);
            }
        });
        new
    }
}

/// The two places of the smaller picture around one of this, and how near the second one is.
fn between(place: usize, small: usize) -> (usize, usize, f32) {
    let center = (place as f32 + 0.5) / 2.0 - 0.5;
    let left = center.floor().max(0.0);
    let first = (left as usize).min(small - 1);
    (
        first,
        (first + 1).min(small - 1),
        (center - left).clamp(0.0, 1.0),
    )
}

fn mixed(one: &[f32; 4], other: &[f32; 4], part: f32) -> [f32; 4] {
    [0, 1, 2, 3].map(|channel| one[channel] + (other[channel] - one[channel]) * part)
}
