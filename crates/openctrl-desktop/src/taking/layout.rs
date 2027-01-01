//! Where everything belongs in a picture that has several parts. Only computes.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use crate::seen::page::overlap;
use openctrl_core::screen::Place;
use openctrl_core::taking::Display;

/// More than several large displays together. A wrong number must not fill the memory.
const MOST_PIXELS: f32 = 200_000_000.0;
/// Two windows of an app that are so near to each other belong together, in points. A menu begins a little beside its window.
const NEAR: f32 = 3.0;

/// A picture over one or several displays that share their points, as on the Mac.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub place: Place,
    pub width: u32,
    pub height: u32,
    /// That of the finest display. What another one shows is made larger, so that nothing loses a pixel and straight lines stay
    /// straight from one display to the next.
    pub scale: f32,
    pub shares: Vec<Share>,
}

/// What one display shows of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share {
    /// On the screen.
    pub place: Place,
    pub spot: Spot,
}

/// A part of a picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// The displays that show something of this place, and where that goes. Nothing if none does, or if a number makes no sense.
pub fn layout(wanted: Place, displays: &[Display]) -> Option<Layout> {
    let Place {
        x,
        y,
        width,
        height,
    } = wanted;
    if ![x, y, width, height].iter().all(|it| it.is_finite()) {
        return None;
    }
    let is_display = |it: &&Display| it.scale.is_finite() && it.scale > 0.0;
    let touched: Vec<&Display> = displays
        .iter()
        .filter(is_display)
        .filter(|it| overlap(it.place, wanted).is_some())
        .collect();
    let scale = touched.iter().map(|it| it.scale).fold(0.0, f32::max);
    let all = touched.iter().map(|it| it.place).reduce(around)?;
    let wanted = in_whole_pixels(overlap(all, wanted)?, scale)?;
    let shares = || touched.iter().filter_map(|it| overlap(it.place, wanted));
    let place = shares().reduce(around)?;
    let whole = spot(place, place, scale)?;
    let shares = shares().map(|it| {
        Some(Share {
            place: it,
            spot: spot(it, place, scale)?,
        })
    });
    Some(Layout {
        place,
        width: whole.width,
        height: whole.height,
        scale,
        shares: shares.collect::<Option<_>>()?,
    })
}

/// Where a place belongs in a picture of `whole`. Nothing if no pixel of it would be there, or too many.
pub fn spot(place: Place, whole: Place, scale: f32) -> Option<Spot> {
    let pixels = |points: f32| {
        let pixels = (points * scale).round();
        (pixels.is_finite() && (0.0..=MOST_PIXELS).contains(&pixels)).then_some(pixels as u32)
    };
    let (left, top) = (pixels(place.x - whole.x)?, pixels(place.y - whole.y)?);
    let right = pixels(place.x + place.width - whole.x)?;
    let bottom = pixels(place.y + place.height - whole.y)?;
    let (width, height) = (right.checked_sub(left)?, bottom.checked_sub(top)?);
    let is_possible = width > 0 && height > 0 && width as f32 * height as f32 <= MOST_PIXELS;
    is_possible.then_some(Spot {
        left,
        top,
        width,
        height,
    })
}

/// Every pixel of which this place has a part. A hair less, because a third of a point is never exactly a third.
fn in_whole_pixels(place: Place, scale: f32) -> Option<Place> {
    const HAIR: f32 = 0.02;
    let first = |points: f32| (points * scale + HAIR).floor() / scale;
    let last = |points: f32| (points * scale - HAIR).ceil() / scale;
    let (x, y) = (first(place.x), first(place.y));
    let (right, bottom) = (last(place.x + place.width), last(place.y + place.height));
    (right > x && bottom > y).then_some(Place {
        x,
        y,
        width: right - x,
        height: bottom - y,
    })
}

/// The smallest place that holds both.
pub fn around(a: Place, b: Place) -> Place {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Place {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

/// Which of these menus and palettes belong to the window: those that lie at it, and those that lie at one of them, like a menu
/// that opened out of a menu. A palette at the other end of the screen would only make the picture huge. In the same order.
pub fn at_the_window(window: Place, beside: &[Place]) -> Vec<usize> {
    let touches = |a: Place, b: Place| {
        let grown = Place {
            x: a.x - NEAR,
            y: a.y - NEAR,
            width: a.width + 2.0 * NEAR,
            height: a.height + 2.0 * NEAR,
        };
        overlap(grown, b).is_some()
    };
    let mut belongs = vec![false; beside.len()];
    let mut next = vec![window];
    while let Some(place) = next.pop() {
        for (it, belongs) in beside.iter().zip(&mut belongs) {
            if !*belongs && touches(place, *it) {
                *belongs = true;
                next.push(*it);
            }
        }
    }
    (0..beside.len()).filter(|it| belongs[*it]).collect()
}

/// Systems draw with colors that are already as weak as their pixel is thin. Pictures keep the full color, and how much it covers
/// beside it.
pub fn make_straight(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let [colors @ .., alpha] = pixel;
        let alpha = u16::from(*alpha);
        if (1..255).contains(&alpha) {
            for color in colors {
                *color = ((u16::from(*color) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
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

    fn display(x: f32, y: f32, width: f32, height: f32, scale: f32) -> Display {
        Display {
            place: place(x, y, width, height),
            scale,
        }
    }

    fn spot_of(left: u32, top: u32, width: u32, height: u32) -> Spot {
        Spot {
            left,
            top,
            width,
            height,
        }
    }

    #[test]
    fn one_display_gives_all_its_pixels_at_every_scale() {
        for (scale, size) in [
            (1.0, (1200, 800)),
            (1.25, (1500, 1000)),
            (1.5, (1800, 1200)),
            (2.0, (2400, 1600)),
        ] {
            let display = display(-1200.0, 0.0, 1200.0, 800.0, scale);
            let found = layout(display.place, &[display]).unwrap();
            assert_eq!((found.width, found.height), size);
            assert_eq!((found.place, found.scale), (display.place, scale));
            assert_eq!(found.shares.len(), 1);
            // A part of it, with a corner between two pixels: each pixel that has something of it is there.
            let part = layout(place(-1199.9, 10.1, 100.0, 50.0), &[display]).unwrap();
            assert!(part.place.x <= -1199.9 && part.place.y <= 10.1);
            assert!(part.width as f32 >= 100.0 * scale && part.width as f32 <= 100.0 * scale + 2.0);
            let right = part.place.x + part.place.width;
            assert!((right * scale - (right * scale).round()).abs() < 0.05);
        }
    }

    /// A second display stands at the left, a little lower, with half as many pixels for a point.
    #[test]
    fn displays_with_different_scales_become_one_picture() {
        let (main, second) = (
            display(0.0, 0.0, 1000.0, 600.0, 2.0),
            display(-800.0, 100.0, 800.0, 600.0, 1.0),
        );
        let displays = [main, second];
        let all = layout(place(-800.0, 0.0, 1800.0, 700.0), &displays).unwrap();
        assert_eq!((all.width, all.height, all.scale), (3600, 1400, 2.0));
        assert_eq!(all.shares[0].spot, spot_of(1600, 0, 2000, 1200));
        assert_eq!(all.shares[1].spot, spot_of(0, 200, 1600, 1200));
        assert_eq!(all.place, place(-800.0, 0.0, 1800.0, 700.0));
        // An area that lies only on the second one has its pixels and not more.
        let area = layout(place(-100.0, 200.0, 50.0, 30.0), &displays).unwrap();
        assert_eq!((area.width, area.height, area.scale), (50, 30, 1.0));
        // Beyond the edge of all displays there is nothing to see.
        let corner = layout(place(950.0, -50.0, 500.0, 100.0), &displays).unwrap();
        assert_eq!(corner.place, place(950.0, 0.0, 50.0, 50.0));
    }

    #[test]
    fn a_place_without_sense_has_no_layout() {
        let displays = [display(0.0, 0.0, 1000.0, 600.0, 2.0)];
        for odd in [
            place(5000.0, 0.0, 10.0, 10.0),
            place(10.0, 10.0, 0.0, 10.0),
            place(10.0, 10.0, -5.0, 10.0),
            place(f32::NAN, 10.0, 5.0, 10.0),
        ] {
            assert_eq!(layout(odd, &displays), None, "{odd:?}");
        }
        assert_eq!(layout(place(0.0, 0.0, 9.0, 9.0), &[]), None);
        // Too large is cut to the display, and a display that is none is not used.
        let large = place(f32::MIN / 4.0, f32::MIN / 4.0, f32::MAX, f32::MAX);
        assert_eq!(layout(large, &displays).unwrap().width, 2000);
        let broken = [display(0.0, 0.0, 1000.0, 600.0, 0.0)];
        assert_eq!(layout(place(0.0, 0.0, 9.0, 9.0), &broken), None);
        let huge = [display(0.0, 0.0, 1e6, 1e6, 2.0)];
        assert_eq!(layout(huge[0].place, &huge), None);
    }

    #[test]
    fn a_menu_belongs_to_its_window_and_a_palette_far_away_does_not() {
        let window = place(100.0, 100.0, 300.0, 200.0);
        let beside = [
            // Out of the menu, and only there.
            place(620.0, 250.0, 100.0, 90.0),
            place(900.0, 0.0, 80.0, 200.0),
            place(390.0, 240.0, 229.0, 100.0),
            place(150.0, 302.0, 50.0, 20.0),
        ];
        assert_eq!(at_the_window(window, &beside), [0, 2, 3]);
        assert!(at_the_window(window, &[]).is_empty());
        let whole = beside[..1]
            .iter()
            .chain([&beside[2]])
            .fold(window, |all, it| around(all, *it));
        assert_eq!(whole, place(100.0, 100.0, 620.0, 240.0));
        // A menu that hangs out to the left moves the window in the picture.
        let menu = place(50.0, 90.0, 100.0, 100.0);
        let whole = around(window, menu);
        assert_eq!(spot(window, whole, 1.5), Some(spot_of(75, 15, 450, 300)));
        assert_eq!(spot(menu, whole, 1.5), Some(spot_of(0, 0, 150, 150)));
        assert_eq!(spot(menu, window, 1.5), None, "it would begin outside");
    }

    #[test]
    fn colors_get_their_strength_back() {
        let mut rgba = vec![
            10, 20, 30, 255, // covers
            0, 0, 0, 0, // nothing there
            64, 32, 0, 128, // half
            9, 9, 9, 3, // stronger than it can be
        ];
        make_straight(&mut rgba);
        assert_eq!(
            rgba,
            [
                10, 20, 30, 255, 0, 0, 0, 0, 128, 64, 0, 128, 255, 255, 255, 3
            ]
        );
        make_straight(&mut []);
    }
}
