//! Where the sign stands: on the display that is recorded, and there where it is in nobody's way. Only computes. Places are in units of
//! the system, sizes in points.

use crate::place::{self, Display, Edge};
use gpui::{Bounds, Pixels, Point, Size, point, px, size};
use openctrl_core::film::What;
use openctrl_core::screen::Place;
use openctrl_core::taking::{Shown, ShownWindow, window_of};

/// Between the sign and what is recorded, or the edge of the screen. The small window for dictating stands higher.
const GAP: Pixels = px(14.0);
/// Where the bar opens, and how far it may grow there. Nothing of openctrl stands over that.
const ROOM_FOR_BAR: Size<Pixels> = size(px(460.0), px(320.0));

/// What is recorded, as far as it is known where that is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recorded {
    display: Display,
    /// A window or an area. Nothing for the whole screen.
    place: Option<Bounds<Pixels>>,
}

impl Recorded {
    /// Nothing if it is only sound, or if it is gone again.
    pub fn of(what: &What, shown: &Shown, displays: &[Display]) -> Option<Recorded> {
        let in_front = || shown.windows.iter().find(|it| !it.is_beside);
        let of_window = |window: Option<&ShownWindow>| window.map(|it| it.place);
        let (is_part, place) = match what {
            What::Area(place) => (true, Some(*place)),
            What::Window(number) => {
                let mut windows = shown.windows.iter();
                (true, of_window(windows.find(|it| it.number == *number)))
            }
            What::App(name) => (true, of_window(window_of(name, &shown.windows).ok())),
            What::Front => (true, of_window(in_front())),
            What::Screen => (false, of_window(in_front())),
            What::Display(number) => {
                let display = shown.displays.get(number.checked_sub(1)?);
                (false, display.map(|it| it.place))
            }
            What::AreaByHand | What::OnlySound => (false, None),
        };
        let place = place?;
        let display = display_of(displays, &place)?;
        Some(Recorded {
            display,
            place: is_part.then(|| place::on(&display, place)),
        })
    }

    /// Without knowing more than the display.
    pub fn somewhere(displays: &[Display], pointer: Point<Pixels>) -> Option<Recorded> {
        display_with(displays, pointer).map(|display| Recorded {
            display: *display,
            place: None,
        })
    }

    /// Below what is recorded, or else above it. If there is no room, it is at the lower edge of the screen, where the fewest people
    /// look.
    pub fn spot(&self, sign: Size<Pixels>) -> Bounds<Pixels> {
        let (area, scale) = (self.display.area, self.display.scale);
        let (sign, gap) = (sign.map(|side| side * scale), GAP * scale);
        let at = |middle: Pixels, top: Pixels| {
            let last = area.right() - gap - sign.width;
            let left = (middle - sign.width / 2.0).min(last).max(area.left() + gap);
            Bounds::new(point(left, top), sign)
        };
        let lowest = at(area.center().x, area.bottom() - gap - sign.height);
        let Some(recorded) = self.place else {
            return lowest;
        };
        let middle = recorded.center().x;
        let beside = [
            at(middle, recorded.bottom() + gap),
            at(middle, recorded.top() - gap - sign.height),
        ];
        let bar = self.room_for_bar();
        let fits = |it: &Bounds<Pixels>| {
            let is_inside = it.top() >= area.top() && it.bottom() <= area.bottom() - gap;
            is_inside && !it.intersects(&bar)
        };
        beside.into_iter().find(fits).unwrap_or(lowest)
    }

    fn room_for_bar(&self) -> Bounds<Pixels> {
        let Display { area, scale, .. } = self.display;
        let room = ROOM_FOR_BAR.map(|side| side * scale);
        let corner = point(
            area.center().x - room.width / 2.0,
            area.top() + area.size.height / 3.0 - GAP * scale,
        );
        Bounds::new(corner, room)
    }
}

/// At these edges of its display. What they do not say stays as it is.
pub fn sent(displays: &[Display], at: Bounds<Pixels>, edges: &[Edge]) -> Bounds<Pixels> {
    let Some(display) = display_with(displays, at.center()) else {
        return at;
    };
    let (area, gap) = (display.area, GAP * display.scale);
    let mut to = at;
    for edge in edges {
        match edge {
            Edge::Top => to.origin.y = area.top() + gap,
            Edge::Bottom => to.origin.y = area.bottom() - gap - at.size.height,
            Edge::Left => to.origin.x = area.left() + gap,
            Edge::Right => to.origin.x = area.right() - gap - at.size.width,
        }
    }
    to
}

/// Whether a window there grows to the top, because it would leave the screen otherwise. Its buttons stay where they are then.
pub fn grows_up(displays: &[Display], at: Bounds<Pixels>) -> bool {
    display_with(displays, at.center()).is_some_and(|it| at.center().y > it.area.center().y)
}

/// Or the first one, if somebody has dragged the sign halfway beyond the edge.
pub fn display_with(displays: &[Display], at: Point<Pixels>) -> Option<&Display> {
    let has_it = displays.iter().find(|it| it.all.contains(&at));
    has_it.or(displays.first())
}

fn display_of(displays: &[Display], place: &Place) -> Option<Display> {
    let numbered = (0..).zip(displays.iter().copied()).collect::<Vec<_>>();
    let number = place::display_of_picture(&numbered, place)?;
    displays.get(usize::try_from(number).ok()?).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::area::tests::shown as window;
    use openctrl_core::taking;

    const SIGN: Size<Pixels> = size(px(560.0), px(54.0));

    fn bounds([x, y, width, height]: [f32; 4]) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    /// With a menu bar at the top, and a second display at twice the size on its left, as Windows counts.
    fn displays() -> Vec<Display> {
        let display = |all, top, scale| {
            let all = bounds(all);
            let corner = all.origin + point(px(0.0), px(top));
            Display {
                area: Bounds::from_corners(corner, all.bottom_right()),
                all,
                scale,
            }
        };
        vec![
            display([0.0, 0.0, 1600.0, 1000.0], 30.0, 1.0),
            display([-3000.0, 0.0, 3000.0, 2000.0], 0.0, 2.0),
        ]
    }

    fn shown() -> Shown {
        let display = |[x, y, width, height]: [f32; 4], scale| taking::Display {
            place: Place {
                x,
                y,
                width,
                height,
            },
            scale,
        };
        Shown {
            displays: vec![
                display([0.0, 0.0, 1600.0, 1000.0], 1.0),
                display([-3000.0, 0.0, 1500.0, 1000.0], 2.0),
            ],
            windows: vec![
                window(1, "Notes", [100.0, 60.0, 700.0, 300.0]),
                window(2, "Browser", [-2900.0, 100.0, 1000.0, 800.0]),
            ],
            around: Vec::new(),
        }
    }

    fn spot(what: &What) -> [f32; 4] {
        let displays = displays();
        let recorded = Recorded::of(what, &shown(), &displays);
        let recorded = recorded.or(Recorded::somewhere(&displays, point(px(9.0), px(9.0))));
        let spot = recorded.unwrap().spot(SIGN);
        let all = displays.iter().map(|it| it.all.intersect(&spot));
        assert!(all.into_iter().any(|seen| seen == spot), "{spot:?}");
        let (corner, size) = (spot.origin, spot.size);
        [corner.x, corner.y, size.width, size.height].map(f32::from)
    }

    #[test]
    fn it_stands_beside_what_is_recorded() {
        let area = |[x, y, width, height]: [f32; 4]| {
            What::Area(Place {
                x,
                y,
                width,
                height,
            })
        };
        let lowest = [520.0, 932.0, 560.0, 54.0];
        for (what, expected) in [
            (
                area([100.0, 700.0, 700.0, 150.0]),
                [170.0, 864.0, 560.0, 54.0],
            ),
            // No room below, so above
            (
                area([100.0, 760.0, 700.0, 200.0]),
                [170.0, 692.0, 560.0, 54.0],
            ),
            // At the left edge
            (area([0.0, 100.0, 90.0, 90.0]), [14.0, 204.0, 560.0, 54.0]),
            // The bar opens there.
            (area([500.0, 60.0, 600.0, 240.0]), lowest),
            (area([0.0, 0.0, 1600.0, 1000.0]), lowest),
            (What::Display(1), lowest),
            (What::Screen, lowest),
            (What::OnlySound, lowest),
            (What::Window(70), lowest),
            (What::Window(1), lowest),
            // On the other display, in its units
            (
                What::App("Browser".into()),
                [-2360.0, 1828.0, 1120.0, 108.0],
            ),
            (What::Display(2), [-2060.0, 1864.0, 1120.0, 108.0]),
        ] {
            assert_eq!(spot(&what), expected, "{what:?}");
        }
    }

    #[test]
    fn it_goes_to_the_edge_that_they_say() {
        let displays = displays();
        let at = bounds([520.0, 932.0, 560.0, 54.0]);
        for (edges, expected) in [
            (&[Edge::Top][..], [520.0, 44.0, 560.0, 54.0]),
            (&[Edge::Left], [14.0, 932.0, 560.0, 54.0]),
            (&[Edge::Top, Edge::Right], [1026.0, 44.0, 560.0, 54.0]),
            (&[Edge::Bottom], [520.0, 932.0, 560.0, 54.0]),
        ] {
            assert_eq!(sent(&displays, at, edges), bounds(expected), "{edges:?}");
        }
        // On the other display, in its units
        let other = bounds([-2060.0, 1864.0, 1120.0, 108.0]);
        let left = sent(&displays, other, &[Edge::Left]);
        assert_eq!(left, bounds([-2972.0, 1864.0, 1120.0, 108.0]));
    }

    #[test]
    fn near_the_lower_edge_it_grows_to_the_top() {
        let displays = displays();
        let at = |top| bounds([200.0, top, 560.0, 54.0]);
        assert!(!grows_up(&displays, at(100.0)));
        assert!(grows_up(&displays, at(900.0)));
        assert!(grows_up(&displays, at(990.0)), "halfway beyond the edge");
    }
}
