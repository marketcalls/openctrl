//! Where the picture of the video lies on the desk, and how large. It counts in pixels of the display, because only a picture that
//! begins at a whole pixel is sharp.

use openctrl_core::editor::Point;
use openctrl_core::film::{Kind, Recorded};

/// Around the picture and the card with the timeline, in points.
pub const SIDE: f32 = 28.0;
const TOP: f32 = 22.0;
/// Between the picture and the card.
const BETWEEN: f32 = 28.0;
pub const BELOW: f32 = 16.0;
/// How high the card with the timeline is.
pub const CARD: f32 = 178.0;
/// Of a recording that is only sound, in points.
const ONLY_SOUND: (f32, f32) = (640.0, 360.0);

/// The desk in points, and how many pixels of the display one of them has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

/// What the finished video shows, before it is made to fit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    /// In pixels of the recording.
    width: f32,
    height: f32,
    /// How many of them one point had on the screen that was recorded.
    scale: f32,
}

impl Shape {
    pub fn of(recorded: &Recorded) -> Shape {
        let (width, height) = (recorded.width as f32, recorded.height as f32);
        if recorded.kind == Kind::Sound || width < 1.0 || height < 1.0 {
            let (width, height) = ONLY_SOUND;
            let scale = 1.0;
            return Shape {
                width,
                height,
                scale,
            };
        }
        Shape {
            width,
            height,
            scale: recorded.scale.max(0.1),
        }
    }
}

/// The picture on the desk. All but the scales in whole pixels of the display, from the corner of the desk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    /// Pixels of the display for one pixel of the recording.
    zoom: f32,
    /// Of the display.
    scale: f32,
}

impl Place {
    /// As large as there is room, and never larger than it was on the screen that was recorded.
    pub fn new(room: &Room, shape: &Shape) -> Place {
        let scale = room.scale.max(0.1);
        let wide = ((room.width - 2.0 * SIDE) * scale).max(1.0);
        let high = ((room.height - TOP - BETWEEN - CARD - BELOW) * scale).max(1.0);
        let fits = (wide / shape.width).min(high / shape.height);
        let zoom = fits.min(scale / shape.scale);
        let side = |long: f32, most: f32| (long * zoom).round().clamp(1.0, most.floor().max(1.0));
        let (width, height) = (side(shape.width, wide), side(shape.height, high));
        Place {
            left: ((room.width * scale - width) / 2.0).round(),
            top: (TOP * scale + (high - height) / 2.0).round(),
            width,
            height,
            zoom,
            scale,
        }
    }

    /// In points: left, top, width and height.
    pub fn in_points(&self) -> (f32, f32, f32, f32) {
        let points = |pixels: f32| pixels / self.scale;
        (
            points(self.left),
            points(self.top),
            points(self.width),
            points(self.height),
        )
    }

    /// Where a picture of this size lies in it, in points. It keeps its form, and what is left over stays black. If it is meant for this
    /// place, each of its pixels is one of the display.
    pub fn of_picture(&self, width: u32, height: u32) -> (f32, f32, f32, f32) {
        /// Some videos only have an even number of pixels on a side.
        const A_HAIR: f32 = 2.0;
        let (width, height) = ((width as f32).max(1.0), (height as f32).max(1.0));
        let (across, down) = (self.width / width, self.height / height);
        let zoom = across.min(down);
        let over = (self.width - width, self.height - height);
        let is_exact =
            over.0 >= 0.0 && over.1 >= 0.0 && over.0.min(over.1) <= A_HAIR && zoom < 1.05;
        let zoom = if is_exact { 1.0 } else { zoom };
        let (width, height) = ((width * zoom).round(), (height * zoom).round());
        let middle = |long: f32, own: f32| ((long - own) / 2.0).floor();
        let points = |pixels: f32| pixels / self.scale;
        (
            points(self.left + middle(self.width, width)),
            points(self.top + middle(self.height, height)),
            points(width),
            points(height),
        )
    }

    /// Whether this place of the desk, in points, lies on the picture.
    pub fn has(&self, x: f32, y: f32) -> bool {
        let (left, top, width, height) = self.in_points();
        (left..left + width).contains(&x) && (top..top + height).contains(&y)
    }

    /// From points on the desk to pixels of the recording. Beyond the edge it is the edge.
    pub fn in_recording(&self, x: f32, y: f32) -> Point {
        let pixel = |points: f32, corner: f32, long: f32| {
            (points * self.scale - corner).clamp(0.0, long) / self.zoom
        };
        Point {
            x: pixel(x, self.left, self.width),
            y: pixel(y, self.top, self.height),
        }
    }

    /// And back.
    pub fn on_desk(&self, at: Point) -> (f32, f32) {
        let points = |pixel: f32, corner: f32, long: f32| {
            (corner + (pixel * self.zoom).clamp(0.0, long)) / self.scale
        };
        (
            points(at.x, self.left, self.width),
            points(at.y, self.top, self.height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESIGN: Room = Room {
        width: 1_000.0,
        height: 724.0,
        scale: 1.0,
    };

    fn shape(width: u32, height: u32, scale: f32) -> Shape {
        Shape::of(&Recorded {
            width,
            height,
            scale,
            ..Recorded::default()
        })
    }

    #[test]
    fn it_lies_where_the_design_shows_it() {
        let place = Place::new(&DESIGN, &shape(1_566, 960, 2.0));
        assert_eq!(place.in_points(), (109.0, 22.0, 783.0, 480.0));
        // A small one is not blown up, and stands in the middle.
        let place = Place::new(&DESIGN, &shape(400, 200, 1.0));
        assert_eq!(place.in_points(), (300.0, 162.0, 400.0, 200.0));
        let place = Place::new(&DESIGN, &shape(4_000, 400, 1.0));
        assert_eq!(place.in_points(), (28.0, 215.0, 944.0, 94.0));
    }

    #[test]
    fn each_of_its_pixels_is_one_of_the_display_at_every_scale() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for (width, height) in [(1_000.0, 724.0), (460.0, 424.0), (1_731.0, 1_113.0)] {
                let room = Room {
                    width,
                    height,
                    scale,
                };
                let place = Place::new(&room, &shape(2_880, 1_800, 2.0));
                let whole = [place.left, place.top, place.width, place.height];
                assert!(whole.iter().all(|it| it.fract() == 0.0), "{place:?}");
                let (left, top, wide, high) =
                    place.of_picture(place.width as u32, place.height as u32);
                let pixels = [left, top, wide, high].map(|it| it * scale);
                let same = pixels.iter().zip(whole).all(|(a, b)| (a - b).abs() < 0.01);
                assert!(same, "{pixels:?} {whole:?}");
                // A video with an even number of pixels is not stretched by one.
                let even = place.of_picture(place.width as u32 - 1, place.height as u32);
                assert!((even.2 * scale - (place.width - 1.0)).abs() < 0.01);
            }
        }
    }

    #[test]
    fn a_picture_of_another_form_is_not_stretched() {
        let place = Place::new(&DESIGN, &shape(960, 480, 1.0));
        let (_, _, wide, high) = place.of_picture(480, 480);
        assert_eq!((wide, high), (472.0, 472.0));
        let (left, top, wide, _) = place.of_picture(96, 48);
        assert_eq!(
            (left, top, wide),
            (28.0, 26.0, 944.0),
            "until the sharp one comes"
        );
    }

    #[test]
    fn a_place_goes_to_the_recording_and_back() {
        let place = Place::new(&DESIGN, &shape(1_566, 960, 2.0));
        let at = place.in_recording(109.0 + 391.5, 22.0 + 240.0);
        assert_eq!((at.x, at.y), (783.0, 480.0));
        assert_eq!(place.on_desk(at), (500.5, 262.0));
        let beyond = place.in_recording(-50.0, 9_000.0);
        assert_eq!((beyond.x, beyond.y), (0.0, 960.0));
        assert!(place.has(110.0, 23.0) && !place.has(100.0, 23.0));
    }

    /// A window can become smaller than what stands in it.
    #[test]
    fn a_window_without_room_breaks_nothing() {
        for (width, height) in [(0.0, 0.0), (30.0, 100.0), (460.0, 200.0)] {
            let room = Room {
                width,
                height,
                scale: 1.25,
            };
            let place = Place::new(&room, &shape(0, 0, 0.0));
            assert!(place.width >= 1.0 && place.height >= 1.0);
            assert!(place.in_recording(5.0, 5.0).x.is_finite());
        }
    }
}
