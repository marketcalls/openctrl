//! A made-up page that scrolls, to measure how large and how good the files become. It has what a screen has: letters with soft edges,
//! even areas, buttons, and a picture with many colors. Nothing on it means anything.

use super::sample::RATE;
use crate::video::tests::{Folder, format, time_of, writer};
use crate::video::{Pace, Picture};
use openctrl_core::film::{End, Kind, Millis, Recorded, Recording};

pub const SIZE: (u32, u32) = (1_920, 1_080);
/// In pixels. It scrolls up to its end and then back.
const HEIGHT: u32 = 4_000;
const LETTER: (u32, u32) = (12, 22);

pub struct Page(Vec<[u8; 4]>);

impl Page {
    pub fn new() -> Page {
        let mut page = Page(Vec::new());
        for y in 0..HEIGHT {
            for x in 0..SIZE.0 {
                let [red, green, blue] = color(x, y);
                page.0.push([blue, green, red, 255]);
            }
        }
        page
    }

    /// Scrolls for a second, and then one reads for a second.
    pub fn at(&self, index: u32) -> Picture {
        let (second, part) = (index / RATE, index % RATE);
        let steps = second / 2 * RATE + if second.is_multiple_of(2) { part } else { RATE };
        let most = HEIGHT - SIZE.1;
        let along = steps * 16 % (most * 2);
        let top = along.min(most * 2 - along) * SIZE.0;
        let seen = &self.0[top as usize..(top + SIZE.0 * SIZE.1) as usize];
        Picture {
            time: time_of(index),
            width: SIZE.0,
            height: SIZE.1,
            pixels: seen.as_flattened().to_vec(),
        }
    }

    /// Nothing if this computer has no part for videos, which is said.
    pub fn record(&self, seconds: u32, folder: &Folder) -> Option<Recording> {
        let length = Millis(u64::from(seconds) * 1_000);
        let recorded = Recorded {
            kind: Kind::Screen,
            width: SIZE.0,
            height: SIZE.1,
            length,
            end: Some(End::Stopped),
            ..Recorded::default()
        };
        let recording = Recording::create(&folder.file("recordings"), recorded).unwrap();
        recording.write().unwrap();
        let writer = writer(&recording.screen(), &format(SIZE, &[], Pace::Patient))?;
        for index in 0..seconds * RATE {
            writer.picture(self.at(index)).unwrap();
        }
        writer.finish(length.into()).unwrap();
        Some(recording)
    }
}

fn color(x: u32, y: u32) -> [u8; 3] {
    let white = [255; 3];
    match (x, y % 1_000) {
        (0..300, _) => mix([32, 36, 48], [200, 205, 215], ink(x, y, 40)),
        (1_200..1_800, 300..700) => photo(x, y),
        (400..560, 720..770) => mix([0, 110, 230], white, ink(x, y, 1)),
        (360..1_840, 40..62) => mix(white, [20, 90, 200], ink(x, y, 9)),
        (360..1_160, _) | (_, 760..) => mix(white, [30, 30, 34], ink(x, y, 30)),
        _ => white,
    }
}

fn mix(one: [u8; 3], other: [u8; 3], part: f32) -> [u8; 3] {
    let mixed = |at: usize| f32::from(one[at]) * (1.0 - part) + f32::from(other[at]) * part;
    [0, 1, 2].map(|at| mixed(at) as u8)
}

/// How much ink there is, from 0 to 1. Words have different lengths, and every letter is made of a few strokes.
fn ink(x: u32, y: u32, kind: u32) -> f32 {
    let (column, row) = (x / LETTER.0, y / (LETTER.1 + 10));
    let inside = (x % LETTER.0, y % (LETTER.1 + 10));
    let word = chance(column / 7, row, kind);
    if inside.1 >= LETTER.1 || column % 7 >= 2 + word % 5 {
        return 0.0;
    }
    let letter = chance(column, row, kind) % 26;
    let strokes = (0..3).map(|stroke| {
        let end = |which: u32| {
            let at = chance(letter, stroke, which);
            [at % 8 + 2, at / 8 % 16 + 3].map(|it| it as f32)
        };
        away([inside.0 as f32, inside.1 as f32], end(1), end(2))
    });
    let nearest = strokes.fold(f32::MAX, f32::min);
    (1.7 - nearest).clamp(0.0, 1.0)
}

/// From a point to a line.
fn away([x, y]: [f32; 2], [left, top]: [f32; 2], [right, bottom]: [f32; 2]) -> f32 {
    let (across, down) = (right - left, bottom - top);
    let along = ((x - left) * across + (y - top) * down) / (across * across + down * down).max(1.0);
    let along = along.clamp(0.0, 1.0);
    (x - left - along * across).hypot(y - top - along * down)
}

fn photo(x: u32, y: u32) -> [u8; 3] {
    let wave = |by: f32| ((x as f32 / by).sin() * (y as f32 / by / 0.7).cos() + 1.0) * 100.0;
    let grain = (chance(x, y, 7) % 14) as f32;
    [wave(90.0), wave(140.0), wave(200.0)].map(|it| (it + 20.0 + grain) as u8)
}

/// Always the same for the same numbers.
fn chance(one: u32, other: u32, kind: u32) -> u32 {
    let mut all = one.wrapping_mul(0x9E37_79B1) ^ other.wrapping_mul(0x85EB_CA77) ^ kind << 7;
    for _ in 0..3 {
        all ^= all >> 15;
        all = all.wrapping_mul(0x2C1B_3C6D);
    }
    all >> 8
}
