//! Everything is dark except what somebody should look at.

use crate::pixels::bands::in_bands;
use crate::pixels::edge::smooth;
use crate::pixels::sane;
use crate::pixels::size::{Beyond, Taps, bytes};
use crate::sheet::{Sheet, Spotlight};
use openctrl_core::editor::{Area, Color, Point};
use tiny_skia::Pixmap;

mod hidden;

/// In points: how soft the edge is, the room between a box and its light, and how round the corners of the light are.
const SOFT: f32 = 10.0;
const ROOM: f32 = 6.0;
const ROUND: f32 = 10.0;
/// Almost black, as the darkest color of the design.
const DARK: Color = Color::INK;

/// `picture` is what can be seen now, and `full` the same in the full size. What gets bigger comes from there, so that it is sharp.
pub(super) fn shine(picture: &mut Pixmap, full: &Pixmap, spotlight: &Spotlight, sheet: &Sheet) {
    let size = (full.width() as f32, full.height() as f32);
    let scale = sane(sheet.scale, 0.5, 8.0);
    let light = Light::new(spotlight, size, scale);
    let zoom = picture.width() as f32 / size.0;
    let bigger = (light.bigger > 1.0)
        .then(|| light.enlarged(full, sheet, zoom))
        .flatten();
    let dark = sane(spotlight.dark, 0.0, 1.0);
    let Color(red, green, blue) = DARK;
    let shade = [red, green, blue].map(f32::from);
    let width = picture.width() as usize;
    in_bands(picture.data_mut(), width * 4, |first, rows| {
        for (number, row) in rows.chunks_exact_mut(width * 4).enumerate() {
            let line = first + number;
            let y = (line as f32 + 0.5) / zoom;
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let lit = light.at(Point {
                    x: (x as f32 + 0.5) / zoom,
                    y,
                });
                let is = pixel.map(f32::from);
                let alpha = is[3];
                let darker = |channel: usize| {
                    is[channel] + (shade[channel] * alpha / 255.0 - is[channel]) * dark
                };
                let darker = [darker(0), darker(1), darker(2), alpha];
                let bright = bigger.as_ref().and_then(|bigger| bigger.at(x, line));
                let bright = bright.map_or(is, |pixel| pixel.map(f32::from));
                *pixel = bytes(
                    [0, 1, 2, 3].map(|cell| darker[cell] + (bright[cell] - darker[cell]) * lit),
                );
            }
        }
    });
}

/// Where it is bright, in pixels of the picture.
struct Light {
    /// What is shown.
    from: Area,
    /// Where it is shown: the same, or bigger around the same middle.
    to: Area,
    round: bool,
    bigger: f32,
    soft: f32,
    corner: f32,
}

impl Light {
    fn new(spotlight: &Spotlight, (width, height): (f32, f32), scale: f32) -> Light {
        let all = Area {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        let on = Some(spotlight.area).filter(|area| {
            let numbers = [area.x, area.y, area.width, area.height];
            numbers.iter().all(|number| number.is_finite()) && area.shared_with(&all).is_some()
        });
        // Without a place it shines on the middle, so that one sees what it does.
        let middle = Area {
            x: width / 4.0,
            y: height / 4.0,
            width: width / 2.0,
            height: height / 2.0,
        };
        let on = on.unwrap_or(middle);
        let from = if spotlight.round {
            // So that the corners of the box are inside, too.
            let more = (std::f32::consts::SQRT_2 - 1.0) / 2.0;
            let (x, y) = (on.width * more, on.height * more);
            Area {
                x: on.x - x,
                y: on.y - y,
                width: on.width + 2.0 * x,
                height: on.height + 2.0 * y,
            }
            .grown(ROOM * scale / 2.0)
        } else {
            on.grown(ROOM * scale)
        };
        let bigger = sane(spotlight.bigger, 1.0, 8.0);
        let middle = from.center();
        let mut to = Area {
            x: middle.x - from.width * bigger / 2.0,
            y: middle.y - from.height * bigger / 2.0,
            width: from.width * bigger,
            height: from.height * bigger,
        };
        if bigger > 1.0 {
            // What is shown stays in the picture, as long as it fits. Only the room around it may go beyond.
            let (x, y) = ((on.x - from.x) * bigger, (on.y - from.y) * bigger);
            to.x = to.x.min(width - to.width + x).max(-x);
            to.y = to.y.min(height - to.height + y).max(-y);
        }
        let shorter = to.width.min(to.height);
        Light {
            from,
            to,
            round: spotlight.round,
            bigger,
            soft: (SOFT * scale).min(shorter * 0.3).max(1.0),
            corner: (ROUND * scale).min(shorter / 2.0),
        }
    }

    /// From 0 in the dark to 1.
    fn at(&self, place: Point) -> f32 {
        let middle = self.to.center();
        let (x, y) = ((place.x - middle.x).abs(), (place.y - middle.y).abs());
        let (wide, high) = (self.to.width / 2.0, self.to.height / 2.0);
        // How far outside of the edge. Less than nothing is inside.
        let outside = if self.round {
            let far = (x / wide).hypot(y / high);
            // So long is the way to the edge in this direction.
            let slope = (x / (wide * wide))
                .hypot(y / (high * high))
                .max(f32::MIN_POSITIVE);
            if far > 0.0 {
                (far - 1.0) * far / slope
            } else {
                -wide.min(high)
            }
        } else {
            let (x, y) = (x - wide + self.corner, y - high + self.corner);
            x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - self.corner
        };
        1.0 - smooth(outside / self.soft + 0.5)
    }

    /// What is shown bigger, in the pixels of the finished picture.
    fn enlarged(&self, full: &Pixmap, sheet: &Sheet, zoom: f32) -> Option<Bigger> {
        // What is hidden has to be hidden here as well, because the mark that hides it stays where it is.
        let covered = hidden::covered(full, sheet, &self.from);
        let full = covered.as_ref().unwrap_or(full);
        let edge = self.soft;
        let begin = |place: f32| ((place - edge) * zoom).floor().max(0.0) as usize;
        let end = |place: f32, all: u32| {
            ((place + edge) * zoom).ceil().min(all as f32 * zoom + 1.0) as usize
        };
        let (left, top) = (begin(self.to.x), begin(self.to.y));
        let width = end(self.to.right(), full.width()).checked_sub(left)?;
        let height = end(self.to.bottom(), full.height()).checked_sub(top)?;
        let mut picture = crate::pixels::new_picture(width as u32, height as u32)?;
        let step = 1.0 / (self.bigger * zoom);
        let taps = |first: usize, count: usize, to: f32, from: f32, all: u32| {
            let mut taps = Taps::with_room(count);
            for place in first..first + count {
                let center = from + ((place as f32 + 0.5) / zoom - to) / self.bigger - 0.5;
                taps.add(all as usize, center, step, Beyond::IsLikeTheEdge);
            }
            taps
        };
        let across = taps(left, width, self.to.x, self.from.x, full.width());
        let down = taps(top, height, self.to.y, self.from.y, full.height());
        let old_row = full.width() as usize * 4;
        in_bands(picture.data_mut(), width * 4, |first, rows| {
            let mut sum = vec![0.0; old_row];
            for (number, row) in rows.chunks_exact_mut(width * 4).enumerate() {
                down.add_rows(first + number, full.data(), old_row, &mut sum);
                for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                    *pixel = bytes(across.add_pixels(x, &sum));
                }
            }
        });
        Some(Bigger { left, top, picture })
    }
}

struct Bigger {
    left: usize,
    top: usize,
    picture: Pixmap,
}

impl Bigger {
    fn at(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        let (x, y) = (x.checked_sub(self.left)?, y.checked_sub(self.top)?);
        let width = self.picture.width() as usize;
        let pixels = self.picture.data().as_chunks::<4>().0;
        (x < width)
            .then(|| pixels.get(y * width + x).copied())
            .flatten()
    }
}
