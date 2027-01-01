//! Where the picture lies on the desk, and how large. Everything here counts in pixels of the display, because only a picture that
//! begins at a whole pixel is sharp.

use openctrl_core::editor::{Area, Point};
use openctrl_picture::Layout;

/// Free around a picture that fits, in points.
const MARGIN: f32 = 20.0;
/// At the bottom of the desk, where its buttons are and where openctrl's own bar stands. In points.
const BOTTOM: f32 = 124.0;
/// So much of a picture always stays in view, in points. Otherwise somebody pushes it away and cannot find it any more.
const IN_VIEW: f32 = 60.0;
const SMALLEST: f32 = 0.05;
const LARGEST: f32 = 16.0;

/// The desk in points, and how many pixels of the display one of them has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
}

/// What the person sees. As long as they have not zoomed, the whole picture is in view, also in a window of another size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    zoomed: Option<Zoomed>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Zoomed {
    zoom: f32,
    /// The pixel of the finished picture in the middle of the room.
    middle: Point,
}

/// The finished picture on the desk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Pixels of the display for one pixel of the picture.
    pub zoom: f32,
    /// Its top left corner, in whole pixels of the display from that of the desk.
    pub left: f32,
    pub top: f32,
    layout: Layout,
    scale: f32,
    /// How wide and how high the desk is, in points.
    desk: (f32, f32),
}

impl Room {
    fn middle(&self) -> (f32, f32) {
        let height = (self.height - BOTTOM).max(1.0);
        (self.width * self.scale / 2.0, height * self.scale / 2.0)
    }

    /// So that all of it is in view, and never larger than it was on the screen it comes from.
    fn fits(&self, layout: &Layout, picture: f32) -> f32 {
        let space = |points: f32| ((points - 2.0 * MARGIN) * self.scale).max(1.0);
        let across = space(self.width) / layout.width.max(1.0);
        let down = space(self.height - BOTTOM) / layout.height.max(1.0);
        let as_it_was = self.scale / picture.max(0.1);
        across.min(down).min(as_it_was)
    }
}

impl View {
    /// `picture` is how many pixels a point had where the picture was taken.
    pub fn placed(&self, room: &Room, layout: &Layout, picture: f32) -> Placed {
        let (x, y) = room.middle();
        let zoom = self
            .zoomed
            .map_or_else(|| room.fits(layout, picture), |zoomed| zoomed.zoom);
        let middle = self.zoomed.map_or(
            Point {
                x: layout.width / 2.0,
                y: layout.height / 2.0,
            },
            |zoomed| zoomed.middle,
        );
        let least = IN_VIEW * room.scale;
        let held = |corner: f32, long: f32, room: f32| {
            let least = least.min(long).min(room);
            corner.max(least - long).min(room - least)
        };
        let left = held(
            x - middle.x * zoom,
            layout.width * zoom,
            room.width * room.scale,
        );
        let top = held(
            y - middle.y * zoom,
            layout.height * zoom,
            room.height * room.scale,
        );
        Placed {
            zoom,
            left: left.round(),
            top: top.round(),
            layout: *layout,
            scale: room.scale,
            desk: (room.width, room.height),
        }
    }

    pub fn show_all(&mut self) {
        self.zoomed = None;
    }

    /// The pixel below `at` stays there. `at` is in points from the corner of the desk.
    pub fn zoom_to(&mut self, zoom: f32, at: (f32, f32), placed: &Placed, room: &Room) {
        if !zoom.is_finite() {
            return;
        }
        let zoom = zoom.clamp(SMALLEST.min(placed.zoom), LARGEST.max(placed.zoom));
        let (x, y) = (at.0 * room.scale, at.1 * room.scale);
        let below = (
            (x - placed.left) / placed.zoom,
            (y - placed.top) / placed.zoom,
        );
        let middle = room.middle();
        self.zoomed = Some(Zoomed {
            zoom,
            middle: Point {
                x: below.0 + (middle.0 - x) / zoom,
                y: below.1 + (middle.1 - y) / zoom,
            },
        });
    }

    /// Around the middle, for the buttons and for the voice.
    pub fn zoom_in_the_middle(&mut self, zoom: f32, placed: &Placed, room: &Room) {
        let (x, y) = room.middle();
        self.zoom_to(zoom, (x / room.scale, y / room.scale), placed, room);
    }

    /// In points.
    pub fn move_by(&mut self, by: (f32, f32), placed: &Placed, room: &Room) {
        let middle = room.middle();
        let pixel =
            |middle: f32, corner: f32, by: f32| (middle - corner - by * placed.scale) / placed.zoom;
        self.zoomed = Some(Zoomed {
            zoom: placed.zoom,
            middle: Point {
                x: pixel(middle.0, placed.left, by.0),
                y: pixel(middle.1, placed.top, by.1),
            },
        });
    }
}

impl Placed {
    /// From points on the desk to pixels of the sheet, which are the places of the marks. Also on a picture that has a slant.
    pub fn on_sheet(&self, x: f32, y: f32) -> Point {
        let pixel = |points: f32, corner: f32| (points * self.scale - corner) / self.zoom;
        self.layout.to_sheet(Point {
            x: pixel(x, self.left),
            y: pixel(y, self.top),
        })
    }

    /// The way back, in points from the corner of the desk.
    pub fn on_desk(&self, at: Point) -> (f32, f32) {
        let points = |pixel: f32, corner: f32| (corner + pixel * self.zoom) / self.scale;
        let seen = self.layout.from_sheet(at);
        (points(seen.x, self.left), points(seen.y, self.top))
    }

    /// The four corners of a box of the sheet that is turned to the right around its center. With a slant they are no box.
    pub fn corners_on_desk(&self, area: &Area, turned: f32) -> [(f32, f32); 4] {
        corners_of(area, turned).map(|corner| self.on_desk(corner))
    }

    /// The box around what such a part of the sheet takes up on the desk.
    pub fn area_on_desk(&self, area: &Area) -> Area {
        let [first, rest @ ..] = self.corners_on_desk(area, 0.0).map(|(x, y)| {
            let at = Point { x, y };
            Area::between(at, at)
        });
        rest.iter().fold(first, |all, corner| all.with(corner))
    }

    /// The whole finished picture, in points from the corner of the desk.
    pub fn picture(&self) -> Area {
        Area {
            x: self.left / self.scale,
            y: self.top / self.scale,
            width: self.points(self.layout.width),
            height: self.points(self.layout.height),
        }
    }

    /// How large the finished picture is, in its own pixels.
    pub fn size(&self) -> (f32, f32) {
        (self.layout.width, self.layout.height)
    }

    /// What of the sheet is in view. With a slant, only about so much.
    pub fn seen(&self) -> Area {
        let (width, height) = self.desk;
        Area::between(self.on_sheet(0.0, 0.0), self.on_sheet(width, height))
    }

    /// Where a part of the sheet lies that is drawn alone, in points. It begins at a whole pixel of the display, or it would not
    /// be sharp.
    pub fn part(&self, part: &Area) -> Area {
        let (x, y) = self.on_desk(Point {
            x: part.x,
            y: part.y,
        });
        let whole = |points: f32| (points * self.scale).round() / self.scale;
        Area {
            x: whole(x),
            y: whole(y),
            width: self.points(part.width),
            height: self.points(part.height),
        }
    }

    pub fn desk(&self) -> (f32, f32) {
        self.desk
    }

    /// How long something of the picture is on the desk.
    pub fn points(&self, pixels: f32) -> f32 {
        pixels * self.zoom / self.scale
    }

    /// How many pixels of the picture so many points are.
    pub fn pixels(&self, points: f32) -> f32 {
        points * self.scale / self.zoom
    }
}

/// From the top left one on, turned to the right around the center.
pub fn corners_of(area: &Area, turned: f32) -> [Point; 4] {
    let center = area.center();
    let (sin, cos) = turned.to_radians().sin_cos();
    let corners = [
        (area.x, area.y),
        (area.right(), area.y),
        (area.right(), area.bottom()),
        (area.x, area.bottom()),
    ];
    corners.map(|(x, y)| {
        let (x, y) = (x - center.x, y - center.y);
        Point {
            x: center.x + x * cos - y * sin,
            y: center.y + x * sin + y * cos,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: Room = Room {
        width: 1000.0,
        height: 724.0,
        scale: 1.0,
    };

    fn layout(width: f32, height: f32) -> Layout {
        Layout::flat(width, height, Point::default())
    }

    #[test]
    fn a_picture_lies_where_the_design_shows_it() {
        let placed = View::default().placed(&DESK, &layout(780.0, 520.0), 1.0);
        assert_eq!((placed.zoom, placed.left, placed.top), (1.0, 110.0, 40.0));
    }

    #[test]
    fn all_of_a_large_picture_is_in_view_and_a_small_one_is_not_blown_up() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let room = Room { scale, ..DESK };
            for (width, height) in [(5120.0, 2880.0), (300.0, 20_000.0), (16_000.0, 40.0)] {
                let placed = View::default().placed(&room, &layout(width, height), 1.0);
                let picture = placed.picture();
                assert!(
                    picture.x >= 0.0 && picture.right() <= room.width,
                    "{picture:?}"
                );
                assert!(picture.y >= 0.0 && picture.bottom() <= room.height - BOTTOM + 1.0);
            }
            // As large as it was on the screen that it comes from.
            let small = View::default().placed(&room, &layout(40.0, 30.0), 1.0);
            assert_eq!(small.zoom, scale);
            let fine = View::default().placed(&room, &layout(40.0, 30.0), 2.0);
            assert_eq!(fine.zoom, scale / 2.0);
        }
    }

    #[test]
    fn it_begins_at_a_whole_pixel_on_every_display() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let room = Room { scale, ..DESK };
            let placed = View::default().placed(&room, &layout(781.0, 333.0), 1.0);
            assert_eq!(placed.left.fract(), 0.0);
            assert_eq!(placed.top.fract(), 0.0);
        }
    }

    #[test]
    fn what_is_below_the_mouse_stays_there_while_zooming() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let room = Room { scale, ..DESK };
            let layout = Layout::flat(900.0, 700.0, Point { x: 30.0, y: 10.0 });
            let mut view = View::default();
            let at = (420.0, 200.0);
            let before = view.placed(&room, &layout, 1.0);
            let pixel = before.on_sheet(at.0, at.1);
            for zoom in [0.5, 1.7, 4.0, 9.0] {
                let placed = view.placed(&room, &layout, 1.0);
                view.zoom_to(zoom, at, &placed, &room);
                let now = view.placed(&room, &layout, 1.0).on_sheet(at.0, at.1);
                // Whole pixels of the display cost a little each time.
                let near = 4.0 / zoom.min(1.0);
                assert!((now.x - pixel.x).abs() < near, "{now:?} {pixel:?}");
                assert!((now.y - pixel.y).abs() < near, "{now:?} {pixel:?}");
            }
        }
    }

    #[test]
    fn a_place_goes_to_the_desk_and_back() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let room = Room { scale, ..DESK };
            let layout = Layout::flat(1500.0, 900.0, Point { x: 60.0, y: 40.0 });
            let placed = View::default().placed(&room, &layout, scale);
            for at in [
                Point { x: 0.0, y: 0.0 },
                Point { x: 12.5, y: 700.0 },
                Point {
                    x: -400.0,
                    y: 9000.0,
                },
            ] {
                let (x, y) = placed.on_desk(at);
                let back = placed.on_sheet(x, y);
                assert!((back.x - at.x).abs() < 0.01 && (back.y - at.y).abs() < 0.01);
            }
        }
    }

    #[test]
    fn a_frame_turns_around_its_center() {
        let area = Area {
            x: 10.0,
            y: 20.0,
            width: 40.0,
            height: 20.0,
        };
        assert_eq!(corners_of(&area, 0.0)[0], Point { x: 10.0, y: 20.0 });
        let [first, ..] = corners_of(&area, 90.0);
        assert!((first.x - 40.0).abs() < 0.01 && (first.y - 10.0).abs() < 0.01);
    }

    #[test]
    fn nobody_can_push_the_picture_out_of_view() {
        let layout = layout(780.0, 520.0);
        let mut view = View::default();
        for by in [(1e6, 0.0), (-1e6, -1e6), (0.0, 1e6)] {
            let placed = view.placed(&DESK, &layout, 1.0);
            view.move_by(by, &placed, &DESK);
            let picture = view.placed(&DESK, &layout, 1.0).picture();
            assert!(picture.right() >= IN_VIEW && picture.x <= DESK.width - IN_VIEW);
            assert!(picture.bottom() >= IN_VIEW && picture.y <= DESK.height - IN_VIEW);
        }
        view.show_all();
        assert_eq!(view.placed(&DESK, &layout, 1.0).left, 110.0);
    }

    #[test]
    fn zooming_has_its_limits_and_nonsense_changes_nothing() {
        let layout = layout(780.0, 520.0);
        let mut view = View::default();
        let zoom = |view: &mut View, zoom: f32| {
            let placed = view.placed(&DESK, &layout, 1.0);
            view.zoom_in_the_middle(zoom, &placed, &DESK);
            view.placed(&DESK, &layout, 1.0).zoom
        };
        assert_eq!(zoom(&mut view, 1e9), LARGEST);
        assert_eq!(zoom(&mut view, f32::NAN), LARGEST);
        assert_eq!(zoom(&mut view, -3.0), SMALLEST);
        assert_eq!(zoom(&mut view, 1.0), 1.0);
    }

    #[test]
    fn a_window_without_room_does_not_break_anything() {
        let room = Room {
            width: 0.0,
            height: 0.0,
            scale: 1.0,
        };
        let placed = View::default().placed(&room, &layout(0.0, 0.0), 0.0);
        assert!(placed.zoom.is_finite() && placed.left.is_finite() && placed.top.is_finite());
    }
}
