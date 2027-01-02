//! A picture as the system gives it, and where the things of the screen are in it.

use crate::editor::Area;
use crate::screen::Place;
use png::{BitDepth, ColorType, Compression, Encoder};
use std::fmt;

/// Straight from the screen. Four bytes for each pixel: red, green, blue, and how much it covers.
#[derive(Clone, PartialEq)]
pub struct Shot {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// One for each display that is in it, the most important one first. Displays can show the same point with a different number
    /// of pixels.
    pub parts: Vec<Part>,
}

/// What one display shows of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// On the screen.
    pub place: Place,
    /// Where its top left is in the picture, in pixels.
    pub left: u32,
    pub top: u32,
    /// Pixels for one point.
    pub scale: f32,
}

impl fmt::Debug for Shot {
    /// What was on the screen belongs into no log.
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "Shot({} x {}, {} parts)",
            self.width,
            self.height,
            self.parts.len()
        )
    }
}

impl Part {
    /// In pixels of the picture, also if it is outside of this part.
    fn area_of(&self, place: Place) -> Area {
        Area {
            x: self.left as f32 + (place.x - self.place.x) * self.scale,
            y: self.top as f32 + (place.y - self.place.y) * self.scale,
            width: place.width * self.scale,
            height: place.height * self.scale,
        }
    }
}

impl Shot {
    /// Of one window or area on one display. Nothing if the numbers do not fit together.
    pub fn of_one(
        (width, height): (u32, u32),
        rgba: Vec<u8>,
        place: Place,
        scale: f32,
    ) -> Option<Shot> {
        let part = Part {
            place,
            left: 0,
            top: 0,
            scale,
        };
        Shot::of_several((width, height), rgba, vec![part])
    }

    pub fn of_several(
        (width, height): (u32, u32),
        rgba: Vec<u8>,
        parts: Vec<Part>,
    ) -> Option<Shot> {
        let bytes = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        let makes_sense = |it: &Part| it.scale.is_finite() && it.scale > 0.0;
        let is_whole = bytes > 0 && bytes == rgba.len();
        (is_whole && !parts.is_empty() && parts.iter().all(makes_sense)).then_some(Shot {
            width,
            height,
            rgba,
            parts,
        })
    }

    /// As a file, with every pixel as it is. Nothing if the numbers do not fit together.
    pub fn to_png(&self) -> Option<Vec<u8>> {
        let mut file = Vec::new();
        let mut encoder = Encoder::new(&mut file, self.width, self.height);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);
        // Somebody waits for it.
        encoder.set_compression(Compression::Fast);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(&self.rgba).ok()?;
        writer.finish().ok()?;
        Some(file)
    }

    pub fn scale(&self) -> f32 {
        self.parts.first().map_or(1.0, |it| it.scale)
    }

    /// As if the whole picture had the scale of its first part. So a place in it is a pixel, times the scale.
    pub fn place(&self) -> Place {
        let Some(first) = self.parts.first() else {
            return Place::default();
        };
        Place {
            x: first.place.x - first.left as f32 / first.scale,
            y: first.place.y - first.top as f32 / first.scale,
            width: self.width as f32 / first.scale,
            height: self.height as f32 / first.scale,
        }
    }

    /// What the picture shows of this place on the screen, in the points of the picture. Nothing if it is not in it.
    pub fn shows(&self, place: Place) -> Option<Place> {
        let (part, _) = self
            .parts
            .iter()
            .filter_map(|it| Some((it, shared(it.place, place)?)))
            .max_by(|(_, a), (_, b)| size(*a).total_cmp(&size(*b)))?;
        let seen = part.area_of(shared(part.place, place)?);
        let (whole, scale) = (self.place(), self.scale());
        let in_points = Place {
            x: whole.x + seen.x / scale,
            y: whole.y + seen.y / scale,
            width: seen.width / scale,
            height: seen.height / scale,
        };
        shared(whole, in_points)
    }

    /// Only this part of the screen, in whole pixels. Nothing if the picture does not show it.
    pub fn cut_to(&self, place: Place) -> Option<Shot> {
        let (whole, scale) = (self.place(), self.scale());
        let wanted = self.shows(place)?;
        // What is a little beside a pixel because of the rounding is that pixel.
        let pixel =
            |points: f32, most: u32| (points * scale).round().clamp(0.0, most as f32) as u32;
        let (left, top) = (
            pixel(wanted.x - whole.x, self.width),
            pixel(wanted.y - whole.y, self.height),
        );
        let right = pixel(wanted.x + wanted.width - whole.x, self.width);
        let bottom = pixel(wanted.y + wanted.height - whole.y, self.height);
        let (width, height) = (right.checked_sub(left)?, bottom.checked_sub(top)?);
        let line = self.width as usize * 4;
        let rows = self.rgba.chunks_exact(line).skip(top as usize);
        let rows = rows.take(height as usize);
        let rgba = rows.flat_map(|row| &row[left as usize * 4..right as usize * 4]);
        let place = Place {
            x: whole.x + left as f32 / scale,
            y: whole.y + top as f32 / scale,
            width: width as f32 / scale,
            height: height as f32 / scale,
        };
        Shot::of_one((width, height), rgba.copied().collect(), place, scale)
    }
}

/// What both have. Nothing if they do not touch, or if a number makes no sense.
pub(super) fn shared(a: Place, b: Place) -> Option<Place> {
    let makes_sense = |it: Place| {
        [it.x, it.y, it.width, it.height]
            .iter()
            .all(|it| it.is_finite())
    };
    if !makes_sense(a) || !makes_sense(b) {
        return None;
    }
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let width = (a.x + a.width).min(b.x + b.width) - x;
    let height = (a.y + a.height).min(b.y + b.height) - y;
    (width > 0.0 && height > 0.0).then_some(Place {
        x,
        y,
        width,
        height,
    })
}

pub(super) fn size(place: Place) -> f32 {
    place.width * place.height
}

/// The same with so much more on every side.
pub(super) fn grown(place: Place, by: f32) -> Place {
    Place {
        x: place.x - by,
        y: place.y - by,
        width: place.width + 2.0 * by,
        height: place.height + 2.0 * by,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    /// Each pixel says where it is.
    fn shot(width: u32, height: u32, place: Place, scale: f32) -> Shot {
        let pixels = (0..height).flat_map(|y| (0..width).map(move |x| [x as u8, y as u8, 0, 255]));
        Shot::of_one((width, height), pixels.flatten().collect(), place, scale).unwrap()
    }

    #[test]
    fn a_file_has_every_pixel() {
        let all = shot(30, 20, place(0.0, 0.0, 30.0, 20.0), 1.0);
        let file = all.to_png().unwrap();
        let read = crate::pixels::Pixels::read(&file).unwrap();
        assert_eq!((read.width, read.height, read.bytes), (30, 20, all.rgba));
    }

    #[test]
    fn a_part_is_cut_out_at_every_scale() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let pixels = |points: f32| (points * scale) as u32;
            let whole = place(-200.0, 40.0, 100.0, 80.0);
            let all = shot(pixels(100.0), pixels(80.0), whole, scale);
            assert_eq!(all.place(), whole);
            let part = all.cut_to(place(-180.0, 60.0, 40.0, 20.0)).unwrap();
            assert_eq!(
                (part.width, part.height),
                (pixels(40.0), pixels(20.0)),
                "{scale}"
            );
            assert_eq!(part.place(), place(-180.0, 60.0, 40.0, 20.0), "{scale}");
            assert_eq!(part.rgba[..2], [pixels(20.0) as u8, pixels(20.0) as u8]);
            // More than there is.
            let all_again = all.cut_to(place(-1000.0, -1000.0, 9000.0, 9000.0)).unwrap();
            assert!(all_again == all, "{scale}");
            assert_eq!(all.cut_to(place(500.0, 60.0, 40.0, 20.0)), None);
            assert_eq!(all.cut_to(place(-180.0, 60.0, 0.0, 20.0)), None);
            assert_eq!(all.cut_to(place(f32::NAN, 60.0, 9.0, 20.0)), None);
        }
    }

    /// The second display stands at the left, has fewer pixels for a point, and begins lower.
    #[test]
    fn a_place_is_found_on_displays_with_different_scales() {
        let parts = vec![
            Part {
                place: place(0.0, 0.0, 100.0, 50.0),
                left: 80,
                top: 0,
                scale: 2.0,
            },
            Part {
                place: place(-80.0, 20.0, 80.0, 60.0),
                left: 0,
                top: 40,
                scale: 1.0,
            },
        ];
        let rgba = vec![0; 280 * 100 * 4];
        let shot = Shot::of_several((280, 100), rgba, parts).unwrap();
        assert_eq!(shot.place(), place(-40.0, 0.0, 140.0, 50.0));
        assert_eq!(
            shot.shows(place(10.0, 10.0, 20.0, 5.0)),
            Some(place(10.0, 10.0, 20.0, 5.0))
        );
        // At pixel 10, 50 of the picture, and 30 pixels wide.
        assert_eq!(
            shot.shows(place(-70.0, 30.0, 30.0, 10.0)),
            Some(place(-35.0, 25.0, 15.0, 5.0))
        );
        // On both. The larger part counts.
        let over_both = shot.shows(place(-30.0, 30.0, 40.0, 10.0)).unwrap();
        assert_eq!(over_both, place(-15.0, 25.0, 15.0, 5.0));
        assert_eq!(shot.shows(place(300.0, 0.0, 5.0, 5.0)), None);
    }

    #[test]
    fn a_picture_that_cannot_be_is_none() {
        let whole = place(0.0, 0.0, 2.0, 2.0);
        assert!(Shot::of_one((2, 2), vec![0; 16], whole, 1.0).is_some());
        assert!(Shot::of_one((2, 2), vec![0; 15], whole, 1.0).is_none());
        assert!(Shot::of_one((0, 2), vec![], whole, 1.0).is_none());
        assert!(Shot::of_one((2, 2), vec![0; 16], whole, 0.0).is_none());
        assert!(Shot::of_one((2, 2), vec![0; 16], whole, f32::NAN).is_none());
        assert!(Shot::of_one((u32::MAX, u32::MAX), vec![], whole, 1.0).is_none());
        assert!(Shot::of_several((2, 2), vec![0; 16], vec![]).is_none());
    }
}
