//! A video that is made up: a picture that moves everywhere, its own number, and a tone with a beep in every second.

use openctrl_desktop::video::{Format, Pace, Picture, RATE, Sound, Trouble, Writer};
use std::f32::consts::TAU;
use std::path::Path;
use std::time::Duration;

const SIZE: (usize, usize) = (1_920, 1_080);
const PICTURES_A_SECOND: u32 = 30;

pub fn make(file: &Path, length: Duration) -> Result<(), Trouble> {
    let writer = Writer::new(
        file,
        &Format {
            width: SIZE.0 as u32,
            height: SIZE.1 as u32,
            rate: PICTURES_A_SECOND,
            sounds: vec![2],
            pace: Pace::Patient,
        },
    )?;
    let ground = ground();
    for index in 0..length.as_secs() as u32 * PICTURES_A_SECOND {
        let time = Duration::from_secs(1) * index / PICTURES_A_SECOND;
        writer.picture(Picture {
            time,
            width: SIZE.0 as u32,
            height: SIZE.1 as u32,
            pixels: picture(&ground, index),
        })?;
        writer.sound(0, &sound(time, index))?;
    }
    writer.finish(length)
}

/// Soft colors, twice as wide as the picture, so that it can wander.
fn ground() -> Vec<u8> {
    let (width, height) = (SIZE.0 * 2, SIZE.1);
    let wave = |at: usize, length: f32| (at as f32 * TAU / length).sin() * 50.0 + 128.0;
    let mut all = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let color = [wave(x, 1_920.0), wave(x + y, 640.0), wave(x + 2 * y, 480.0)];
            all.extend(color.map(|it| it as u8));
            all.push(255);
        }
    }
    all
}

fn picture(ground: &[u8], index: u32) -> Vec<u8> {
    let (width, height) = SIZE;
    let offset = index as usize * 8 % width * 4;
    let mut pixels = Vec::with_capacity(width * height * 4);
    for row in ground.chunks_exact(width * 8) {
        pixels.extend_from_slice(&row[offset..offset + width * 4]);
    }
    // A square that goes round
    let turn = index as f32 / 60.0 * TAU;
    let place = |middle: usize, part: f32| (middle as f32 + part * 350.0) as usize;
    let (x, y) = (place(width / 2, turn.cos()), place(height / 2, turn.sin()));
    fill(&mut pixels, (x - 60, y - 60, 120, 120), [60, 60, 230, 255]);
    for (place, digit) in format!("{index:04}").bytes().enumerate() {
        draw(&mut pixels, 80 + place * 100, usize::from(digit - b'0'));
    }
    pixels
}

fn fill(pixels: &mut [u8], (x, y, width, height): (usize, usize, usize, usize), color: [u8; 4]) {
    for row in y..y + height {
        let start = (row * SIZE.0 + x) * 4;
        let (row, _) = pixels[start..start + width * 4].as_chunks_mut::<4>();
        row.fill(color);
    }
}

/// A digit out of seven bars.
fn draw(pixels: &mut [u8], x: usize, digit: usize) {
    const BARS: [(usize, usize, usize, usize); 7] = [
        (0, 0, 70, 14),
        (56, 0, 14, 70),
        (56, 56, 14, 70),
        (0, 112, 70, 14),
        (0, 56, 14, 70),
        (0, 0, 14, 70),
        (0, 56, 70, 14),
    ];
    /// Which of them each digit has, from the lowest bit on.
    const DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    for (index, bar) in BARS.into_iter().enumerate() {
        if DIGITS[digit] >> index & 1 == 1 {
            fill(pixels, (x + bar.0, 80 + bar.1, bar.2, bar.3), [255; 4]);
        }
    }
}

fn sound(time: Duration, index: u32) -> Sound {
    let count = RATE / PICTURES_A_SECOND;
    let first = index * count;
    let beeps = index % PICTURES_A_SECOND < 3;
    let sample = |at: u32| {
        let turn = (at % RATE) as f32 / RATE as f32 * TAU;
        (turn * 440.0).sin() * 0.1
            + if beeps {
                (turn * 1_000.0).sin() * 0.3
            } else {
                0.0
            }
    };
    Sound {
        time,
        samples: (first..first + count)
            .flat_map(|at| [sample(at); 2])
            .collect(),
    }
}
