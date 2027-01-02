//! Words or a small picture over the picture, such as the name of who made it.

use super::{Size, sane};
use crate::draw::Letters;
use crate::mark::Style;
use crate::pixels::{put_over, resized};
use crate::sheet::Watermark;
use openctrl_core::editor::{Color, Corner, Point, Tool};
use tiny_skia::Pixmap;

/// Between it and the edges of the picture, in points.
const ROOM: f32 = 16.0;
/// It never takes more than this part of the width and of the height.
const MOST: f32 = 0.9;

pub(super) fn stamp(picture: &mut Pixmap, watermark: &Watermark, size: Size, letters: &Letters) {
    let see_through = sane(watermark.see_through, 0.0, 1.0);
    let high = sane(watermark.size, 4.0, 1_000.0);
    if let Some(stamp) = &watermark.picture {
        stamp_picture(
            picture,
            &stamp.0,
            watermark.corner,
            size.points(high),
            1.0 - see_through,
            size,
        );
        return;
    }
    let words = watermark.words.trim();
    if words.is_empty() {
        return;
    }
    let scale = size.points(1.0);
    let style = Style {
        words: words.to_owned(),
        size: high,
        bold: true,
        see_through,
        ..Style::of(Tool::Text)
    };
    let measured = letters.size(&style, scale, None);
    let fits = fitting(picture, measured);
    let style = Style {
        size: high * fits,
        ..style
    };
    let wide = (measured.0 * fits, measured.1 * fits);
    let at = place(picture, wide, watermark.corner, size);
    let style = Style {
        color: readable(picture, at, wide),
        ..style
    };
    letters.write(picture, words, &style, at, scale);
}

fn stamp_picture(
    picture: &mut Pixmap,
    stamp: &Pixmap,
    corner: Corner,
    high: f32,
    strength: f32,
    size: Size,
) {
    let wide = high * stamp.width() as f32 / stamp.height() as f32;
    let fits = fitting(picture, (wide, high));
    let pixels = |side: f32| ((side * fits).round() as u32).max(1);
    let Some(stamp) = resized(stamp, pixels(wide), pixels(high)) else {
        return;
    };
    let at = place(
        picture,
        (stamp.width() as f32, stamp.height() as f32),
        corner,
        size,
    );
    let at = (
        at.x.round().max(0.0) as usize,
        at.y.round().max(0.0) as usize,
    );
    put_over(&stamp, (0, 0), picture, at, strength);
}

/// How much smaller it has to be to fit into the picture.
fn fitting(picture: &Pixmap, (wide, high): (f32, f32)) -> f32 {
    let across = picture.width() as f32 * MOST / wide.max(1.0);
    across
        .min(picture.height() as f32 * MOST / high.max(1.0))
        .min(1.0)
}

fn place(picture: &Pixmap, (wide, high): (f32, f32), corner: Corner, size: Size) -> Point {
    let free = (
        picture.width() as f32 - wide,
        picture.height() as f32 - high,
    );
    // In a small picture there is less room, and then it is the same on both sides.
    let room = |free: f32| size.points(ROOM).min(free / 2.0).max(0.0);
    let (near_x, near_y) = (room(free.0), room(free.1));
    let (far_x, far_y) = (free.0 - near_x, free.1 - near_y);
    let (x, y) = match corner {
        Corner::TopLeft => (near_x, near_y),
        Corner::TopRight => (far_x, near_y),
        Corner::BottomLeft => (near_x, far_y),
        Corner::BottomRight => (far_x, far_y),
        Corner::Middle => (free.0 / 2.0, free.1 / 2.0),
    };
    Point { x, y }
}

/// Dark words on what is bright, and white ones on what is dark.
fn readable(picture: &Pixmap, at: Point, (wide, high): (f32, f32)) -> Color {
    // A few places say enough, and they are the same ones in every size.
    const PLACES: u32 = 12;
    let mut sum = 0.0;
    for number in 0..PLACES * PLACES {
        let part = |number: u32| (number as f32 + 0.5) / PLACES as f32;
        let x = at.x + wide * part(number % PLACES);
        let y = at.y + high * part(number / PLACES);
        let pixel = picture.pixel(x.max(0.0) as u32, y.max(0.0) as u32);
        // What one sees through lies on white most of the time.
        sum += pixel.map_or(255.0, |pixel| {
            let cells = [pixel.red(), pixel.green(), pixel.blue()].map(f32::from);
            let bright = 0.299 * cells[0] + 0.587 * cells[1] + 0.114 * cells[2];
            bright + 255.0 - f32::from(pixel.alpha())
        });
    }
    if sum / (PLACES * PLACES) as f32 > 115.0 {
        Color::INK
    } else {
        Color::WHITE
    }
}
