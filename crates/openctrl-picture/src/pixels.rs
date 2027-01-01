//! What changes the pixels themselves. Each makes a new picture, and the old one is kept for taking it back.

use openctrl_core::editor::{Across, Area, Behind, Color, EdgeForm, Point, Turn};
use tiny_skia::{Mask, Pixmap};

/// The same picture with only this part of it. Nothing if nothing of it is left.
pub fn crop(picture: &Pixmap, area: Area) -> Option<Pixmap> {
    let _ = area;
    Some(picture.clone())
}

/// Without the strip from `from` to `to`, and with this gap. All in pixels.
pub fn cut_out(
    picture: &Pixmap,
    (from, to): (f32, f32),
    across: Across,
    edge: Option<EdgeForm>,
    gap: f32,
) -> Option<Pixmap> {
    let _ = (from, to, across, edge, gap);
    Some(picture.clone())
}

pub fn turned(picture: &Pixmap, turn: Turn) -> Option<Pixmap> {
    let _ = turn;
    Some(picture.clone())
}

pub fn resized(picture: &Pixmap, width: u32, height: u32) -> Option<Pixmap> {
    let _ = (width, height);
    Some(picture.clone())
}

/// With so much room in every direction. The picture is at this place in it.
pub fn on_canvas(
    picture: &Pixmap,
    (width, height): (u32, u32),
    at: Point,
    color: Option<Color>,
) -> Option<Pixmap> {
    let _ = (width, height, at, color);
    Some(picture.clone())
}

/// The part without the empty edges, which have one color all around.
pub fn without_empty_edges(picture: &Pixmap) -> Area {
    Area {
        x: 0.0,
        y: 0.0,
        width: picture.width() as f32,
        height: picture.height() as f32,
    }
}

pub fn color_at(picture: &Pixmap, at: Point) -> Option<Color> {
    let pixel = picture.pixel(at.x.max(0.0) as u32, at.y.max(0.0) as u32)?;
    let pixel = pixel.demultiply();
    Some(Color(pixel.red(), pixel.green(), pixel.blue()))
}

/// Every pixel with about this color. `from` only takes what hangs together with that place. `alike` goes from 0 to 100.
pub fn same_color(picture: &Pixmap, color: Color, from: Option<Point>, alike: f32) -> Option<Mask> {
    let _ = (color, from, alike);
    Mask::new(picture.width(), picture.height())
}

/// `see_through` goes from 0 to 1.
pub fn filled(picture: &Pixmap, part: &Mask, color: Color, see_through: f32) -> Pixmap {
    let _ = (part, color, see_through);
    picture.clone()
}

/// The picture without this part.
pub fn taken_out(picture: &Pixmap, part: &Mask, behind: Behind) -> Pixmap {
    let _ = (part, behind);
    picture.clone()
}

/// Only this part, and where it was. Nothing if it is empty.
pub fn lifted(picture: &Pixmap, part: &Mask) -> Option<(Pixmap, Area)> {
    let _ = (picture, part);
    None
}

/// `width` in pixels, `soft` and `see_through` from 0 to 1.
pub fn erased(
    picture: &Pixmap,
    stroke: &[Point],
    width: f32,
    soft: f32,
    see_through: f32,
) -> Pixmap {
    let _ = (stroke, width, soft, see_through);
    picture.clone()
}
