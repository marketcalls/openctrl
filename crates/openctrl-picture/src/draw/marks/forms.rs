//! Boxes, circles and the other forms.

use crate::draw::part::{self, Part};
use crate::draw::trace::{Pencil, Trace, oval, point, polygon, round_box};
use crate::mark::Style;
use openctrl_core::editor::{Area, Form, Point};
use tiny_skia::Path;

/// How far down the middle of the circle of a drop is. Of the whole height.
const DROP_IS_ROUND_AT: f32 = 0.43;

/// `scale` is the size of a point in the picture.
pub fn parts(area: Area, style: &Style, scale: f32) -> Vec<Part> {
    let Some(path) = outline(style.form, area, scale) else {
        return Vec::new();
    };
    let inside = style.inside.map(|color| Part::fill(path.clone(), color));
    let width = part::size(style.edge_width, 0.0, 500.0) * scale;
    let edge = style.edge.filter(|_| width > 0.0).map(|color| Pencil {
        color,
        width,
        dashes: style.line,
        sharp: style.form == Form::Box && style.line == openctrl_core::editor::Dashes::Full,
    });
    let straight = !matches!(style.form, Form::Circle | Form::RoundedBox | Form::Drop);
    let edge = edge.map(|pencil| pencil.closed(&path, straight));
    inside
        .into_iter()
        .chain(edge.into_iter().flatten())
        .collect()
}

/// A form that fills the area.
pub fn outline(form: Form, area: Area, scale: f32) -> Option<Path> {
    let at = |x: f32, y: f32| point(area.x + area.width * x, area.y + area.height * y);
    match form {
        Form::Box => polygon(&[at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)]),
        Form::Circle => oval(area),
        Form::RoundedBox => {
            let short = area.width.min(area.height);
            round_box(area, (12.0 * scale).min(short * 0.3))
        }
        Form::Triangle => polygon(&[at(0.5, 0.0), at(1.0, 1.0), at(0.0, 1.0)]),
        Form::Star => polygon(&star(area)),
        Form::Hexagon => polygon(&[
            at(0.5, 0.0),
            at(1.0, 0.25),
            at(1.0, 0.75),
            at(0.5, 1.0),
            at(0.0, 0.75),
            at(0.0, 0.25),
        ]),
        Form::Diamond => polygon(&[at(0.5, 0.0), at(1.0, 0.5), at(0.5, 1.0), at(0.0, 0.5)]),
        Form::Drop => drop(area),
    }
}

/// The upper half of a circle, and from its ends down to one point.
fn drop(area: Area) -> Option<Path> {
    let at = |x: f32, y: f32| point(area.x + area.width * x, area.y + area.height * y);
    let round = Area {
        height: area.height * 2.0 * DROP_IS_ROUND_AT,
        ..area
    };
    Trace::from(at(0.5, 1.0))
        .curve(at(0.36, 0.82), at(0.0, 0.71), at(0.0, DROP_IS_ROUND_AT))
        .arc(round, 0.5, 1.0)
        .curve(at(1.0, 0.71), at(0.64, 0.82), at(0.5, 1.0))
        .close()
        .done()
}

/// Five points. It touches all four sides of its area, which a star in a circle would not.
fn star(area: Area) -> Vec<Point> {
    let corners: Vec<Point> = (0..10)
        .map(|at| {
            let turn = (at as f32 / 10.0 - 0.25) * std::f32::consts::TAU;
            let far = if at % 2 == 0 { 1.0 } else { 0.45 };
            point(turn.cos() * far, turn.sin() * far)
        })
        .collect();
    let most = |of: fn(&Point) -> f32| corners.iter().map(of).fold(f32::MIN, f32::max);
    let (wide, low) = (most(|corner| corner.x), most(|corner| corner.y));
    corners
        .iter()
        .map(|corner| {
            point(
                area.x + area.width * (corner.x / wide + 1.0) / 2.0,
                area.y + area.height * (corner.y + 1.0) / (low + 1.0),
            )
        })
        .collect()
}

/// Where a number lies best in a form, and how large it can be: the middle, and a part of the whole size.
pub fn room(form: Form, area: Area) -> (Point, f32) {
    let (down, size) = match form {
        Form::Triangle => (0.64, 0.5),
        Form::Star => (0.54, 0.5),
        Form::Diamond => (0.5, 0.58),
        Form::Drop => (DROP_IS_ROUND_AT, 0.62),
        Form::Circle | Form::Hexagon => (0.5, 0.72),
        Form::Box | Form::RoundedBox => (0.5, 0.78),
    };
    let middle = point(area.x + area.width / 2.0, area.y + area.height * down);
    (middle, size)
}
