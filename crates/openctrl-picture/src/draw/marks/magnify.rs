//! The magnifier. It shows its place again and bigger, drawn anew and not only pulled wide, so letters and arrows in it are sharp.

use super::{Below, Paper, forms};
use crate::draw::layer::Region;
use crate::draw::part::{self, Part};
use crate::draw::trace::{Pencil, distance, point, polyline};
use crate::mark::Style;
use openctrl_core::editor::{Area, Color, Dashes, Form, Point};
use std::sync::Arc;
use tiny_skia::Transform;

/// Where there is no picture to look at.
const NOTHING: Color = Color(0xee, 0xec, 0xf0);

/// What is looked at, and where it is shown.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub from: Area,
    at: Area,
    bigger: f32,
}

impl Lens {
    /// Nothing if there is no place for it.
    pub fn new(from: Area, at: Area, style: &Style) -> Option<Lens> {
        let (from, at) = (part::sound_area(from)?, part::sound_area(at)?);
        if at.width < 0.5 || at.height < 0.5 {
            return None;
        }
        let bigger = if from.width > 0.01 && from.height > 0.01 {
            (at.width / from.width).max(at.height / from.height)
        } else {
            style.bigger
        };
        let bigger = part::size(bigger, 0.05, 60.0);
        // Exactly what fits into the lens, also if the areas do not have the same form.
        let (width, height) = (at.width / bigger, at.height / bigger);
        let middle = from.center();
        Some(Lens {
            from: Area {
                x: middle.x - width / 2.0,
                y: middle.y - height / 2.0,
                width,
                height,
            },
            at,
            bigger,
        })
    }

    /// `turned` turns the lens, but not the place at which it looks. So that is turned back first.
    pub fn parts(
        &self,
        style: &Style,
        turned: Transform,
        paper: &Paper,
        below: &dyn Below,
    ) -> Vec<Part> {
        let Some(outline) = forms::outline(style.form, self.at, paper.scale) else {
            return Vec::new();
        };
        let mut parts = self.way(style, turned, paper.scale);
        parts.push(Part::fill(outline.clone(), NOTHING));
        if let Some((pixels, region)) = self.content(turned, paper, below) {
            parts.push(Part::Picture {
                pixels,
                area: region.area(1.0 / paper.zoom),
                inside: Some(outline.clone()),
            });
        }
        let width = part::size(style.edge_width, 0.0, 200.0) * paper.scale;
        if let Some(color) = style.edge.filter(|_| width > 0.0) {
            let pencil = Pencil {
                color,
                width,
                dashes: style.line,
                sharp: false,
            };
            parts.extend(pencil.closed(&outline, false));
        }
        parts
    }

    /// The pixels in the lens, already in the size of the output, and where they lie in it.
    fn content(
        &self,
        turned: Transform,
        paper: &Paper,
        below: &dyn Below,
    ) -> Option<(Arc<tiny_skia::Pixmap>, Region)> {
        let zoom = paper.zoom;
        let lens = Region::around(part::moved(self.at, Transform::from_scale(zoom, zoom)));
        // Turned, other parts of it can be on the paper than upright.
        let limit = if turned.has_skew() {
            let most = lens.width().max(lens.height());
            paper.limit.grown(i32::try_from(most).ok()?.min(10_000))
        } else {
            paper.limit
        };
        let region = lens.shared(&limit);
        let (from, at) = (self.from.center(), self.at.center());
        // Whole pixels, so that nothing has to be mixed a second time.
        let apart = |from: f32, at: f32| ((from * self.bigger - at) * zoom).round() as i32;
        let there = region.moved(apart(from.x, at.x), apart(from.y, at.y));
        let seen = below.seen(there, zoom * self.bigger)?;
        Some((Arc::new(seen), region))
    }

    /// A thin frame around what it looks at, and a line from there to the lens.
    fn way(&self, style: &Style, turned: Transform, scale: f32) -> Vec<Part> {
        let back = turned.invert().unwrap_or_default();
        let (here, there) = (self.from.center(), part::at(turned, self.at.center()));
        let away = distance(here, there);
        let reach = border(style.form, self.at, there, here);
        if away <= reach {
            return Vec::new();
        }
        let mut lines = Vec::new();
        lines.extend(forms::outline(style.form, self.from, scale));
        let begin = border(style.form, self.from, here, there);
        if away > reach + begin {
            let far = begin / away;
            let begin = point(
                here.x + (there.x - here.x) * far,
                here.y + (there.y - here.y) * far,
            );
            lines.extend(polyline(&[begin, there]));
        }
        let color = style.edge.unwrap_or(Color::INK);
        // A white line on white paper needs something dark below it, and the other way round.
        let around = if part::light(color) > 0.5 {
            Color::INK
        } else {
            Color::WHITE
        };
        let lines: Vec<_> = lines
            .into_iter()
            .filter_map(|path| path.transform(back))
            .collect();
        let pencil = |color, width| Pencil {
            color,
            width: width * scale,
            dashes: Dashes::Full,
            sharp: false,
        };
        let below = lines.iter().flat_map(|path| pencil(around, 2.6).open(path));
        let above = lines.iter().flat_map(|path| pencil(color, 1.4).open(path));
        below.map(|part| part.fainter(0.35)).chain(above).collect()
    }
}

/// How far it is from the middle of the form to its edge, on the way to a place.
fn border(form: Form, area: Area, middle: Point, place: Point) -> f32 {
    let away = distance(middle, place);
    if away <= 0.0 {
        return 0.0;
    }
    let (x, y) = ((place.x - middle.x) / away, (place.y - middle.y) / away);
    let (wide, high) = (area.width / 2.0, area.height / 2.0);
    if form == Form::Circle {
        return 1.0 / (x / wide.max(0.01)).hypot(y / high.max(0.01));
    }
    let side = |half: f32, part: f32| {
        if part == 0.0 {
            f32::INFINITY
        } else {
            half / part.abs()
        }
    };
    side(wide, x).min(side(high, y))
}
