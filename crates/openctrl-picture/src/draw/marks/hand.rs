//! What is drawn by hand: the pen and the marker.

use crate::draw::part::{self, Part, round_stroke};
use crate::draw::trace::{Trace, between, circle, distance, polygon, polyline};
use crate::mark::Style;
use openctrl_core::editor::Point;
use tiny_skia::{LineCap, LineJoin, Path, PathBuilder};

/// Points that are closer, in parts of the width, say nothing about the line any more.
const CLOSE: f32 = 0.08;

/// `scale` is the size of a point in the picture.
pub fn pen(points: &[Point], style: &Style, scale: f32) -> Vec<Part> {
    let width = part::size(style.width, 0.5, 500.0) * scale;
    let points = thinned(points, width * CLOSE);
    let Some(path) = line(&points, style.smooth) else {
        let dab = points
            .first()
            .and_then(|at| dab(*at, width, style.square_tip));
        return dab
            .map(|path| Part::fill(path, style.color))
            .into_iter()
            .collect();
    };
    let mut stroke = round_stroke(width);
    if style.square_tip {
        stroke.line_cap = LineCap::Square;
        stroke.line_join = LineJoin::Miter;
        stroke.miter_limit = 2.0;
    }
    vec![Part::Line {
        path,
        color: style.color,
        cover: 1.0,
        stroke,
    }]
}

/// Broad strokes with straight ends, as a real one leaves them. They are one outline, so they do not get darker where they cross.
pub fn marker(strokes: &[Vec<Point>], style: &Style, scale: f32) -> Vec<Part> {
    let width = part::size(style.width, 1.0, 500.0) * scale;
    let mut lines = PathBuilder::new();
    let mut parts = Vec::new();
    for stroke in strokes {
        let points = thinned(stroke, width * CLOSE);
        match line(&points, style.smooth) {
            Some(path) => lines.push_path(&path),
            None => {
                let dab = points.first().and_then(|at| dab(*at, width, true));
                parts.extend(dab.map(|path| Part::fill(path, style.color)));
            }
        }
    }
    parts.extend(lines.finish().map(|path| {
        let mut stroke = round_stroke(width);
        stroke.line_cap = LineCap::Butt;
        Part::Line {
            path,
            color: style.color,
            cover: 1.0,
            stroke,
        }
    }));
    parts
}

/// Where the tip only touched the paper.
fn dab(at: Point, width: f32, square: bool) -> Option<Path> {
    let half = width / 2.0;
    if !square {
        return circle(at, half);
    }
    let corners = [(-half, -half), (half, -half), (half, half), (-half, half)];
    polygon(&corners.map(|(x, y)| Point {
        x: at.x + x,
        y: at.y + y,
    }))
}

/// Without places that are none, and without those that lie on top of each other. The last one always stays.
fn thinned(points: &[Point], least: f32) -> Vec<Point> {
    let mut kept: Vec<Point> = Vec::new();
    let mut left_out = None;
    for point in points.iter().filter_map(|point| part::sound_point(*point)) {
        if kept
            .last()
            .is_some_and(|last| distance(*last, point) < least)
        {
            left_out = Some(point);
        } else {
            kept.push(point);
            left_out = None;
        }
    }
    if let Some((point, last)) = left_out.zip(kept.iter_mut().skip(1).last()) {
        *last = point;
    }
    kept
}

/// Nothing if the pen did not move.
fn line(points: &[Point], smooth: bool) -> Option<Path> {
    if points.len() < 2 {
        return None;
    }
    if !smooth || points.len() == 2 {
        return polyline(points);
    }
    let points = calmed(points);
    let mut trace = Trace::from(points[0]).to(between(points[0], points[1], 0.5));
    for pair in points[1..].windows(2) {
        trace = trace.bow(pair[0], between(pair[0], pair[1], 0.5));
    }
    trace.to(points[points.len() - 1]).done()
}

/// Takes the shaking of a hand out, but leaves both ends where they are.
fn calmed(points: &[Point]) -> Vec<Point> {
    let mut calm = points.to_vec();
    for _ in 0..2 {
        let old = calm.clone();
        for (at, three) in old.windows(3).enumerate() {
            calm[at + 1] = between(three[1], between(three[0], three[2], 0.5), 0.5);
        }
    }
    calm
}
