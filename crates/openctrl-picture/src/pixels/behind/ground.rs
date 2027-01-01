//! What the ground around a hole looks like: a color that changes evenly in one direction. What does not fit to it, such as a
//! letter that the hole touches, does not count, or it would smear into the hole.

use super::RING;

/// How far a pixel may be from the even ground and still belong to it. Photos and pressed pictures have that much noise.
const NEAR: f32 = 12.0;
/// At least this part of the ring has to fit. Otherwise the ground is not even, and the whole ring counts.
const ENOUGH: f32 = 0.5;
/// So many pixels say as much as all of them.
const MOST_SAMPLES: usize = 3_000;
const TRIES: usize = 80;

pub(super) struct Ground {
    even: Even,
    /// The pixels of the ring that count, and how far each is from the even ground.
    pub known: Vec<(usize, [f32; 4])>,
}

/// A color at a place: the first number, and how much more it is for each pixel to the right and down.
type Even = [[f32; 3]; 4];

struct Sample {
    x: f32,
    y: f32,
    color: [f32; 4],
}

impl Ground {
    /// Nothing if there is nothing around the hole.
    pub(super) fn of(
        away: &[u8],
        width: usize,
        color: impl Fn(usize) -> [f32; 4],
    ) -> Option<Ground> {
        let ring = |place: &usize| (1..=RING as u8).contains(&away[*place]);
        let ring: Vec<usize> = (0..away.len()).filter(ring).collect();
        let sample = |place: &usize| Sample {
            x: (place % width) as f32,
            y: (place / width) as f32,
            color: color(*place),
        };
        let every = ring.len().div_ceil(MOST_SAMPLES).max(1);
        let samples: Vec<Sample> = ring.iter().step_by(every).map(sample).collect();
        let even = find_even(&samples)?;
        let fits = |sample: &&Sample| distance(&even, sample) <= NEAR;
        let fitting: Vec<&Sample> = samples.iter().filter(fits).collect();
        let is_even = fitting.len() as f32 >= samples.len() as f32 * ENOUGH;
        let even = if is_even {
            best_through(&fitting).unwrap_or(even)
        } else {
            mean(&samples)
        };
        let known = ring.iter().filter_map(|place| {
            let sample = sample(place);
            // On an uneven ground the pixel right beside the hole may hold a part of what was there.
            let counts = match is_even {
                true => distance(&even, &sample) <= NEAR,
                false => away[*place] > 1 || ring.len() < 8,
            };
            let plain = at(&even, sample.x, sample.y);
            let rest = [0, 1, 2, 3].map(|channel| sample.color[channel] - plain[channel]);
            counts.then_some((*place, rest))
        });
        let known: Vec<_> = known.collect();
        (!known.is_empty()).then_some(Ground { even, known })
    }

    /// The even ground at a place.
    pub(super) fn plain(&self, x: usize, y: usize) -> [f32; 4] {
        at(&self.even, x as f32, y as f32)
    }
}

fn at(even: &Even, x: f32, y: f32) -> [f32; 4] {
    even.map(|[first, across, down]| first + across * x + down * y)
}

fn distance(even: &Even, sample: &Sample) -> f32 {
    let plain = at(even, sample.x, sample.y).into_iter();
    let apart = plain
        .zip(sample.color)
        .map(|(plain, is)| (plain - is).abs());
    apart.fold(0.0, f32::max)
}

fn mean(samples: &[Sample]) -> Even {
    [0, 1, 2, 3].map(|channel| {
        let sum: f32 = samples.iter().map(|sample| sample.color[channel]).sum();
        [sum / samples.len().max(1) as f32, 0.0, 0.0]
    })
}

/// Tries the ground through three pixels again and again, and takes the one that most of the others fit to. So it also finds the
/// ground if many pixels belong to something else.
fn find_even(samples: &[Sample]) -> Option<Even> {
    let mut best = (0, None);
    let mut number: usize = 7;
    let mut next = || {
        number = (number * 7_621 + 1) % 32_768;
        &samples[number % samples.len()]
    };
    if samples.is_empty() {
        return None;
    }
    for try_number in 0..TRIES {
        let three = [next(), next(), next()];
        // A plain color is the most likely one, and needs only one pixel.
        let even = if try_number % 2 == 0 {
            Some(three[0].color.map(|color| [color, 0.0, 0.0]))
        } else {
            best_through(&three).filter(is_soft)
        };
        let Some(even) = even else { continue };
        let fits = samples
            .iter()
            .filter(|sample| distance(&even, sample) <= NEAR)
            .count();
        if fits > best.0 {
            best = (fits, Some(even));
        }
    }
    best.1
}

/// Three pixels of a letter can lie on a very steep ground. That is no ground.
fn is_soft(even: &Even) -> bool {
    even.iter()
        .all(|[_, across, down]| across.hypot(*down) < 4.0)
}

/// The ground with the smallest mistakes. Nothing if all pixels lie in one line.
fn best_through(samples: &[&Sample]) -> Option<Even> {
    let count = samples.len() as f64;
    let mean = |value: &dyn Fn(&Sample) -> f32| {
        samples
            .iter()
            .map(|sample| f64::from(value(sample)))
            .sum::<f64>()
            / count
    };
    let (middle_x, middle_y) = (mean(&|sample| sample.x), mean(&|sample| sample.y));
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for sample in samples {
        let (x, y) = (
            f64::from(sample.x) - middle_x,
            f64::from(sample.y) - middle_y,
        );
        (xx, xy, yy) = (xx + x * x, xy + x * y, yy + y * y);
    }
    let size = xx * yy - xy * xy;
    if size.is_nan() || size < 1e-3 * (xx + yy).powi(2).max(1e-3) {
        return None;
    }
    Some([0, 1, 2, 3].map(|channel| {
        let middle = mean(&|sample| sample.color[channel]);
        let (mut to_x, mut to_y) = (0.0, 0.0);
        for sample in samples {
            let more = f64::from(sample.color[channel]) - middle;
            to_x += (f64::from(sample.x) - middle_x) * more;
            to_y += (f64::from(sample.y) - middle_y) * more;
        }
        let across = (to_x * yy - to_y * xy) / size;
        let down = (to_y * xx - to_x * xy) / size;
        let first = middle - across * middle_x - down * middle_y;
        [first as f32, across as f32, down as f32]
    }))
}
