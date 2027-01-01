//! Another size, without noise when it gets much smaller and without steps when it gets bigger.

use super::bands::in_bands;
use super::new_picture;
use tiny_skia::Pixmap;

/// So many pixels wide and high. Nothing if no picture can be like that.
pub fn resized(picture: &Pixmap, width: u32, height: u32) -> Option<Pixmap> {
    if (width, height) == (picture.width(), picture.height()) {
        return Some(picture.clone());
    }
    let mut new = new_picture(width, height)?;
    let across = Taps::for_size(picture.width() as usize, width as usize);
    let down = Taps::for_size(picture.height() as usize, height as usize);
    let (old_row, row) = (picture.width() as usize * 4, width as usize * 4);
    in_bands(new.data_mut(), row, |first, rows| {
        let mut sum = vec![0.0; old_row];
        for (number, line) in rows.chunks_exact_mut(row).enumerate() {
            down.add_rows(first + number, picture.data(), old_row, &mut sum);
            for (x, pixel) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                *pixel = bytes(across.add_pixels(x, &sum));
            }
        }
    });
    Some(new)
}

/// How much a pixel counts that lies so far from the place that is asked for. It keeps letters sharp.
pub(crate) fn weight(away: f32) -> f32 {
    let away = away.abs();
    if away < 1.0 {
        (1.5 * away - 2.5) * away * away + 1.0
    } else if away < 2.0 {
        ((2.5 - 0.5 * away) * away - 4.0) * away + 2.0
    } else {
        0.0
    }
}

/// The color of a pixel out of what was added up. Sharp edges overshoot a little, and no color may be stronger than what can be
/// seen of it.
pub(crate) fn bytes([red, green, blue, alpha]: [f32; 4]) -> [u8; 4] {
    let alpha = (alpha + 0.5).clamp(0.0, 255.0).floor();
    let color = |sum: f32| (sum + 0.5).clamp(0.0, alpha) as u8;
    [color(red), color(green), color(blue), alpha as u8]
}

/// Which old pixels of a line go into each new one, and how much of them.
pub(crate) struct Taps {
    /// For each new pixel the first old one, and where its weights begin and end.
    from: Vec<(usize, usize, usize)>,
    weights: Vec<f32>,
}

impl Taps {
    pub(crate) fn for_size(old: usize, new: usize) -> Taps {
        let step = old as f64 / new as f64;
        let mut taps = Taps::with_room(new);
        for place in 0..new {
            let center = (place as f64 + 0.5) * step - 0.5;
            taps.add(old, center as f32, step as f32, Beyond::IsLikeTheEdge);
        }
        taps
    }

    pub(crate) fn with_room(new: usize) -> Taps {
        Taps {
            from: Vec::with_capacity(new),
            weights: Vec::new(),
        }
    }

    /// The next new pixel: what lies around `center`, with `step` old pixels for each new one.
    pub(crate) fn add(&mut self, old: usize, center: f32, step: f32, beyond: Beyond) {
        let wide = step.max(1.0);
        let center = match beyond {
            Beyond::IsLikeTheEdge => center.clamp(0.0, old as f32 - 1.0),
            Beyond::IsEmpty => center,
        };
        let first = (center - 2.0 * wide).ceil();
        let last = (center + 2.0 * wide).floor();
        let begin = self.weights.len();
        let (mut seen, mut all) = (0.0, 0.0);
        let mut start = None;
        for place in first as i64..=last as i64 {
            let weight = weight((place as f32 - center) / wide);
            all += weight;
            if (0..old as i64).contains(&place) {
                start.get_or_insert(place as usize);
                seen += weight;
                self.weights.push(weight);
            }
        }
        let sum: f32 = match beyond {
            Beyond::IsLikeTheEdge => seen,
            Beyond::IsEmpty => all,
        };
        let part = if sum.abs() > f32::EPSILON {
            1.0 / sum
        } else {
            0.0
        };
        self.weights[begin..]
            .iter_mut()
            .for_each(|weight| *weight *= part);
        self.from
            .push((start.unwrap_or(0), begin, self.weights.len()));
    }

    /// Adds up the rows for the new row `number`. `sum` gets one value for each of the bytes.
    pub(crate) fn add_rows(&self, number: usize, old: &[u8], row: usize, sum: &mut [f32]) {
        sum.fill(0.0);
        let (first, begin, end) = self.from[number];
        let rows = old[first * row..].chunks_exact(row);
        for (weight, cells) in self.weights[begin..end].iter().zip(rows) {
            for (sum, cell) in sum.iter_mut().zip(cells) {
                *sum += weight * f32::from(*cell);
            }
        }
    }

    /// The same for the new pixel `number` of a row.
    pub(crate) fn add_pixels(&self, number: usize, row: &[f32]) -> [f32; 4] {
        let (first, begin, end) = self.from[number];
        let mut sum = [0.0; 4];
        let pixels = row.as_chunks::<4>().0[first..].iter();
        for (weight, pixel) in self.weights[begin..end].iter().zip(pixels) {
            for (sum, cell) in sum.iter_mut().zip(pixel) {
                *sum += weight * cell;
            }
        }
        sum
    }
}

/// What counts for the places outside of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Beyond {
    /// So that the edge of the new picture is not half seen through.
    IsLikeTheEdge,
    /// So that the edge is smooth, where it does not run along the pixels.
    IsEmpty,
}
