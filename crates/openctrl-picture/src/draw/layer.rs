//! The pixels of one mark, and how they get onto the picture.

use super::part::{self, Part};
use super::{cut, fit, soft};
use crate::mark::Shadow;
use openctrl_core::editor::{Area, Color, Direction};
use tiny_skia::{FilterQuality, Mask, Paint, Pixmap, PixmapPaint, Transform};

/// Whole pixels of the output. The last column and the last row do not belong to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Region {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Region {
    pub fn new(width: u32, height: u32) -> Region {
        Region {
            left: 0,
            top: 0,
            right: i32::try_from(width).unwrap_or(i32::MAX),
            bottom: i32::try_from(height).unwrap_or(i32::MAX),
        }
    }

    /// Every pixel that the area touches.
    pub fn around(area: Area) -> Region {
        // What is a hair over the border of a pixel comes from counting, and not from the person.
        const HAIR: f32 = 1.0 / 256.0;
        let whole = |place: f32| place.clamp(-1e9, 1e9) as i32;
        Region {
            left: whole((area.x + HAIR).floor()),
            top: whole((area.y + HAIR).floor()),
            right: whole((area.right() - HAIR).ceil()),
            bottom: whole((area.bottom() - HAIR).ceil()),
        }
    }

    /// The same, but without any mercy for what is only a hair over the border.
    pub fn touched(area: Area) -> Region {
        let whole = |place: f32| place.clamp(-1e9, 1e9) as i32;
        Region {
            left: whole(area.x.floor()),
            top: whole(area.y.floor()),
            right: whole(area.right().ceil()),
            bottom: whole(area.bottom().ceil()),
        }
    }

    /// In other units, such as pixels of the picture.
    pub fn area(&self, scale: f32) -> Area {
        Area {
            x: self.left as f32 * scale,
            y: self.top as f32 * scale,
            width: self.width() as f32 * scale,
            height: self.height() as f32 * scale,
        }
    }

    pub fn width(&self) -> u32 {
        u32::try_from(self.right.saturating_sub(self.left)).unwrap_or(0)
    }

    pub fn height(&self) -> u32 {
        u32::try_from(self.bottom.saturating_sub(self.top)).unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub fn grown(&self, by: i32) -> Region {
        self.moved(-by, -by).with_corner(
            self.right.saturating_add(by),
            self.bottom.saturating_add(by),
        )
    }

    pub fn moved(&self, x: i32, y: i32) -> Region {
        Region {
            left: self.left.saturating_add(x),
            top: self.top.saturating_add(y),
            right: self.right.saturating_add(x),
            bottom: self.bottom.saturating_add(y),
        }
    }

    fn with_corner(self, right: i32, bottom: i32) -> Region {
        Region {
            right,
            bottom,
            ..self
        }
    }

    pub fn shared(&self, other: &Region) -> Region {
        Region {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
    }

    pub fn touches(&self, other: &Region) -> bool {
        !self.shared(other).is_empty()
    }

    /// The smallest one around both. An empty one adds nothing.
    pub fn with(&self, other: &Region) -> Region {
        match (self.is_empty(), other.is_empty()) {
            (true, _) => *other,
            (_, true) => *self,
            _ => Region {
                left: self.left.min(other.left),
                top: self.top.min(other.top),
                right: self.right.max(other.right),
                bottom: self.bottom.max(other.bottom),
            },
        }
    }
}

/// How the pixels of a mark meet those below.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Over,
    /// As ink on paper: dark letters stay dark.
    Darker,
    /// As light on a wall: light letters on a dark page stay light.
    Lighter,
    /// Nothing of what was there stays, wherever this has anything.
    Instead,
}

/// A part of the picture with its own pixels. Its place is in pixels of the output.
#[derive(Clone, Debug)]
pub struct Layer {
    pub region: Region,
    pub pixels: Pixmap,
    pub way: Way,
}

/// The same for keeping: only pixels that show something. A long thin arrow has nearly nothing in its region, and there can be many
/// of them in a large picture.
#[derive(Debug)]
pub struct Kept {
    pub region: Region,
    way: Way,
    /// From above to below.
    runs: Vec<Run>,
    data: Vec<u8>,
}

/// Pixels side by side.
#[derive(Clone, Copy, Debug)]
struct Run {
    y: i32,
    left: i32,
    right: i32,
    /// Where its first byte is.
    start: usize,
}

/// A gap of fewer pixels is kept, because every run takes some room, too.
const GAP: usize = 16;

/// How a shadow lies, in pixels of the output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fall {
    pub color: Color,
    pub sigma: f32,
    pub x: f32,
    pub y: f32,
}

impl Fall {
    /// `point` is how many pixels of the output a point has.
    pub fn of(shadow: &Shadow, point: f32) -> Fall {
        let distance = part::size(shadow.distance, 0.0, 200.0) * point;
        // As far to a corner as to a side.
        let slant = std::f32::consts::FRAC_1_SQRT_2;
        let (x, y) = match shadow.direction {
            Direction::TopLeft => (-slant, -slant),
            Direction::Top => (0.0, -1.0),
            Direction::TopRight => (slant, -slant),
            Direction::Left => (-1.0, 0.0),
            Direction::Around => (0.0, 0.0),
            Direction::Right => (1.0, 0.0),
            Direction::BottomLeft => (-slant, slant),
            Direction::Bottom => (0.0, 1.0),
            Direction::BottomRight => (slant, slant),
        };
        Fall {
            color: shadow.color,
            sigma: part::size(shadow.soft, 0.0, 100.0) * point / 2.0,
            x: x * distance,
            y: y * distance,
        }
    }

    /// How far it goes beyond what throws it. Further away it is so faint that it does not pay to look for it.
    pub fn reach(&self) -> i32 {
        let soft = self.sigma * 3.0 + 2.0;
        (soft + self.x.abs().max(self.y.abs())).ceil().min(1_500.0) as i32
    }
}

/// A full shadow looks like a second mark, so even the darkest one lets half of the ground through.
const SHADOW: f32 = 0.5;

impl Layer {
    pub fn new(region: Region, pixels: Pixmap, way: Way) -> Layer {
        Layer {
            region,
            pixels,
            way,
        }
    }

    /// The parts with their shadow, and `see_through` for all of it at once. Parts that lie over each other do not get darker there.
    pub fn whole(
        parts: &[Part],
        place: Transform,
        fall: Option<&Fall>,
        see_through: f32,
        limit: Region,
    ) -> Option<Layer> {
        // What lies just outside can still throw a shadow into the picture.
        let wide = limit.grown(fall.map_or(0, Fall::reach));
        let body = Layer::of(parts, place, wide)?;
        let layer = match fall {
            Some(fall) => body.with_shadow(fall, limit)?,
            None => body,
        };
        Some(layer.faded(1.0 - part::share(see_through)))
    }

    /// Draws the parts, one over the other. Only what is within `limit` gets pixels. Nothing if nothing of it is.
    pub fn of(parts: &[Part], place: Transform, limit: Region) -> Option<Layer> {
        let region = parts
            .iter()
            .map(|part| part.region(place))
            .fold(Region::default(), |all, one| all.with(&one));
        // Smooth edges can reach into the next pixel.
        let region = region.grown(1).shared(&limit);
        let mut pixels = empty(region)?;
        for part in parts {
            draw(&mut pixels, region, part, place);
        }
        Some(Layer::new(region, pixels, Way::Over))
    }

    /// The same with its shadow below, all of it as one: where the mark covers, its own shadow does not shine through.
    pub fn with_shadow(self, fall: &Fall, limit: Region) -> Option<Layer> {
        let shadow = self.shadow(fall, limit);
        let region = shadow
            .as_ref()
            .map_or(Region::default(), |shadow| shadow.region)
            .with(&self.region.shared(&limit));
        let mut pixels = empty(region)?;
        for layer in shadow.iter().chain([&self]) {
            layer.onto(&mut pixels, region, region);
        }
        Some(Layer::new(region, pixels, self.way))
    }

    /// Only its shadow.
    pub fn shadow(&self, fall: &Fall, limit: Region) -> Option<Layer> {
        let reach = (fall.sigma * 3.0).ceil() as i32 + 1;
        let (x, y) = (fall.x.round() as i32, fall.y.round() as i32);
        let region = self.region.moved(x, y).grown(reach).shared(&limit);
        let mut pixels = empty(region)?;
        // What lies outside of the limit still throws its soft edge into it.
        let wide = region.grown(reach).shared(&self.region.moved(x, y));
        let Color(red, green, blue) = fall.color;
        // Every color that it can have, so that nobody has to count for each pixel.
        let colors: [[u8; 4]; 256] = std::array::from_fn(|alpha| {
            let part = |color: u8| ((usize::from(color) * alpha + 127) / 255) as u8;
            [part(red), part(green), part(blue), alpha as u8]
        });
        let (body, at) = (&self.pixels, self.region.moved(x, y));
        let columns = region.width() as usize;
        let rows = pixels.data_mut().as_chunks_mut::<4>().0;
        soft::shadow(body, at, wide, region, fall.sigma, |y, covers| {
            let row = &mut rows[y * columns..(y + 1) * columns];
            for (pixels, covers) in row.chunks_mut(16).zip(covers.chunks(16)) {
                if covers.iter().all(|cover| *cover == 0.0) {
                    continue;
                }
                for (pixel, cover) in pixels.iter_mut().zip(covers) {
                    *pixel = colors[usize::from((cover * SHADOW * 255.0 + 0.5) as u8)];
                }
            }
        });
        Some(Layer::new(region, pixels, Way::Over))
    }

    /// Lets through what is below. 1 leaves it as it is, and 0 leaves nothing of it.
    pub fn faded(mut self, cover: f32) -> Layer {
        let cover = (part::share(cover) * 256.0).round() as u16;
        if cover < 256 {
            for byte in self.pixels.data_mut() {
                *byte = ((u16::from(*byte) * cover + 128) >> 8) as u8;
            }
        }
        self
    }

    /// `whole` says which part of the output the picture shows, and `only` what of it may change.
    pub fn onto(&self, picture: &mut Pixmap, whole: Region, only: Region) {
        let shared = self.region.shared(&whole).shared(&only);
        if shared.is_empty() {
            return;
        }
        let from = self.pixels.width() as usize * 4;
        let count = shared.width() as usize * 4;
        let left = (shared.left - self.region.left) as usize * 4;
        for y in shared.top..shared.bottom {
            let source = (y - self.region.top) as usize * from + left;
            let source = &self.pixels.data()[source..source + count];
            self.way.put(source, picture, whole, (shared.left, y));
        }
    }

    pub fn kept(&self) -> Kept {
        let (mut runs, mut data) = (Vec::new(), Vec::new());
        let columns = self.pixels.width().max(1) as usize;
        let rows = self.pixels.pixels().chunks_exact(columns);
        for (y, row) in (self.region.top..).zip(rows) {
            let shows = |from: usize| row[from..].iter().position(|pixel| pixel.alpha() > 0);
            let mut from = 0;
            while let Some(free) = shows(from) {
                let begin = from + free;
                let mut end = begin + 1;
                while let Some(gap) = shows(end).filter(|gap| *gap < GAP) {
                    end += gap + 1;
                }
                let start = (y - self.region.top) as usize * columns * 4;
                runs.push(Run {
                    y,
                    left: self.region.left + begin as i32,
                    right: self.region.left + end as i32,
                    start: data.len(),
                });
                data.extend_from_slice(&self.pixels.data()[start + begin * 4..start + end * 4]);
                from = end;
            }
        }
        Kept {
            region: self.region,
            way: self.way,
            runs,
            data,
        }
    }
}

impl Kept {
    /// Like `Layer::onto`.
    pub fn onto(&self, picture: &mut Pixmap, whole: Region, only: Region) {
        let shared = self.region.shared(&whole).shared(&only);
        if shared.is_empty() {
            return;
        }
        let first = self.runs.partition_point(|run| run.y < shared.top);
        let runs = self.runs[first..].iter();
        for run in runs.take_while(|run| run.y < shared.bottom) {
            let (left, right) = (run.left.max(shared.left), run.right.min(shared.right));
            if left < right {
                let source = run.start + (left - run.left) as usize * 4;
                let source = &self.data[source..source + (right - left) as usize * 4];
                self.way.put(source, picture, whole, (left, run.y));
            }
        }
    }

    /// Where it shows something: the row, the first pixel and the one after the last.
    pub fn runs(&self) -> impl Iterator<Item = (i32, i32, i32)> {
        self.runs.iter().map(|run| (run.y, run.left, run.right))
    }

    /// All its pixels again.
    pub fn layer(&self) -> Option<Layer> {
        let mut pixels = empty(self.region)?;
        let plain = Kept {
            way: Way::Instead,
            region: self.region,
            runs: self.runs.clone(),
            data: self.data.clone(),
        };
        plain.onto(&mut pixels, self.region, self.region);
        Some(Layer::new(self.region, pixels, self.way))
    }
}

impl Way {
    /// Pixels side by side, from this place of the output on. They all have to be in `whole`, which the picture shows.
    fn put(self, source: &[u8], picture: &mut Pixmap, whole: Region, (left, y): (i32, i32)) {
        let to = picture.width() as usize * 4;
        let target = (y - whole.top) as usize * to + (left - whole.left) as usize * 4;
        let target = &mut picture.data_mut()[target..target + source.len()];
        match self {
            Way::Over => over(target, source),
            Way::Darker => blend(target, source, |below, above, cover, ground| {
                times(above, below) + times(above, 255 - ground) + times(below, 255 - cover)
            }),
            Way::Lighter => blend(target, source, |below, above, _, _| {
                above + below - times(above, below)
            }),
            Way::Instead => instead(target, source),
        }
    }
}

/// Empty pixels for a region. Nothing if it has none.
pub fn empty(region: Region) -> Option<Pixmap> {
    if region.is_empty() {
        return None;
    }
    Pixmap::new(region.width(), region.height())
}

/// A copy of a part of a picture that shows `whole`.
pub fn copied(picture: &Pixmap, whole: Region, region: Region) -> Option<Pixmap> {
    let mut part = empty(region)?;
    copy(picture, whole, &mut part, region, region);
    Some(part)
}

/// Takes the pixels of `only` from one picture to another. Each shows its own part of the output.
pub fn copy(from: &Pixmap, shows: Region, to: &mut Pixmap, whole: Region, only: Region) {
    let shared = shows.shared(&whole).shared(&only);
    if shared.is_empty() {
        return;
    }
    let count = shared.width() as usize * 4;
    let (wide, broad) = (from.width() as usize * 4, to.width() as usize * 4);
    for y in shared.top..shared.bottom {
        let source = (y - shows.top) as usize * wide + (shared.left - shows.left) as usize * 4;
        let target = (y - whole.top) as usize * broad + (shared.left - whole.left) as usize * 4;
        to.data_mut()[target..target + count].copy_from_slice(&from.data()[source..source + count]);
    }
}

/// Of numbers from 0 to 255, where 255 stands for one.
fn times(one: u16, other: u16) -> u16 {
    let both = one * other + 128;
    (both + (both >> 8)) >> 8
}

/// The usual case, written so that the compiler does many pixels at once.
fn over(below: &mut [u8], above: &[u8]) {
    for (below, above) in below
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(above.as_chunks::<4>().0)
    {
        let rest = 255 - u16::from(above[3]);
        for channel in 0..4 {
            let through = times(u16::from(below[channel]), rest) as u8;
            below[channel] = above[channel].saturating_add(through);
        }
    }
}

fn instead(below: &mut [u8], above: &[u8]) {
    let above = above.as_chunks::<4>().0;
    for (below, above) in below.as_chunks_mut::<4>().0.iter_mut().zip(above) {
        if above[3] > 0 {
            *below = *above;
        }
    }
}

/// `mix` gets one color of both, and then how much each of them covers.
fn blend(below: &mut [u8], above: &[u8], mix: impl Fn(u16, u16, u16, u16) -> u16) {
    for (below, above) in below
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(above.as_chunks::<4>().0)
    {
        let (cover, ground) = (u16::from(above[3]), u16::from(below[3]));
        for channel in 0..3 {
            let mixed = mix(
                u16::from(below[channel]),
                u16::from(above[channel]),
                cover,
                ground,
            );
            below[channel] = mixed.min(255) as u8;
        }
        below[3] = (cover + ground - times(cover, ground)) as u8;
    }
}

fn draw(pixels: &mut Pixmap, region: Region, part: &Part, place: Transform) {
    let place = place.post_translate(-region.left as f32, -region.top as f32);
    match part {
        Part::Fill { path, color, cover } => cut::fill(pixels, path, &paint(*color, *cover), place),
        Part::Line {
            path,
            color,
            cover,
            stroke,
        } => cut::line(pixels, path, &paint(*color, *cover), stroke, place),
        Part::Picture {
            pixels: picture,
            area,
            inside: None,
        } => draw_picture(pixels, picture, *area, place),
        Part::Picture {
            pixels: picture,
            area,
            inside: Some(path),
        } => {
            let Some(mut cut) = Pixmap::new(pixels.width(), pixels.height()) else {
                return;
            };
            let Some(mut mask) = Mask::new(pixels.width(), pixels.height()) else {
                return;
            };
            draw_picture(&mut cut, picture, *area, place);
            cut::fill_mask(&mut mask, path, place);
            cut.apply_mask(&mask);
            let whole = Region::new(pixels.width(), pixels.height());
            Layer::new(whole, cut, Way::Over).onto(pixels, whole, whole);
        }
    }
}

fn draw_picture(pixels: &mut Pixmap, picture: &Pixmap, area: Area, place: Transform) {
    let whole = Region::new(pixels.width(), pixels.height());
    if !place.has_skew() {
        let area = part::moved(area, place);
        if let Some(layer) = fit::into_area(picture, area, whole) {
            layer.onto(pixels, whole, whole);
        }
        return;
    }
    // Turning alone would leave out pixels of a large picture, so it gets its final size first.
    let size = place.get_scale();
    let side = |length: f32, size: f32, old: u32| (length * size).round().clamp(1.0, old as f32);
    let small = Area {
        x: 0.0,
        y: 0.0,
        width: side(area.width, size.0, picture.width()),
        height: side(area.height, size.1, picture.height()),
    };
    let Some(small) = fit::part(picture, small, Region::around(small)) else {
        return;
    };
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    let (width, height) = (small.width() as f32, small.height() as f32);
    let place = place
        .pre_translate(area.x, area.y)
        .pre_scale(area.width / width, area.height / height);
    pixels.draw_pixmap(0, 0, small.as_ref(), &paint, place, None);
}

fn paint(Color(red, green, blue): Color, cover: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, (part::share(cover) * 255.0).round() as u8);
    paint
}
