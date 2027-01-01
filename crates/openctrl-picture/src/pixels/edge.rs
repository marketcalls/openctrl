//! The lines along which paper is torn or cut. They come out of a fixed number, so an edge never changes while somebody works on
//! the picture, and it is the same on the screen and in the file.

use openctrl_core::editor::EdgeForm;
use std::f32::consts::{PI, TAU};
use tiny_skia::{BlendMode, FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

/// With more of them a line only gets slower and not finer.
const MOST_PARTS: f32 = 4_000.0;

/// One line with its form. All sizes have the same unit, and the caller decides which one it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EdgeLine {
    pub form: EdgeForm,
    /// How far it goes into the picture at most.
    pub size: f32,
    /// Another one for each side, or the sides would look alike.
    pub seed: u32,
}

/// One place of a line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Notch {
    pub along: f32,
    /// How far inside of the picture, from 0 to the size.
    pub inside: f32,
    /// So far beyond it, torn paper shows its white inside.
    pub paper: f32,
}

impl EdgeLine {
    /// From one end to the other. Nothing for an edge that fades, because it has no line.
    pub(crate) fn notches(&self, length: f32) -> Vec<Notch> {
        if !(length > 0.0 && self.size > 0.0) {
            return Vec::new();
        }
        match self.form {
            EdgeForm::Torn => self.torn(length),
            EdgeForm::Waves => {
                self.repeated(length, 4.0, 16, |part| (1.0 + (part * TAU).cos()) / 2.0)
            }
            EdgeForm::Zigzag => self.repeated(length, 2.0, 2, |part| (2.0 * part - 1.0).abs()),
            EdgeForm::Round => self.round(length),
            EdgeForm::Fade => Vec::new(),
        }
    }

    /// Whole parts side by side. Each is about `wide` times as wide as the line is deep.
    fn parts(&self, length: f32, wide: f32) -> usize {
        (length / (self.size * wide)).round().clamp(1.0, MOST_PARTS) as usize
    }

    /// Both ends lie deep inside, so two sides that meet cut their corner off. Otherwise it would end in a thin spike.
    fn repeated(
        &self,
        length: f32,
        wide: f32,
        steps: usize,
        inside: impl Fn(f32) -> f32,
    ) -> Vec<Notch> {
        let all = self.parts(length, wide) * steps;
        let notch = |number: usize| Notch {
            along: length * number as f32 / all as f32,
            inside: self.size * inside((number % steps) as f32 / steps as f32),
            paper: 0.0,
        };
        (0..=all).map(notch).collect()
    }

    /// Half circles that look outwards.
    fn round(&self, length: f32) -> Vec<Notch> {
        const STEPS: usize = 12;
        let parts = self.parts(length, 2.0);
        let wide = length / parts as f32;
        let notch = |number: usize| {
            let (part, step) = (number / STEPS, number % STEPS);
            let turn = step as f32 / STEPS as f32 * PI;
            Notch {
                along: wide * (part as f32 + (1.0 - turn.cos()) / 2.0),
                inside: self.size * (1.0 - turn.sin()),
                paper: 0.0,
            }
        };
        (0..=parts * STEPS).map(notch).collect()
    }

    /// Large, middle and small tears in one.
    fn torn(&self, length: f32) -> Vec<Notch> {
        let step = (self.size * 0.16).max(length / (MOST_PARTS * 8.0));
        let all = (length / step).ceil().max(1.0) as usize;
        let notch = |number: usize| {
            let along = (number as f32 * step).min(length);
            let place = along / self.size;
            let large = smooth_noise(self.seed, place / 3.1);
            let middle = smooth_noise(self.seed ^ 0x5bd1, place / 0.9);
            let small = noise(self.seed ^ 0x9e37, number as i32);
            let paper = smooth_noise(self.seed ^ 0x2f6b, place / 1.3);
            Notch {
                along,
                inside: self.size * (0.55 * large + 0.3 * middle + 0.15 * small),
                paper: self.size * (0.05 + 0.25 * paper * paper),
            }
        };
        (0..=all).map(notch).collect()
    }
}

/// From 0 to 1, and always the same for the same place.
fn noise(seed: u32, place: i32) -> f32 {
    let mut mixed = (place as u32).wrapping_mul(0x9e37_79b9) ^ seed.wrapping_mul(0x85eb_ca6b);
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2c1b_3c6d);
    mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297a_2d39);
    (mixed ^ (mixed >> 15)) as f32 / u32::MAX as f32
}

fn smooth_noise(seed: u32, place: f32) -> f32 {
    let (left, part) = (place.floor(), place - place.floor());
    let part = smooth(part);
    let (one, other) = (noise(seed, left as i32), noise(seed, left as i32 + 1));
    one + (other - one) * part
}

/// From 0 to 1, slowly at both ends.
pub(crate) fn smooth(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Takes away what lies between the edge of the picture and the line. `place` says where in the picture a place along the edge and
/// its depth are.
pub(crate) fn tear_off(
    picture: &mut Pixmap,
    notches: &[Notch],
    place: impl Fn(f32, f32) -> (f32, f32),
) {
    let mut paper = Paint {
        blend_mode: BlendMode::SourceAtop,
        ..Paint::default()
    };
    paper.set_color_rgba8(250, 249, 247, 255);
    let nothing = Paint {
        blend_mode: BlendMode::DestinationOut,
        ..Paint::default()
    };
    let mut fill = |deep: &dyn Fn(&Notch) -> f32, paint: &Paint| {
        if let Some(path) = outside_of(notches, deep, &place) {
            picture.fill_path(&path, paint, FillRule::Winding, Transform::identity(), None);
        }
    };
    if notches.iter().any(|notch| notch.paper > 0.0) {
        fill(&|notch| notch.inside + notch.paper, &paper);
    }
    fill(&|notch| notch.inside, &nothing);
}

fn outside_of(
    notches: &[Notch],
    deep: &dyn Fn(&Notch) -> f32,
    place: impl Fn(f32, f32) -> (f32, f32),
) -> Option<Path> {
    let (first, last) = (notches.first()?, notches.last()?);
    let mut path = PathBuilder::with_capacity(notches.len() + 3, notches.len() + 2);
    let (x, y) = place(first.along, 0.0);
    path.move_to(x, y);
    for notch in notches {
        let (x, y) = place(notch.along, deep(notch));
        path.line_to(x, y);
    }
    let (x, y) = place(last.along, 0.0);
    path.line_to(x, y);
    path.close();
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_goes_from_one_end_to_the_other_and_stays_in_its_depth() {
        for form in EdgeForm::ALL {
            for (length, size) in [(300.0, 12.0), (5.0, 60.0), (40_000.0, 2.0), (1.0, 1.0)] {
                let line = EdgeLine {
                    form,
                    size,
                    seed: 3,
                };
                let notches = line.notches(length);
                if form == EdgeForm::Fade {
                    assert!(notches.is_empty());
                    continue;
                }
                assert!(notches[0].along.abs() < 0.001);
                assert!((notches[notches.len() - 1].along - length).abs() < length / 1e5 + 1e-3);
                assert!(notches.is_sorted_by(|one, next| one.along <= next.along));
                let deep = notches.iter().map(|notch| notch.inside);
                assert!(
                    deep.clone()
                        .all(|deep| (-0.001..=size * 1.001).contains(&deep))
                );
                assert!(notches.len() < 80_000);
            }
        }
    }

    #[test]
    fn a_line_without_a_length_or_a_size_is_straight() {
        for (length, size) in [
            (0.0, 5.0),
            (-3.0, 5.0),
            (50.0, 0.0),
            (f32::NAN, 5.0),
            (50.0, f32::NAN),
        ] {
            let line = EdgeLine {
                form: EdgeForm::Torn,
                size,
                seed: 1,
            };
            assert!(line.notches(length).is_empty());
        }
    }

    #[test]
    fn two_sides_do_not_look_alike_but_each_is_always_the_same() {
        let line = |seed| {
            let line = EdgeLine {
                form: EdgeForm::Torn,
                size: 12.0,
                seed,
            };
            line.notches(400.0)
        };
        assert_eq!(line(1), line(1));
        assert_ne!(line(1), line(2));
    }
}
