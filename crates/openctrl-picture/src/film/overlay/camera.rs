//! The picture of the camera in its corner: round or a box with round corners, with a white edge. It is mirrored, because that is how
//! people know themselves.

use super::pointer::paint;
use super::{Canvas, Still};
use crate::draw::{round_box, round_stroke};
use openctrl_core::editor::{Area, Color, Corner};
use openctrl_core::film::{Camera, CameraForm, CameraSize};
use std::ops::Range;
use tiny_skia::{FillRule, Mask, Path, Transform};

/// Away from the edges of the video, as a part of its shorter side.
const MARGIN: f32 = 0.03;
/// The white edge, as a part of how high the picture of the camera is.
const EDGE: f32 = 0.022;
const ROUND: f32 = 0.12;
/// A box is as wide as what the camera sees, but not wider or narrower than this.
const FORMS: [f32; 2] = [0.75, 16.0 / 9.0];

/// As a part of the shorter side of the video.
fn height(size: CameraSize) -> f32 {
    match size {
        CameraSize::Small => 0.22,
        CameraSize::Medium => 0.32,
        CameraSize::Big => 0.45,
    }
}

/// No picture of the camera is drawn larger than this in a video of this size, so nobody has to read a larger one. It has to fit into
/// this without losing its form.
pub(super) fn at_most(width: u32, height: u32) -> (u32, u32) {
    let side = width.min(height) as f32 * self::height(CameraSize::Big) * FORMS[1];
    // One that is wide fills the height of its place, and one that is high the width.
    (side.ceil() as u32, side.ceil() as u32)
}

/// Where it goes and what of it can be seen. That stays the same from picture to picture, so it is worked out once.
pub(super) struct Frame {
    made_for: Key,
    /// In the finished picture.
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    /// How much of each pixel is inside of the form.
    cover: Mask,
    edge: Path,
}

type Key = ((usize, usize), (u32, u32), Camera);

impl Frame {
    /// `old` stays if it still fits. Nothing if the picture has no room for it.
    pub(super) fn fitting(
        old: Option<Frame>,
        camera: Camera,
        still: &Still,
        screen: &Canvas,
    ) -> Option<Frame> {
        let made_for = (
            (screen.width, screen.height),
            (still.width, still.height),
            camera,
        );
        if old.as_ref().is_some_and(|it| it.made_for == made_for) {
            return old;
        }
        let shorter = screen.width.min(screen.height) as f32;
        let high = (shorter * height(camera.size)).round();
        let wide = (high * ratio(camera.form, still)).round();
        let margin = (shorter * MARGIN).round() as usize;
        let (width, height) = (wide as usize, high as usize);
        let right = screen.width.checked_sub(width + margin)?;
        let bottom = screen.height.checked_sub(height + margin)?;
        let (left, top) = match camera.corner {
            Corner::TopLeft => (margin, margin),
            Corner::TopRight => (right, margin),
            Corner::BottomLeft => (margin, bottom),
            Corner::BottomRight => (right, bottom),
            Corner::Middle => ((right + margin) / 2, (bottom + margin) / 2),
        };
        let round = match camera.form {
            CameraForm::Round => high / 2.0,
            CameraForm::Box => high * ROUND,
        };
        let area = Area {
            x: 0.0,
            y: 0.0,
            width: wide,
            height: high,
        };
        let edge = round_box(area, round)?;
        let mut cover = Mask::new(width as u32, height as u32)?;
        cover.fill_path(&edge, FillRule::Winding, true, Transform::identity());
        Some(Frame {
            made_for,
            left,
            top,
            width,
            height,
            cover,
            edge,
        })
    }

    pub(super) fn draw(&self, still: &Still, screen: &mut Canvas) {
        let camera = self.made_for.2;
        let (across, down) = seen(still, ratio(camera.form, still));
        let across = Shares::new(across, self.width);
        let down = Shares::new(down, self.height);
        let row = screen.width * 4;
        let rows = screen.pixels.chunks_exact_mut(row).skip(self.top);
        let covers = self.cover.data().chunks_exact(self.width);
        let mut sums = vec![[0; 3]; still.width as usize];
        for (line, (row, cover)) in rows.zip(covers).enumerate() {
            add_rows(still, &down, line, &across, &mut sums);
            let pixels = row[self.left * 4..][..self.width * 4]
                .as_chunks_mut::<4>()
                .0;
            // From the right to the left, so it is mirrored.
            for (place, (pixel, cover)) in
                pixels.iter_mut().rev().zip(cover.iter().rev()).enumerate()
            {
                if *cover > 0 {
                    let color = across.average(place, down.whole(line), &sums);
                    mix(pixel, color, *cover);
                }
            }
        }
        self.draw_edge(screen);
    }

    fn draw_edge(&self, screen: &mut Canvas) {
        let stroke = round_stroke((self.height as f32 * EDGE).max(1.5));
        let place = Transform::from_translate(self.left as f32, self.top as f32);
        if let Some(mut pixels) = screen.as_pixels() {
            pixels.stroke_path(&self.edge, &paint(Color::WHITE, 1.0), &stroke, place, None);
        }
    }
}

/// How wide it is for its height.
fn ratio(form: CameraForm, still: &Still) -> f32 {
    match form {
        CameraForm::Round => 1.0,
        CameraForm::Box => (still.width as f32 / still.height as f32).clamp(FORMS[0], FORMS[1]),
    }
}

/// The largest part in the middle that is so wide for its height, across and down.
fn seen(still: &Still, ratio: f32) -> (Range<f32>, Range<f32>) {
    let (width, height) = (still.width as f32, still.height as f32);
    let (wide, high) = match width / height > ratio {
        true => (height * ratio, height),
        false => (width, width / ratio),
    };
    let middle = |whole: f32, part: f32| (whole - part) / 2.0..(whole + part) / 2.0;
    (middle(width, wide), middle(height, high))
}

/// Which old pixels are in each new one, and how much of them. Every new pixel is the average of all that it covers, so nothing
/// flickers when a picture gets smaller, and this is quick enough for every picture of a video.
struct Shares {
    /// Where each new pixel begins, and behind them where the last one ends, in parts of an old pixel.
    borders: Vec<u32>,
}

/// So many parts an old pixel has.
const PARTS: u32 = 256;

impl Shares {
    fn new(old: Range<f32>, new: usize) -> Shares {
        let step = (old.end - old.start) / new as f32;
        let place = |number: usize| ((old.start + step * number as f32) * PARTS as f32) as u32;
        let borders = (0..=new).map(place).collect();
        Shares { borders }
    }

    /// Never nothing, also if a tiny picture gets very large.
    fn whole(&self, new: usize) -> u32 {
        (self.borders[new + 1] - self.borders[new]).max(1)
    }

    /// The old pixels with their parts.
    fn of(&self, new: usize) -> impl Iterator<Item = (usize, u32)> {
        let from = self.borders[new];
        let to = from + self.whole(new);
        (from / PARTS..to.div_ceil(PARTS)).map(move |old| {
            let share = to.min((old + 1) * PARTS) - from.max(old * PARTS);
            (old as usize, share)
        })
    }

    /// The first and the last old pixel of all of them.
    fn all(&self) -> Range<usize> {
        let (from, to) = (self.borders[0], self.borders[self.borders.len() - 1]);
        (from / PARTS) as usize..to.div_ceil(PARTS) as usize
    }

    fn average(&self, new: usize, down: u32, sums: &[[u32; 3]]) -> [u8; 3] {
        let mut all = [0_u64; 3];
        for (old, share) in self.of(new) {
            for (all, sum) in all
                .iter_mut()
                .zip(sums.get(old).copied().unwrap_or_default())
            {
                *all += u64::from(sum) * u64::from(share);
            }
        }
        let whole = (u64::from(self.whole(new)) * u64::from(down)).max(1);
        all.map(|it| ((it + whole / 2) / whole) as u8)
    }
}

/// Adds up the old rows of one new row, each pixel by itself.
fn add_rows(still: &Still, down: &Shares, line: usize, across: &Shares, sums: &mut [[u32; 3]]) {
    let columns = across.all();
    let columns = columns.start..columns.end.min(still.width as usize);
    sums[columns.clone()].fill([0; 3]);
    let row = still.width as usize * 4;
    for (old, share) in down.of(line) {
        let Some(row) = still.pixels.chunks_exact(row).nth(old) else {
            continue;
        };
        let pixels = row.as_chunks::<4>().0;
        for (sum, pixel) in sums[columns.clone()]
            .iter_mut()
            .zip(&pixels[columns.clone()])
        {
            for (sum, color) in sum.iter_mut().zip(pixel) {
                *sum += u32::from(*color) * share;
            }
        }
    }
}

fn mix(pixel: &mut [u8; 4], color: [u8; 3], cover: u8) {
    let cover = u32::from(cover);
    for (old, new) in pixel.iter_mut().zip(color) {
        let both = u32::from(new) * cover + u32::from(*old) * (255 - cover);
        *old = ((both + 127) / 255) as u8;
    }
    pixel[3] = 255;
}
