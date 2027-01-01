//! Curls a corner of the picture as a page that somebody begins to turn: it goes up around a roll, and its white back falls over the
//! picture.

use super::sane;
use crate::pixels::bands::in_bands;
use crate::pixels::edge::smooth;
use crate::pixels::size::bytes;
use crate::sheet::Curl;
use openctrl_core::editor::Corner;
use std::f32::consts::PI;
use tiny_skia::Pixmap;

/// A page never curls evenly, so it goes a little further along the edge above or below than along the one at the side.
const ALONG: f32 = 1.08;
const UPWARDS: f32 = 0.86;
/// How thick the roll is, as a part of the way from the corner to where the page begins to rise.
const ROLL: f32 = 0.17;
/// How dark its shadow is.
const SHADOW: f32 = 0.3;
const PAPER: [f32; 3] = [250.0, 249.0, 247.0];

pub(super) fn curl(picture: &mut Pixmap, curl: &Curl) {
    let page = picture.clone();
    let Some(roll) = Roll::new(&page, curl) else {
        return;
    };
    let width = page.width() as usize;
    in_bands(picture.data_mut(), width * 4, |first, rows| {
        for (number, row) in rows.chunks_exact_mut(width * 4).enumerate() {
            let down = roll.down(first + number);
            if down > roll.reach.1 {
                continue;
            }
            let (from, to) = roll.columns();
            let pixels = row.as_chunks_mut::<4>().0[from..to].iter_mut();
            for (column, pixel) in pixels.enumerate() {
                *pixel = bytes(roll.smooth_color((roll.across(from + column), down)));
            }
        }
    });
}

/// All places are counted from the corner into the picture, so each corner looks the same.
struct Roll<'a> {
    page: &'a Pixmap,
    right: bool,
    bottom: bool,
    /// The way from the corner into the picture on which the page rolls, one pixel long.
    way: (f32, f32),
    /// So far on this way the page begins to rise.
    rises: f32,
    thick: f32,
    /// Further from the corner nothing changes.
    reach: (f32, f32),
}

impl Roll<'_> {
    fn new<'a>(page: &'a Pixmap, curl: &Curl) -> Option<Roll<'a>> {
        let size = sane(curl.size, 0.0, 1.0);
        let (width, height) = (page.width() as f32, page.height() as f32);
        let long = width.max(height) * size;
        let across = (long * ALONG).min(width * 0.95);
        let up = (long * UPWARDS).min(height * 0.95);
        if across < 4.0 || up < 4.0 {
            return None;
        }
        let steep = (1.0 / across).hypot(1.0 / up);
        let (right, bottom) = match curl.corner {
            Corner::TopLeft => (false, false),
            Corner::TopRight => (true, false),
            Corner::BottomLeft => (false, true),
            Corner::BottomRight | Corner::Middle => (true, true),
        };
        Some(Roll {
            page,
            right,
            bottom,
            way: (1.0 / across / steep, 1.0 / up / steep),
            rises: 1.0 / steep,
            thick: ROLL / steep,
            reach: (across * 2.5, up * 2.5),
        })
    }

    /// How far a row is from the corner.
    fn down(&self, row: usize) -> f32 {
        let row = row as f32 + 0.5;
        if self.bottom {
            self.page.height() as f32 - row
        } else {
            row
        }
    }

    /// How far a column is from the corner.
    fn across(&self, column: usize) -> f32 {
        let column = column as f32 + 0.5;
        if self.right {
            self.page.width() as f32 - column
        } else {
            column
        }
    }

    /// The columns that it can reach.
    fn columns(&self) -> (usize, usize) {
        let width = self.page.width() as usize;
        let reach = (self.reach.0.ceil() as usize).min(width);
        if self.right {
            (width - reach, width)
        } else {
            (0, reach)
        }
    }

    /// How far a place is beyond the line on which the page rises, towards the corner.
    fn beyond(&self, place: (f32, f32)) -> f32 {
        self.rises - place.0 * self.way.0 - place.1 * self.way.1
    }

    /// Which place of the page comes to lie here, if the page rolls so far.
    fn rolled(&self, place: (f32, f32), far: f32) -> (f32, f32) {
        (place.0 - self.way.0 * far, place.1 - self.way.1 * far)
    }

    /// Around the roll the page is squeezed together, so a pixel there shows more than one of the page.
    fn smooth_color(&self, place: (f32, f32)) -> [f32; 4] {
        const PARTS: [f32; 3] = [-1.0 / 3.0, 0.0, 1.0 / 3.0];
        let beyond = self.beyond(place);
        // Where the page lies flat, its words stay as sharp as they are.
        let back = self.rolled(place, self.thick * PI - 2.0 * beyond);
        let flat = beyond < -1.0 && nearest(back).abs() > 4.0;
        if flat || beyond > self.thick + 2.0 {
            return self.color(place);
        }
        let mut sum = [0.0; 4];
        for (right, down) in PARTS.iter().flat_map(|x| PARTS.iter().map(move |y| (x, y))) {
            let part = self.color((place.0 + right, place.1 + down));
            sum.iter_mut()
                .zip(part)
                .for_each(|(sum, cell)| *sum += cell / 9.0);
        }
        sum
    }

    fn color(&self, place: (f32, f32)) -> [f32; 4] {
        let beyond = self.beyond(place);
        let round = (beyond / self.thick).clamp(0.0, 1.0);
        let angle = round.asin();
        // The upper side of the roll and what falls back over the picture.
        let back = self.rolled(
            place,
            self.thick * (PI - angle) + (-beyond).max(0.0) - beyond,
        );
        let below = if beyond > self.thick {
            self.shadow_outside(beyond)
        } else if beyond > 0.0 {
            // The page goes up here, and turns away from the light.
            self.front(
                self.rolled(place, self.thick * angle - beyond),
                1.0 - 0.45 * round * round,
            )
        } else {
            let shade = SHADOW * (1.0 - smooth(-nearest(back) / (self.thick * 2.6)));
            self.front(place, 1.0 - shade)
        };
        // Smooth over one pixel at the edges of the page, and where the roll ends.
        let seen = (nearest(back) / 2.0 + 0.5).clamp(0.0, 1.0)
            * (self.thick - beyond + 0.5).clamp(0.0, 1.0);
        if seen <= 0.0 {
            return below;
        }
        let back_seen = seen * self.pixel(back)[3] / 255.0;
        let light = 1.0 - 0.34 * round.powi(3) - 0.07 * smooth(1.0 + beyond / (self.thick * 3.0));
        [0, 1, 2, 3].map(|cell| {
            let over = PAPER.get(cell).map_or(255.0, |paper| paper * light);
            below[cell] + (over - below[cell]) * back_seen
        })
    }

    /// A little shadow beside the roll, where the corner was.
    fn shadow_outside(&self, beyond: f32) -> [f32; 4] {
        let far = (beyond - self.thick) / (self.thick * 1.6);
        [0.0, 0.0, 0.0, 255.0 * 0.2 * (1.0 - smooth(far))]
    }

    fn front(&self, place: (f32, f32), light: f32) -> [f32; 4] {
        let [red, green, blue, alpha] = self.pixel(place);
        [red * light, green * light, blue * light, alpha]
    }

    /// The pixel of the page between its neighbors.
    fn pixel(&self, (across, down): (f32, f32)) -> [f32; 4] {
        let (width, height) = (self.page.width() as f32, self.page.height() as f32);
        let x = if self.right { width - across } else { across } - 0.5;
        let y = if self.bottom { height - down } else { down } - 0.5;
        let (x, y) = (x.clamp(0.0, width - 1.0), y.clamp(0.0, height - 1.0));
        let (left, top) = (x as usize, y as usize);
        let (right, bottom) = (
            (left + 1).min(width as usize - 1),
            (top + 1).min(height as usize - 1),
        );
        let (part_x, part_y) = (x - left as f32, y - top as f32);
        let pixels = self.page.data().as_chunks::<4>().0;
        let at = |x: usize, y: usize| pixels[y * width as usize + x].map(f32::from);
        let mix = |one: [f32; 4], other: [f32; 4], part: f32| {
            [0, 1, 2, 3].map(|cell| one[cell] + (other[cell] - one[cell]) * part)
        };
        let above = mix(at(left, top), at(right, top), part_x);
        let below = mix(at(left, bottom), at(right, bottom), part_x);
        mix(above, below, part_y)
    }
}

/// How far a place is inside of the page, at its nearer edge. Less than nothing is outside.
fn nearest((across, down): (f32, f32)) -> f32 {
    across.min(down)
}
