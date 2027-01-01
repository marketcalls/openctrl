//! What a mark is made of, before there is any pixel of it. All places are in pixels of the picture, so the same parts are drawn at
//! every zoom.

use super::layer::Region;
use openctrl_core::editor::{Area, Color, Point};
use std::sync::Arc;
use tiny_skia::{LineCap, LineJoin, Path, Pixmap, Stroke, Transform};

/// No picture is larger, and everything further away is as good as there. Keeps the numbers small enough to count with them.
const FAR: f32 = 100_000.0;

#[derive(Clone, Debug)]
pub enum Part {
    Fill {
        path: Path,
        color: Color,
        /// From 0 to 1, for what is fainter than the rest of its mark.
        cover: f32,
    },
    Line {
        path: Path,
        color: Color,
        cover: f32,
        stroke: Stroke,
    },
    /// Pixels that fill an area. With an outline, only what lies inside of that is shown.
    Picture {
        pixels: Arc<Pixmap>,
        area: Area,
        inside: Option<Path>,
    },
}

impl Part {
    pub fn fill(path: Path, color: Color) -> Part {
        Part::Fill {
            path,
            color,
            cover: 1.0,
        }
    }

    /// With round ends and corners.
    pub fn line(path: Path, color: Color, width: f32) -> Part {
        Part::Line {
            path,
            color,
            cover: 1.0,
            stroke: round_stroke(width),
        }
    }

    pub fn fainter(mut self, by: f32) -> Part {
        if let Part::Fill { cover, .. } | Part::Line { cover, .. } = &mut self {
            *cover *= share(by);
        }
        self
    }

    /// Which pixels of the output it can reach.
    pub fn region(&self, place: Transform) -> Region {
        let (area, more) = match self {
            Part::Fill { path, .. } => (area_of(path), 0.0),
            Part::Line { path, stroke, .. } => {
                let corners = match stroke.line_join {
                    LineJoin::Miter | LineJoin::MiterClip => stroke.miter_limit,
                    _ => 1.0,
                };
                (
                    area_of(path),
                    stroke.width / 2.0 * corners.max(std::f32::consts::SQRT_2),
                )
            }
            Part::Picture { area, inside, .. } => {
                let inside = inside
                    .as_ref()
                    .and_then(|path| area_of(path).shared_with(area));
                (inside.unwrap_or(*area), 0.0)
            }
        };
        Region::around(moved(area.grown(more), place))
    }
}

pub fn round_stroke(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

pub fn area_of(path: &Path) -> Area {
    let bounds = path.bounds();
    Area {
        x: bounds.x(),
        y: bounds.y(),
        width: bounds.width(),
        height: bounds.height(),
    }
}

/// The smallest upright area around the moved and turned one.
pub fn moved(area: Area, place: Transform) -> Area {
    let corners = [
        (area.x, area.y),
        (area.right(), area.y),
        (area.x, area.bottom()),
        (area.right(), area.bottom()),
    ]
    .map(|(x, y)| at(place, Point { x, y }));
    let least = |of: fn(&Point) -> f32| corners.iter().map(of).fold(f32::INFINITY, f32::min);
    let most = |of: fn(&Point) -> f32| corners.iter().map(of).fold(f32::NEG_INFINITY, f32::max);
    let (x, y) = (least(|point| point.x), least(|point| point.y));
    Area {
        x,
        y,
        width: most(|point| point.x) - x,
        height: most(|point| point.y) - y,
    }
}

pub fn at(place: Transform, point: Point) -> Point {
    let mut point = tiny_skia::Point::from_xy(point.x, point.y);
    place.map_point(&mut point);
    Point {
        x: point.x,
        y: point.y,
    }
}

/// A size as it was asked for, but never outside of what can be drawn.
pub fn size(asked: f32, least: f32, most: f32) -> f32 {
    if asked.is_nan() {
        least
    } else {
        asked.clamp(least, most)
    }
}

/// From 0 to 1.
pub fn share(asked: f32) -> f32 {
    size(asked, 0.0, 1.0)
}

/// How many pixels a point has. A picture without a sound answer counts as one of a coarse display.
pub fn sound_scale(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale.clamp(0.05, 50.0)
    } else {
        1.0
    }
}

/// Nothing if it is at no place at all.
pub fn sound_point(point: Point) -> Option<Point> {
    (!point.x.is_nan() && !point.y.is_nan()).then(|| Point {
        x: point.x.clamp(-FAR, FAR),
        y: point.y.clamp(-FAR, FAR),
    })
}

/// The same area, also if it was drawn from its right or lower side.
pub fn sound_area(area: Area) -> Option<Area> {
    let one = sound_point(Point {
        x: area.x,
        y: area.y,
    })?;
    let other = sound_point(Point {
        x: area.right(),
        y: area.bottom(),
    })?;
    Some(Area::between(one, other))
}

/// How light a color looks, from 0 to 1.
pub fn light(Color(red, green, blue): Color) -> f32 {
    (0.299 * f32::from(red) + 0.587 * f32::from(green) + 0.114 * f32::from(blue)) / 255.0
}

/// From 0, which is the first, to 1, which is the other.
pub fn mixed(one: Color, other: Color, share: f32) -> Color {
    let part = |one: u8, other: u8| {
        let (one, other) = (f32::from(one), f32::from(other));
        (one + (other - one) * self::share(share)).round() as u8
    };
    Color(
        part(one.0, other.0),
        part(one.1, other.1),
        part(one.2, other.2),
    )
}
