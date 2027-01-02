//! What lies behind the finished picture: its shadow, and the background.

use super::places::shadow;
use super::{Places, Size, sane};
use crate::pixels::bands::in_bands;
use crate::pixels::blur::Plane;
use crate::pixels::size::Beyond;
use crate::pixels::{laid_over, new_picture, put_over};
use crate::sheet::Whole;
use openctrl_core::editor::Color;
use tiny_skia::{ColorU8, Pixmap};

pub(super) fn lay(picture: Pixmap, whole: &Whole, places: &Places, size: Size) -> Pixmap {
    if whole.shadow.is_none() && whole.background.is_none() {
        return picture;
    }
    // The sheet itself has to lie where the layout says. Rounding its border and its room one by one could miss that by a pixel.
    let border = size.pixels(places.border);
    let begin = |room: f32| size.pixels(room + places.border).saturating_sub(border);
    let at = (begin(places.at.0), begin(places.at.1));
    // As big as the layout says. But a rounding must not cut off the last row of what is drawn.
    let width = size
        .pixels(places.all.0)
        .max(at.0 + picture.width() as usize) as u32;
    let height = size
        .pixels(places.all.1)
        .max(at.1 + picture.height() as usize) as u32;
    let Some(mut new) = new_picture(width, height) else {
        return picture;
    };
    if let Some(Color(red, green, blue)) = whole.background.map(|background| background.color) {
        new.fill(tiny_skia::Color::from_rgba8(red, green, blue, 255));
    }
    if let Some(falls) = &whole.shadow {
        let (distance, soft) = shadow(falls);
        let dark = sane(falls.dark, 0.0, 1.0);
        let down = at.1 + size.points(distance).round() as usize;
        let shade = Plane::placed(&picture, (width, height), (at.0, down));
        let shade = shade.blurred(size.points(soft) / 2.0, Beyond::IsEmpty);
        darken(&mut new, &shade, dark);
    }
    put_over(&picture, (0, 0), &mut new, at, 1.0);
    new
}

fn darken(picture: &mut Pixmap, shade: &Plane, dark: f32) {
    let Color(red, green, blue) = Color::INK;
    let width = picture.width() as usize;
    // One for each strength, because there are only so few.
    let strengths: Vec<_> = (0..=255_u8)
        .map(|alpha| ColorU8::from_rgba(red, green, blue, alpha).premultiply())
        .collect();
    in_bands(picture.pixels_mut(), width, |first, rows| {
        for (number, pixel) in rows.iter_mut().enumerate() {
            let alpha = shade.at(first * width + number) * dark + 0.5;
            *pixel = laid_over(strengths[alpha as usize], *pixel);
        }
    });
}
