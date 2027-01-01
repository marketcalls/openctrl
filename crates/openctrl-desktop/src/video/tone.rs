//! A made-up sound for tests. One tone is found again in whatever became of it.

use super::{RATE, Sound};
use std::f64::consts::TAU;
use std::time::Duration;

pub(crate) fn tone(hertz: f64, channels: u16, from: Duration, length: Duration) -> Sound {
    let rate = f64::from(RATE);
    let first = (from.as_secs_f64() * rate).round() as u64;
    let count = (length.as_secs_f64() * rate).round() as u64;
    let sample = |at: u64| ((at as f64 * hertz / rate).fract() * TAU).sin() as f32 * 0.5;
    let all = (first..first + count).flat_map(|at| vec![sample(at); usize::from(channels)]);
    Sound {
        time: from,
        samples: all.collect(),
    }
}
