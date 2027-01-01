//! The outlines of bubbles, each in one line with its tip, so that an edge goes around both.

use crate::draw::trace::{Trace, between, distance, on_oval, point, round_box_with};
use openctrl_core::editor::{Area, Point};
use tiny_skia::Path;

/// On which side of a bubble something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Right,
    Below,
    Left,
}

impl Side {
    /// As seen from the middle, and measured in sizes of the bubble. So a wide one has more that is above and below.
    pub fn towards(body: Area, place: Point) -> Side {
        let middle = body.center();
        let across = (place.x - middle.x) / body.width.max(1.0);
        let down = (place.y - middle.y) / body.height.max(1.0);
        if across.abs() > down.abs() {
            if across > 0.0 {
                Side::Right
            } else {
                Side::Left
            }
        } else if down > 0.0 {
            Side::Below
        } else {
            Side::Above
        }
    }

    /// The point of this side that is closest to the place, but so far from the corners, as a part of the side.
    pub fn nearest(self, body: Area, place: Point, corner: f32) -> Point {
        let along = |begin: f32, size: f32, at: f32| {
            let free = size * corner;
            at.clamp(begin + free, (begin + size - free).max(begin + free))
        };
        let x = along(body.x, body.width, place.x);
        let y = along(body.y, body.height, place.y);
        match self {
            Side::Above => point(x, body.y),
            Side::Below => point(x, body.bottom()),
            Side::Left => point(body.x, y),
            Side::Right => point(body.right(), y),
        }
    }

    fn lies_flat(self) -> bool {
        matches!(self, Side::Above | Side::Below)
    }
}

/// A box with a tip that grows out of the side towards the place. `scale` is the size of a point, here and below.
pub fn boxed(body: Area, radius: f32, tip: Option<Point>, scale: f32) -> Option<Path> {
    let radius = radius.min(body.width / 2.0).min(body.height / 2.0);
    let Some(tip) = tip else {
        return round_box_with(body, radius, |trace, _| trace);
    };
    let side = Side::towards(body, tip);
    let (one, other) = foot(body, side, tip, radius, scale);
    round_box_with(body, radius, |trace, at| {
        if at == side as usize {
            trace.to(one).to(tip).to(other)
        } else {
            trace
        }
    })
}

/// Where a tip begins and ends on its side, in the direction in which the outline goes.
fn foot(body: Area, side: Side, tip: Point, radius: f32, scale: f32) -> (Point, Point) {
    let long = if side.lies_flat() {
        body.width
    } else {
        body.height
    };
    let free = (long - 2.0 * radius).max(0.0);
    let half = (body.width.min(body.height) * 0.22)
        .clamp(5.0 * scale, 11.0 * scale)
        .min(free / 2.0);
    let corner = if long > 0.0 {
        (radius + half) / long
    } else {
        0.0
    };
    // Between the closest point and the middle, which looks calmer than a tip at the very end.
    let closest = side.nearest(body, tip, corner.min(0.5));
    let middle = side.nearest(body, body.center(), corner.min(0.5));
    let at = between(middle, closest, 0.75);
    let (x, y) = if side.lies_flat() {
        (half, 0.0)
    } else {
        (0.0, half)
    };
    let (before, after) = (point(at.x - x, at.y - y), point(at.x + x, at.y + y));
    match side {
        Side::Above | Side::Right => (before, after),
        Side::Below | Side::Left => (after, before),
    }
}

/// In which direction the place is, in parts of a whole turn of an oval.
fn turn_to(body: Area, place: Point) -> f32 {
    let middle = body.center();
    let across = (place.x - middle.x) / body.width.max(1.0);
    let down = (place.y - middle.y) / body.height.max(1.0);
    down.atan2(across) / std::f32::consts::TAU
}

pub fn oval(body: Area, tip: Option<Point>, scale: f32) -> Option<Path> {
    let Some(tip) = tip else {
        return crate::draw::trace::oval(body);
    };
    let turn = turn_to(body, tip);
    let around = (body.width + body.height) * std::f32::consts::PI / 2.0;
    let half = (10.0 * scale / around).clamp(0.02, 0.06);
    Trace::from(on_oval(body, turn + half))
        .arc(body, turn + half, turn + 1.0 - half)
        .to(tip)
        .close()
        .done()
}

/// Round bulges side by side. With a tip, the one in its direction makes room for it.
pub fn cloud(body: Area, tip: Option<Point>, scale: f32) -> Option<Path> {
    let out = (body.height * 0.1).clamp(3.0 * scale, 14.0 * scale);
    let core = body.grown(-out);
    if core.width <= 0.0 || core.height <= 0.0 {
        return crate::draw::trace::oval(body);
    }
    let around = (core.width + core.height) * std::f32::consts::PI / 2.0;
    let count = (around / (out * 4.6)).round().clamp(7.0, 24.0) as usize;
    let turn = tip.map_or(0.06, |tip| turn_to(body, tip));
    // The last piece lies around the direction of the tip, and is only as wide as the tip needs it.
    let gap = tip.map(|_| (out * 2.0).clamp(8.0 * scale, 20.0 * scale));
    let places = place_evenly(core, turn, count, gap);
    let mut trace = Trace::from(places[0]);
    for (at, pair) in places.windows(2).enumerate() {
        if let Some(tip) = tip.filter(|_| at == count - 1) {
            trace = trace.to(tip).to(pair[1]);
            continue;
        }
        // Straight away from the two ends, so that every bulge is the same on both sides.
        let (across, down) = (pair[1].x - pair[0].x, pair[1].y - pair[0].y);
        let bulge = |from: Point, aside: f32| {
            point(
                from.x + down * 0.62 + across * aside,
                from.y - across * 0.62 + down * aside,
            )
        };
        trace = trace.curve(bulge(pair[0], -0.12), bulge(pair[1], 0.12), pair[1]);
    }
    trace.close().done()
}

/// Points on an oval with about the same way between them. The last piece, from the last but one to the last, lies around `turn` and
/// can have another length, but not a larger one.
fn place_evenly(oval: Area, turn: f32, count: usize, last: Option<f32>) -> Vec<Point> {
    const STEPS: usize = 240;
    let fine: Vec<Point> = (0..=STEPS)
        .map(|step| on_oval(oval, turn + step as f32 / STEPS as f32))
        .collect();
    let all: f32 = fine.windows(2).map(|pair| distance(pair[0], pair[1])).sum();
    let step = all / count as f32;
    let last = last.map_or(step, |last| last.min(step));
    let step = (all - last) / (count - 1) as f32;
    let mut places = Vec::with_capacity(count + 1);
    let mut passed = 0.0;
    for pair in fine.windows(2) {
        let piece = distance(pair[0], pair[1]);
        let next = last / 2.0 + step * places.len() as f32;
        if passed + piece >= next && places.len() < count && piece > 0.0 {
            places.push(between(pair[0], pair[1], (next - passed) / piece));
        }
        passed += piece;
    }
    while places.len() < count {
        places.push(fine[STEPS]);
    }
    places.push(places[0]);
    places
}

/// Spikes all around, and the one towards the place reaches it.
pub fn shout(body: Area, tip: Option<Point>) -> Option<Path> {
    const SPIKES: usize = 14;
    // Not all the same, or it would look like a cogwheel.
    const LONG: [f32; 7] = [1.0, 0.9, 0.97, 0.86, 1.0, 0.92, 0.88];
    let start = tip.map_or(-0.25, |tip| turn_to(body, tip));
    let middle = body.center();
    let at =
        |spike: f32, far: f32| between(middle, on_oval(body, start + spike / SPIKES as f32), far);
    let mut trace = Trace::from(tip.unwrap_or_else(|| at(0.0, 1.0)));
    for spike in 0..SPIKES {
        if spike > 0 {
            trace = trace.to(at(spike as f32, LONG[spike % LONG.len()]));
        }
        trace = trace.to(at(spike as f32 + 0.5, 0.76));
    }
    trace.close().done()
}

/// The whole box is an arrow. If the place is far away, there is a neck between box and head.
pub fn arrow_box(body: Area, tip: Option<Point>, scale: f32) -> Option<Path> {
    let Some(tip) = tip else {
        return boxed(body, 3.0 * scale, None, scale);
    };
    let side = Side::towards(body, tip);
    // Everything is counted for a tip on the right, and turned at the end.
    let (high, far) = match side {
        Side::Left => (body.height, body.x - tip.x),
        Side::Right => (body.height, tip.x - body.right()),
        Side::Above => (body.width, body.y - tip.y),
        Side::Below => (body.width, tip.y - body.bottom()),
    };
    let thick = high.min(46.0 * scale);
    let head = far.min(thick * 0.62);
    let start = side.nearest(body, tip, (thick * 0.3 / high).min(0.5));
    let back = between(start, tip, 1.0 - head / far.max(0.01));
    let (x, y) = if side.lies_flat() {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    };
    let (x, y) = match side {
        Side::Above | Side::Right => (x, y),
        Side::Below | Side::Left => (-x, -y),
    };
    let beside = |at: Point, by: f32| point(at.x + x * by, at.y + y * by);
    let (neck, wide) = (thick * 0.24, thick * 0.56);
    round_box_with(body, 3.0 * scale, |trace, at| {
        if at != side as usize {
            return trace;
        }
        let trace = if far > head + 0.5 {
            trace.to(beside(start, -neck)).to(beside(back, -neck))
        } else {
            trace.to(beside(start, -neck)).to(beside(start, -neck))
        };
        trace
            .to(beside(back, -wide))
            .to(tip)
            .to(beside(back, wide))
            .to(beside(back, neck))
            .to(beside(start, neck))
    })
}

/// A sheet whose lower right corner is missing, because it is turned up.
pub fn sheet(body: Area, fold: f32, tip: Option<Point>, scale: f32) -> Option<Path> {
    let (right, bottom) = (body.right(), body.bottom());
    let feet = tip.map(|tip| {
        let side = Side::towards(body, tip);
        // The tip keeps away from the corner that is turned up.
        let calm = match side {
            Side::Below => Area {
                width: body.width - fold,
                ..body
            },
            Side::Right => Area {
                height: body.height - fold,
                ..body
            },
            Side::Above | Side::Left => body,
        };
        let (one, other) = foot(calm, side, tip, 2.0 * scale, scale);
        (side, [one, tip, other])
    });
    let with_tip = |trace: Trace, at: Side| match &feet {
        Some((side, points)) if *side == at => {
            points.iter().fold(trace, |trace, point| trace.to(*point))
        }
        _ => trace,
    };
    let trace = with_tip(Trace::from(point(body.x, body.y)), Side::Above);
    let trace = with_tip(trace.to(point(right, body.y)), Side::Right);
    let trace = trace
        .to(point(right, bottom - fold))
        .to(point(right - fold, bottom));
    let trace = with_tip(trace, Side::Below).to(point(body.x, bottom));
    with_tip(trace, Side::Left).close().done()
}
