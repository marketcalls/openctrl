//! Pictures over several displays, in pixels, and what of a window one can see in them. Only computes.
//!
//! Windows cannot leave the window of another app out of a picture of the screen. So what one sees of it is painted over.

use super::points::{Area, Scale};
use openctrl_core::screen::Place;
use openctrl_core::taking::Part;

/// Round corners show what is behind them. In pixels for a point and a little more than Windows draws them.
const CORNER: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    pub area: Area,
    pub scale: Scale,
}

impl Monitor {
    pub fn place(&self) -> Place {
        self.scale.place(self.area)
    }

    /// How far this point is from it. 0 on the display itself.
    fn distance(&self, (x, y): (f32, f32)) -> f32 {
        let place = self.place();
        let beyond = |at: f32, first: f32, size: f32| (first - at).max(at - first - size).max(0.0);
        beyond(x, place.x, place.width).hypot(beyond(y, place.y, place.height))
    }
}

/// The pixels of a place that is given in points, without what lies beyond all displays. Nothing if that is all of it.
///
/// Each corner counts as the display that it is on or next to, because two displays can have another scale. So the one on the right can
/// have the smaller number, and only the pixels say whether there is an area.
pub fn area_of(place: Place, monitors: &[Monitor]) -> Option<Area> {
    /// So near to an edge a corner is still on the display inside, in points.
    const INSIDE: f32 = 0.05;
    /// In pixels, because a third of a point is never exactly a third.
    const HAIR: f32 = 0.02;
    let Place {
        x,
        y,
        width,
        height,
    } = place;
    let makes_sense = [x, y, width, height].iter().all(|it| it.is_finite());
    if !makes_sense {
        return None;
    }
    let scale = |x: f32, y: f32| {
        let far = |it: &&Monitor| it.distance((x, y));
        let nearest = monitors.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        nearest.map(|it| it.scale)
    };
    let is_upside_down = width <= 0.0 || height <= 0.0;
    let pixels = |point: f32, corner: i32, factor: f32| (point - corner as f32) * factor;
    let (right, bottom) = (x + width, y + height);
    let first = scale(x + INSIDE, y + INSIDE)?;
    let last = scale(right - INSIDE, bottom - INSIDE)?;
    if is_upside_down && first.corner == last.corner {
        return None;
    }
    let begin = |point: f32, corner: i32| {
        corner.saturating_add((pixels(point, corner, first.factor) + HAIR).floor() as i32)
    };
    let end = |point: f32, corner: i32| {
        corner.saturating_add((pixels(point, corner, last.factor) - HAIR).ceil() as i32)
    };
    let wanted = Area {
        left: begin(x, first.corner.0),
        top: begin(y, first.corner.1),
        right: end(right, last.corner.0),
        bottom: end(bottom, last.corner.1),
    };
    if wanted.is_empty() {
        return None;
    }
    let seen = monitors.iter().filter_map(|it| it.area.overlap(wanted));
    seen.reduce(around)
}

/// The smallest area that holds both.
pub fn around(a: Area, b: Area) -> Area {
    Area {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

/// What each display shows in a picture of this area. First the display that is in it with the largest share of itself, because
/// its scale counts for the whole picture. Of several in full, the first one.
pub fn parts(area: Area, monitors: &[Monitor]) -> Vec<Part> {
    let size = |it: Area| f64::from(it.width()) * f64::from(it.height());
    let shown = |it: &Monitor| {
        let seen = it.area.overlap(area)?;
        Some((size(seen) / size(it.area), seen, it.scale))
    };
    let mut shown: Vec<_> = monitors.iter().filter_map(shown).collect();
    shown.sort_by(|a, b| b.0.total_cmp(&a.0));
    let parts = shown.into_iter().map(|(_, seen, scale)| Part {
        place: scale.place(seen),
        left: seen.left.abs_diff(area.left),
        top: seen.top.abs_diff(area.top),
        scale: scale.factor,
    });
    parts.collect()
}

/// A window on the screen, as far as it matters for what one sees of the others.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub area: Area,
    /// It must be in no picture.
    pub is_hidden: bool,
    /// Nothing shines through it. If in doubt, it does.
    pub is_solid: bool,
    /// Pixels for a point.
    pub factor: f32,
}

/// Where one sees something of a hidden window. `layers` go from the front to the back.
pub fn to_cover(layers: &[Layer]) -> Vec<Area> {
    let mut found = Vec::new();
    for (at, hidden) in layers.iter().enumerate().filter(|(_, it)| it.is_hidden) {
        let above = layers[..at]
            .iter()
            .filter(|it| it.is_solid && !it.is_hidden);
        let mut left = vec![hidden.area];
        for covers in above.flat_map(without_corners) {
            left = left.into_iter().flat_map(|it| minus(it, covers)).collect();
        }
        found.extend(left);
    }
    found
}

/// Two areas that are the window together, except for its corners.
fn without_corners(window: &Layer) -> [Area; 2] {
    let round = (CORNER * window.factor).ceil() as i32;
    let area = window.area;
    [
        Area {
            left: area.left.saturating_add(round),
            right: area.right.saturating_sub(round),
            ..area
        },
        Area {
            top: area.top.saturating_add(round),
            bottom: area.bottom.saturating_sub(round),
            ..area
        },
    ]
}

/// What is left of an area if another one lies over it: above, below, to the left and to the right.
fn minus(area: Area, covers: Area) -> Vec<Area> {
    let Some(both) = area.overlap(covers) else {
        return vec![area];
    };
    let left = [
        Area {
            bottom: both.top,
            ..area
        },
        Area {
            top: both.bottom,
            ..area
        },
        Area {
            right: both.left,
            ..both
        },
        Area {
            left: both.right,
            ..both
        },
    ];
    let [above, below, mut beside, mut behind] = left;
    (beside.left, behind.right) = (area.left, area.right);
    let all = [above, below, beside, behind];
    all.into_iter().filter(|it| !it.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    fn monitor(area: Area, factor: f32) -> Monitor {
        let corner = (area.left, area.top);
        Monitor {
            area,
            scale: Scale { corner, factor },
        }
    }

    #[test]
    fn a_place_has_the_same_pixels_as_the_display_shows_it_with() {
        for factor in [1.0, 1.25, 1.5, 2.0] {
            let display = monitor(area(-1920, 300, 0, 1380), factor);
            assert_eq!(area_of(display.place(), &[display]), Some(display.area));
            // Back and forth, a place that came from pixels is the same pixels.
            for wanted in [area(-1919, 301, -1000, 777), area(-7, 1377, 0, 1380)] {
                let place = display.scale.place(wanted);
                assert_eq!(area_of(place, &[display]), Some(wanted), "{factor}");
            }
        }
        let display = monitor(area(0, 0, 1000, 600), 1.5);
        // Between two pixels: both of them.
        let found = area_of(place(10.1, 10.1, 10.0, 10.0), &[display]);
        assert_eq!(found, Some(area(15, 15, 31, 31)));
        // Beyond the edge there is nothing.
        let found = area_of(place(-50.0, 300.0, 100.0, 900.0), &[display]);
        assert_eq!(found, Some(area(0, 450, 75, 600)));
    }

    /// The first display has one and a half pixels for a point, so in points there is a gap beside it.
    #[test]
    fn an_area_over_two_displays_goes_from_corner_to_corner() {
        let displays = [
            monitor(area(0, 0, 3000, 1500), 1.5),
            monitor(area(3000, 100, 5000, 1100), 1.0),
            monitor(area(-1000, 0, 0, 1000), 2.0),
        ];
        let over_both = place(1900.0, 100.0, 1200.0, 200.0);
        assert_eq!(
            area_of(over_both, &displays),
            Some(area(2850, 150, 3100, 300))
        );
        // A window that hangs over counts as its own display, also in the gap.
        let hanging = place(1900.0, 100.0, 150.0, 100.0);
        assert_eq!(
            area_of(hanging, &displays),
            Some(area(2850, 150, 3075, 300))
        );
        let left = displays[2].place();
        assert_eq!(left, place(-1000.0, 0.0, 500.0, 500.0));
        assert_eq!(area_of(left, &displays), Some(displays[2].area));
    }

    /// From the first one, with the scale of a hundred percent, to one with a hundred and fifty beside it or below it. Points are larger
    /// there, so the second corner can have the smaller number.
    #[test]
    fn an_area_to_a_display_with_larger_points_has_its_pixels() {
        let first = monitor(area(0, 0, 1920, 1080), 1.0);
        let beside = monitor(area(1920, 0, 4800, 1800), 1.5);
        let found = area_of(place(1800.0, 600.0, 240.0, -66.667), &[first, beside]);
        assert_eq!(found, Some(area(1800, 600, 2100, 800)));
        let below = monitor(area(0, 1080, 2880, 2880), 1.5);
        let found = area_of(place(1500.0, 1000.0, -300.0, 160.0), &[first, below]);
        assert_eq!(found, Some(area(1500, 1000, 1800, 1200)));
    }

    #[test]
    fn a_place_without_sense_has_no_pixels() {
        let displays = [monitor(area(0, 0, 1000, 600), 1.25)];
        for odd in [
            place(5000.0, 0.0, 10.0, 10.0),
            place(10.0, 10.0, 0.0, 10.0),
            place(10.0, 10.0, 10.0, -1.0),
            place(f32::NAN, 10.0, 5.0, 10.0),
            place(0.0, f32::INFINITY, 5.0, 10.0),
        ] {
            assert_eq!(area_of(odd, &displays), None, "{odd:?}");
        }
        assert_eq!(area_of(place(0.0, 0.0, 9.0, 9.0), &[]), None);
        let huge = place(-1e30, -1e30, 2e30, 2e30);
        assert_eq!(area_of(huge, &displays), Some(displays[0].area));
    }

    #[test]
    fn every_display_has_its_part_of_the_picture() {
        let displays = [
            monitor(area(0, 0, 3000, 1500), 1.5),
            monitor(area(-2000, 100, 0, 1100), 1.0),
        ];
        let all = parts(area(-2000, 0, 3000, 1500), &displays);
        assert_eq!(all.len(), 2);
        assert_eq!((all[0].left, all[0].top, all[0].scale), (2000, 0, 1.5));
        assert_eq!(all[0].place, place(0.0, 0.0, 2000.0, 1000.0));
        assert_eq!((all[1].left, all[1].top, all[1].scale), (0, 100, 1.0));
        assert_eq!(all[1].place, place(-2000.0, 100.0, 2000.0, 1000.0));
        // Most of this is on the second one.
        let some = parts(area(-900, 200, 30, 400), &displays);
        assert_eq!((some[0].scale, some[0].left), (1.0, 0));
        assert_eq!((some[1].scale, some[1].left), (1.5, 900));
        assert!(parts(area(9000, 0, 9100, 50), &displays).is_empty());
    }

    fn layer(area: Area, is_hidden: bool, is_solid: bool) -> Layer {
        Layer {
            area,
            is_hidden,
            is_solid,
            factor: 1.0,
        }
    }

    /// Whether a pixel is painted over.
    fn covers(all: &[Area], x: i32, y: i32) -> bool {
        all.iter().any(|it| it.holds((x, y)))
    }

    #[test]
    fn only_what_one_sees_of_a_hidden_window_is_covered() {
        let layers = [
            layer(area(40, 40, 140, 140), false, true),
            layer(area(0, 0, 100, 100), true, true),
            layer(area(10, 10, 500, 500), false, true),
        ];
        let found = to_cover(&layers);
        for (x, y) in [(0, 0), (99, 10), (39, 99), (20, 70)] {
            assert!(covers(&found, x, y), "{x}, {y}");
        }
        for (x, y) in [(60, 60), (99, 99), (41, 60), (100, 20), (200, 200)] {
            assert!(!covers(&found, x, y), "{x}, {y}");
        }
        // It shines through the round corner of the window above.
        assert!(covers(&found, 41, 41));
        // No pixel twice, and none of a window that nobody sees.
        let count: i32 = found.iter().map(|it| it.width() * it.height()).sum();
        assert_eq!(count, 100 * 100 - 60 * 60 + 9 * 9);
        let behind = [
            layer(area(0, 0, 100, 100), false, true),
            layer(area(20, 20, 80, 80), true, true),
        ];
        assert!(to_cover(&behind).is_empty());
    }

    #[test]
    fn nothing_that_shines_through_hides_a_window() {
        let glass = layer(area(0, 0, 200, 200), false, false);
        let hidden = layer(area(10, 10, 60, 60), true, true);
        assert_eq!(to_cover(&[glass, hidden]), [hidden.area]);
        // Two hidden ones over each other are both covered, also if the front one is not solid.
        let both = [layer(area(0, 0, 50, 50), true, false), hidden];
        assert_eq!(to_cover(&both), [both[0].area, hidden.area]);
        assert!(to_cover(&[glass]).is_empty());
        assert!(to_cover(&[]).is_empty());
    }

    /// Whoever paints every pixel one by one gets the same.
    #[test]
    fn many_windows_over_each_other() {
        let mut seed = 7_u32;
        let mut next = |most: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            ((seed >> 16) % most) as i32
        };
        for _ in 0..200 {
            let layers: Vec<Layer> = (0..6)
                .map(|_| {
                    let (left, top) = (next(60), next(60));
                    let area = area(left, top, left + next(50), top + next(50));
                    Layer {
                        factor: 0.25,
                        ..layer(area, next(3) == 0, next(4) != 0)
                    }
                })
                .collect();
            let found = to_cover(&layers);
            for (x, y) in (0..110).flat_map(|x| (0..110).map(move |y| (x, y))) {
                let is_over = |it: &&Layer| {
                    let holds = without_corners(it).iter().any(|it| it.holds((x, y)));
                    it.is_hidden && it.area.holds((x, y)) || it.is_solid && holds
                };
                let on_top = layers.iter().find(is_over);
                let is_seen = on_top.is_some_and(|it| it.is_hidden);
                assert_eq!(covers(&found, x, y), is_seen, "{x}, {y} of {layers:?}");
            }
        }
    }
}
