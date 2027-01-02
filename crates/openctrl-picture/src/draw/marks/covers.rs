//! Covers what nobody else should see: black out, blur and squares, and the bars and boxes that take the place of words and pictures.
//!
//! A cover takes the place of every pixel that it touches, whole and without a soft edge. Nothing shines through, and nothing can be
//! counted back from a pixel that was covered only in part. That it can be a pixel larger than the area is meant so.

use super::{Below, Paper};
use crate::draw::cut;
use crate::draw::layer::{self, Layer, Region, Way};
use crate::draw::part::{self, Part};
use crate::draw::soft;
use crate::draw::trace::{circle, point, polygon, round_box};
use crate::mark::Style;
use openctrl_core::editor::{Area, Color, Cover};
use tiny_skia::{ColorU8, Paint, Pixmap, PremultipliedColorU8, Transform};

/// One covered area in pixels of the output.
struct Covered {
    region: Region,
    /// Which of its pixels belong to it. Nothing if all do, as long as it is not turned.
    only: Option<Pixmap>,
}

/// How a blur of this strength looks, in points.
pub fn blur(strength: f32) -> f32 {
    2.0 + part::size(strength, 1.0, 100.0) * 0.13
}

/// How large the squares are, in points.
fn square(strength: f32) -> f32 {
    6.0 + part::size(strength, 1.0, 100.0) * 0.18
}

/// How far a cover that lets something through washes that out, in points. For comparing one of them with another.
pub fn washed(style: &Style) -> f32 {
    match style.cover {
        Cover::BlackOut => f32::INFINITY,
        Cover::Blur => 3.0 * blur(style.strength),
        Cover::Squares => square(style.strength),
    }
}

/// `turned` takes places of the picture to those of the turned mark.
pub fn hide(
    areas: &[Area],
    style: &Style,
    turned: Transform,
    paper: &Paper,
    below: &dyn Below,
) -> Vec<Layer> {
    let covers = sound(areas).filter_map(|area| {
        let covered = Covered::new(area, turned, paper)?;
        let region = covered.region;
        let pixels = match style.cover {
            Cover::BlackOut => None,
            Cover::Blur => blurred(region, style.strength, paper, below),
            Cover::Squares => {
                let side = square(style.strength) * paper.scale;
                let seen = below.seen(region, paper.zoom);
                seen.map(|seen| squares(seen, region, area, side, paper.zoom))
            }
        };
        // Whatever goes wrong, hidden is hidden.
        Some(covered.layer(pixels.or_else(|| filled(region, style.color))?))
    });
    covers.collect()
}

fn blurred(region: Region, strength: f32, paper: &Paper, below: &dyn Below) -> Option<Pixmap> {
    let sigma = blur(strength) * paper.scale * paper.zoom;
    // What lies around it belongs to the mean, as far as it can be seen at all.
    let wide = region.grown((sigma * 3.0) as i32).shared(&paper.limit);
    let soft = soft::picture(&below.seen(wide, paper.zoom)?, sigma);
    layer::copied(&soft, wide, region)
}

/// A bar for each word, and a box for each picture.
pub fn simplify(
    (words, pictures): (&[Area], &[Area]),
    style: &Style,
    turned: Transform,
    paper: &Paper,
    below: &dyn Below,
) -> Vec<Layer> {
    let pictures = sound(pictures).filter(|_| style.pictures_too);
    let boxes = pictures.filter_map(|area| {
        let covered = Covered::new(area, turned, paper)?;
        let (around, _, mean) = covered.colors(paper, below);
        let (plate, sign) = if style.colors_from_picture {
            let sign = if part::light(mean) > 0.6 {
                Color::INK
            } else {
                Color::WHITE
            };
            (mean, part::mixed(mean, sign, 0.35))
        } else {
            (part::mixed(style.color, Color::WHITE, 0.6), style.color)
        };
        covered.with_parts(
            around,
            &picture_sign(area, plate, sign, paper.scale),
            turned,
            paper,
        )
    });
    let bars = sound(words).filter_map(|area| {
        let covered = Covered::new(area, turned, paper)?;
        let (around, ink, _) = covered.colors(paper, below);
        let color = if style.colors_from_picture {
            part::mixed(ink, opaque(around), 0.45)
        } else {
            style.color
        };
        let high = area.height * 0.56;
        let bar = Area {
            y: area.y + (area.height - high) / 2.0,
            height: high,
            ..area
        };
        let bar = round_box(bar, (high / 2.0).min(4.0 * paper.scale));
        let bar: Vec<Part> = bar
            .map(|path| Part::fill(path, color))
            .into_iter()
            .collect();
        covered.with_parts(around, &bar, turned, paper)
    });
    boxes.chain(bars).collect()
}

fn sound(areas: &[Area]) -> impl Iterator<Item = Area> {
    areas.iter().filter_map(|area| part::sound_area(*area))
}

/// A plate with a hill and a sun, as everybody knows it from a picture that is not there yet.
fn picture_sign(area: Area, plate: Color, sign: Color, scale: f32) -> Vec<Part> {
    let size = area.width.min(area.height);
    let side = (size * 0.5).min(64.0 * scale);
    let middle = area.center();
    let at = |x: f32, y: f32| point(middle.x + (x - 0.5) * side, middle.y + (y - 0.5) * side);
    let plate = round_box(area, (4.0 * scale).min(size / 4.0)).map(|path| Part::fill(path, plate));
    let hills = polygon(&[
        at(0.0, 0.85),
        at(0.33, 0.38),
        at(0.55, 0.68),
        at(0.7, 0.5),
        at(1.0, 0.85),
    ]);
    let sun = circle(at(0.74, 0.24), side * 0.1);
    let signs = [hills, sun]
        .into_iter()
        .flatten()
        .map(|path| Part::fill(path, sign));
    plate.into_iter().chain(signs).collect()
}

impl Covered {
    /// Nothing if it is outside of the paper, or no area at all.
    fn new(area: Area, turned: Transform, paper: &Paper) -> Option<Covered> {
        // First whole pixels of the picture, as the ground below has lost them, and then whole pixels of the output.
        let area = Region::touched(area).area(1.0);
        let place = turned.post_scale(paper.zoom, paper.zoom);
        if !turned.has_skew() {
            // Where the ground was made bigger, its black is a little wider, because its pixels flow into each other.
            let area = area.grown((0.5 - 0.5 / paper.zoom).max(0.0));
            let region = Region::touched(part::moved(area, place)).shared(&paper.limit);
            return (!region.is_empty()).then_some(Covered { region, only: None });
        }
        // Every pixel whose middle is not further away than half its diagonal. Those are all that the area touches.
        let area = area.grown(std::f32::consts::FRAC_1_SQRT_2 / paper.zoom);
        let region = Region::touched(part::moved(area, place)).shared(&paper.limit);
        if region.is_empty() {
            return None;
        }
        let corners = [
            point(area.x, area.y),
            point(area.right(), area.y),
            point(area.right(), area.bottom()),
            point(area.x, area.bottom()),
        ];
        let mut only = layer::empty(region)?;
        let paint = Paint {
            anti_alias: false,
            ..Paint::default()
        };
        let place = place.post_translate(-region.left as f32, -region.top as f32);
        cut::fill(&mut only, &polygon(&corners)?, &paint, place);
        Some(Covered {
            region,
            only: Some(only),
        })
    }

    fn layer(&self, mut pixels: Pixmap) -> Layer {
        let least = PremultipliedColorU8::from_rgba(0, 0, 0, 1);
        let least = least.unwrap_or(PremultipliedColorU8::TRANSPARENT);
        // What covers must count as something, also if it is as good as nothing.
        for pixel in pixels
            .pixels_mut()
            .iter_mut()
            .filter(|pixel| pixel.alpha() == 0)
        {
            *pixel = least;
        }
        if let Some(only) = &self.only {
            for (pixel, inside) in pixels.pixels_mut().iter_mut().zip(only.pixels()) {
                if inside.alpha() == 0 {
                    *pixel = PremultipliedColorU8::TRANSPARENT;
                }
            }
        }
        Layer::new(self.region, pixels, Way::Instead)
    }

    /// In place of what was there: the color around it, and the parts on that.
    fn with_parts(
        &self,
        around: PremultipliedColorU8,
        parts: &[Part],
        turned: Transform,
        paper: &Paper,
    ) -> Option<Layer> {
        let mut pixels = layer::empty(self.region)?;
        pixels.pixels_mut().fill(around);
        let place = turned.post_scale(paper.zoom, paper.zoom);
        if let Some(layer) = Layer::of(parts, place, self.region) {
            layer.onto(&mut pixels, self.region, self.region);
        }
        Some(self.layer(pixels))
    }

    /// The color around it, the one of what is written there, and the mean of all. All dark if nobody can look.
    fn colors(&self, paper: &Paper, below: &dyn Below) -> (PremultipliedColorU8, Color, Color) {
        let Color(red, green, blue) = Color::INK;
        let ink = ColorU8::from_rgba(red, green, blue, 255).premultiply();
        self.colors_seen(paper, below)
            .unwrap_or((ink, Color::INK, Color::INK))
    }

    fn colors_seen(
        &self,
        paper: &Paper,
        below: &dyn Below,
    ) -> Option<(PremultipliedColorU8, Color, Color)> {
        let wide = self.region.grown(2).shared(&paper.limit);
        let seen = below.seen(wide, paper.zoom)?;
        let columns = seen.width() as usize;
        let inner = self.region.moved(-wide.left, -wide.top);
        let inside = |at: usize| {
            let (x, y) = ((at % columns) as i32, (at / columns) as i32);
            (inner.left..inner.right).contains(&x) && (inner.top..inner.bottom).contains(&y)
        };
        let of = |wanted: bool| {
            let all = seen.pixels().iter().enumerate();
            all.filter(move |(at, _)| inside(*at) == wanted)
                .map(|(_, pixel)| *pixel)
        };
        // An area as large as the picture has nothing around it.
        let around = most_common(of(false)).or_else(|| most_common(of(true)))?;
        let ground = opaque(around);
        let far = |pixel: &PremultipliedColorU8| {
            let color = opaque(*pixel);
            let apart = |one: u8, other: u8| u32::from(one.abs_diff(other));
            apart(color.0, ground.0) + apart(color.1, ground.1) + apart(color.2, ground.2)
        };
        let most = of(true).map(|pixel| far(&pixel)).max().unwrap_or(0);
        let ink = if most < 40 {
            part::mixed(ground, Color::INK, 0.6)
        } else {
            mean(of(true).filter(|pixel| far(pixel) * 10 >= most * 6))
        };
        Some((around, ink, mean(of(true))))
    }
}

fn filled(region: Region, color: Color) -> Option<Pixmap> {
    let Color(red, green, blue) = color;
    let mut pixels = layer::empty(region)?;
    pixels.fill(tiny_skia::Color::from_rgba8(red, green, blue, 255));
    Some(pixels)
}

/// Each square gets the mean of what can be seen in it. They begin at the corner of the area, so they are the same at every zoom.
fn squares(mut pixels: Pixmap, region: Region, area: Area, side: f32, zoom: f32) -> Pixmap {
    let borders = |begin: f32, from: i32, to: i32| {
        let first = ((from as f32 / zoom - begin) / side).floor() as i32;
        let mut borders = vec![from];
        let mut at = first + 1;
        loop {
            let border = ((begin + at as f32 * side) * zoom).round() as i32;
            if border >= to || at - first > to - from {
                break;
            }
            if border > borders[borders.len() - 1] {
                borders.push(border);
            }
            at += 1;
        }
        borders.push(to);
        borders
    };
    let (across, down) = (
        borders(area.x, region.left, region.right),
        borders(area.y, region.top, region.bottom),
    );
    let wide = region.width() as usize;
    for rows in down.windows(2) {
        for columns in across.windows(2) {
            let rows = (rows[0] - region.top) as usize..(rows[1] - region.top) as usize;
            let columns = (columns[0] - region.left) as usize..(columns[1] - region.left) as usize;
            let places = || {
                let columns = columns.clone();
                rows.clone()
                    .flat_map(move |y| columns.clone().map(move |x| y * wide + x))
            };
            let seen = pixels.pixels();
            let mean = mean_pixel(places().map(|at| seen[at]));
            let all = pixels.pixels_mut();
            places().for_each(|at| all[at] = mean);
        }
    }
    pixels
}

fn mean_pixel(pixels: impl Iterator<Item = PremultipliedColorU8>) -> PremultipliedColorU8 {
    let mut sums = [0u64; 4];
    let mut count = 0;
    for pixel in pixels {
        let parts = [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()];
        sums.iter_mut()
            .zip(parts)
            .for_each(|(sum, part)| *sum += u64::from(part));
        count += 1;
    }
    let count: u64 = count.max(1);
    let [red, green, blue, alpha] = sums.map(|sum| ((sum + count / 2) / count) as u8);
    PremultipliedColorU8::from_rgba(red, green, blue, alpha)
        .unwrap_or(PremultipliedColorU8::TRANSPARENT)
}

fn mean(pixels: impl Iterator<Item = PremultipliedColorU8>) -> Color {
    opaque(mean_pixel(pixels))
}

fn opaque(pixel: PremultipliedColorU8) -> Color {
    let color = pixel.demultiply();
    Color(color.red(), color.green(), color.blue())
}

/// Of colors that are nearly the same, as on paper with a little noise. Nothing if there is no pixel.
fn most_common(pixels: impl Iterator<Item = PremultipliedColorU8>) -> Option<PremultipliedColorU8> {
    let mut kinds: Vec<(u32, PremultipliedColorU8)> = pixels
        .map(|pixel| {
            let parts = [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()];
            let kind = parts
                .iter()
                .fold(0, |kind, part| kind << 8 | u32::from(part >> 4));
            (kind, pixel)
        })
        .collect();
    kinds.sort_unstable_by_key(|(kind, _)| *kind);
    let groups = kinds.chunk_by(|one, other| one.0 == other.0);
    let largest = groups.max_by_key(|group| group.len())?;
    Some(mean_pixel(largest.iter().map(|(_, pixel)| *pixel)))
}
