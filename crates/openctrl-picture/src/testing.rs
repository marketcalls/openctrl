//! What several tests of this crate need: small pictures, and a look at their pixels.

use crate::sheet::{About, NotRead, Sheet, Whole};
use openctrl_core::editor::{Area, Color};
use std::sync::Arc;
use tiny_skia::{Pixmap, PremultipliedColorU8};

pub(crate) const SEEN_THROUGH: [u8; 4] = [0, 0, 0, 0];

pub(crate) fn opaque(color: Color) -> [u8; 4] {
    [color.0, color.1, color.2, 255]
}

/// Draws a picture by asking for the color of each place.
pub(crate) fn picture(width: u32, height: u32, color: impl Fn(u32, u32) -> Color) -> Pixmap {
    let mut new = Pixmap::new(width, height).unwrap();
    for (index, pixel) in new.pixels_mut().iter_mut().enumerate() {
        let Color(red, green, blue) = color(index as u32 % width, index as u32 / width);
        *pixel = PremultipliedColorU8::from_rgba(red, green, blue, 255).unwrap();
    }
    new
}

pub(crate) fn plain(width: u32, height: u32, color: Color) -> Pixmap {
    picture(width, height, |_, _| color)
}

pub(crate) fn at(picture: &Pixmap, x: u32, y: u32) -> [u8; 4] {
    let pixel = picture.pixel(x, y).unwrap();
    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]
}

pub(crate) fn size(picture: &Pixmap) -> (u32, u32) {
    (picture.width(), picture.height())
}

pub(crate) fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

/// How far two colors are from each other, by the channel that differs most.
pub(crate) fn apart(one: [u8; 4], other: [u8; 4]) -> u8 {
    let channels = one.iter().zip(other);
    channels
        .map(|(one, other)| one.abs_diff(other))
        .max()
        .unwrap()
}

/// What no picture may have: a color that is stronger than what can be seen of it.
pub(crate) fn is_sound(picture: &Pixmap) -> bool {
    let pixels = picture.pixels().iter();
    let mut strongest = pixels.map(|p| (p.red().max(p.green()).max(p.blue()), p.alpha()));
    strongest.all(|(color, alpha)| color <= alpha)
}

/// How far two pictures of the same size are from each other, as the mean of all channels.
pub(crate) fn difference(one: &Pixmap, other: &Pixmap) -> f32 {
    assert_eq!(size(one), size(other));
    let cells = one.data().iter().zip(other.data());
    let sum: u64 = cells
        .map(|(one, other)| u64::from(one.abs_diff(*other)))
        .sum();
    sum as f32 / one.data().len() as f32
}

/// A picture without any marks.
pub(crate) fn sheet(ground: Pixmap, scale: f32, whole: Whole) -> Sheet {
    let about = About {
        app: "Lakeside cabins".to_owned(),
        title: "Book a cabin".to_owned(),
        taken: [2027, 6, 12, 10, 42, 7],
        unread: None,
    };
    Sheet {
        ground: Arc::new(ground),
        scale,
        things: Arc::new([]),
        marks: Vec::new(),
        whole,
        about: Arc::new(about),
    }
}

/// Keeps the pictures beside a text, as the library does it in files.
#[derive(Default)]
pub(crate) struct Beside(Vec<Arc<Pixmap>>);

impl Beside {
    pub(crate) fn write(&mut self, sheet: &Sheet) -> String {
        sheet.as_text(&mut |picture| {
            self.0.push(picture.clone());
            format!("p{}", self.0.len())
        })
    }

    pub(crate) fn read(&self, text: &str) -> Result<Sheet, NotRead> {
        Sheet::read(text, &mut |name| {
            let number: usize = name.strip_prefix('p')?.parse().ok()?;
            self.0.get(number.checked_sub(1)?).cloned()
        })
    }
}

/// Also every pixel of the pictures that belong to it.
#[track_caller]
fn same(one: &Sheet, other: &Sheet) {
    assert_eq!(one.ground.data(), other.ground.data());
    assert_eq!((one.scale, &one.things), (other.scale, &other.things));
    assert_eq!((&one.about, &one.marks), (&other.about, &other.marks));
    let apart = |sheet: &Sheet| {
        let mut whole = sheet.whole.clone();
        let watermark = whole.watermark.as_mut();
        let picture = watermark.and_then(|it| it.picture.take());
        (whole, picture.map(|it| it.0.data().to_vec()))
    };
    assert_eq!(apart(one), apart(other));
}

#[track_caller]
pub(crate) fn comes_back(sheet: &Sheet) -> String {
    let mut beside = Beside::default();
    let text = beside.write(sheet);
    same(&beside.read(&text).unwrap(), sheet);
    text
}
