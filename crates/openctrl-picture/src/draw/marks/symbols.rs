//! The symbols. All are drawn here, in one look: a full body in the color of the mark, round corners, and details that are white, or
//! dark on a light body.

use crate::draw::part::{self, Part};
use crate::draw::trace::{Trace, around, circle, oval, point, polygon, polyline, round_box};
use openctrl_core::editor::{Area, Color, Symbol};
use tiny_skia::{Path, Transform};

/// The side of the square in which they are drawn.
const SIDE: f32 = 100.0;

/// Puts a symbol together.
struct Drawing {
    color: Color,
    detail: Color,
    parts: Vec<Part>,
}

/// Around the body, if the person wants one.
#[derive(Clone, Copy)]
pub struct Edge {
    pub color: Color,
    /// In pixels of the picture.
    pub width: f32,
}

/// In the middle of the area, as large as fits. A symbol is never pulled wide.
pub fn parts(symbol: &Symbol, area: Area, color: Color, edge: Option<Edge>) -> Vec<Part> {
    let size = area.width.min(area.height);
    if size <= 0.0 {
        return Vec::new();
    }
    let middle = area.center();
    let scale = size / SIDE;
    let place = Transform::from_row(
        scale,
        0.0,
        0.0,
        scale,
        middle.x - size / 2.0,
        middle.y - size / 2.0,
    );
    let mut drawing = Drawing {
        color,
        detail: detail_on(color),
        parts: Vec::new(),
    };
    drawing.draw(symbol);
    let edges = edge.iter().flat_map(|edge| {
        let body = drawing.parts.iter();
        body.filter_map(|part| edged(part, color, *edge, scale))
    });
    let all = edges.chain(drawing.parts.iter().cloned());
    all.filter_map(|part| placed(part, place, scale)).collect()
}

/// White can be seen on everything but a light color.
pub fn detail_on(color: Color) -> Color {
    if part::light(color) > 0.6 {
        Color::INK
    } else {
        Color::WHITE
    }
}

/// The same part with more of it on all sides, in the color of the edge. Nothing for a detail.
fn edged(part: &Part, body: Color, edge: Edge, scale: f32) -> Option<Part> {
    let more = 2.0 * edge.width / scale;
    match part {
        Part::Fill { path, color, .. } if *color == body => {
            Some(Part::line(path.clone(), edge.color, more))
        }
        Part::Line {
            path,
            color,
            stroke,
            ..
        } if *color == body => Some(Part::line(path.clone(), edge.color, stroke.width + more)),
        _ => None,
    }
}

fn placed(part: Part, place: Transform, scale: f32) -> Option<Part> {
    Some(match part {
        Part::Fill { path, color, cover } => Part::Fill {
            path: path.transform(place)?,
            color,
            cover,
        },
        Part::Line {
            path,
            color,
            cover,
            mut stroke,
        } => {
            stroke.width *= scale;
            Part::Line {
                path: path.transform(place)?,
                color,
                cover,
                stroke,
            }
        }
        picture @ Part::Picture { .. } => picture,
    })
}

impl Drawing {
    fn body(&mut self, path: Option<Path>) {
        self.parts
            .extend(path.map(|path| Part::fill(path, self.color)));
    }

    /// With corners that are `by` rounder.
    fn round_body(&mut self, path: Option<Path>, by: f32) {
        if let Some(path) = &path {
            self.parts
                .push(Part::line(path.clone(), self.color, 2.0 * by));
        }
        self.body(path);
    }

    fn bar(&mut self, points: &[(f32, f32)], width: f32) {
        let path = polyline(
            &points
                .iter()
                .map(|(x, y)| point(*x, *y))
                .collect::<Vec<_>>(),
        );
        self.parts
            .extend(path.map(|path| Part::line(path, self.color, width)));
    }

    fn detail(&mut self, path: Option<Path>) {
        self.parts
            .extend(path.map(|path| Part::fill(path, self.detail)));
    }

    fn stroke(&mut self, path: Option<Path>, width: f32) {
        self.parts
            .extend(path.map(|path| Part::line(path, self.detail, width)));
    }

    fn line(&mut self, points: &[(f32, f32)], width: f32) {
        let path = polyline(
            &points
                .iter()
                .map(|(x, y)| point(*x, *y))
                .collect::<Vec<_>>(),
        );
        self.stroke(path, width);
    }

    fn dot(&mut self, x: f32, y: f32, radius: f32) {
        self.detail(circle(point(x, y), radius));
    }

    fn plate(&mut self) {
        self.body(circle(point(50.0, 50.0), 46.0));
    }

    fn draw(&mut self, symbol: &Symbol) {
        match symbol {
            Symbol::Check => {
                self.plate();
                self.line(&[(29.0, 52.0), (44.0, 66.5), (72.0, 36.0)], 10.0);
            }
            Symbol::Cross => {
                self.plate();
                self.line(&[(34.0, 34.0), (66.0, 66.0)], 10.0);
                self.line(&[(66.0, 34.0), (34.0, 66.0)], 10.0);
            }
            Symbol::Question => self.question(),
            Symbol::Exclamation => {
                self.plate();
                self.line(&[(50.0, 26.0), (50.0, 55.0)], 10.0);
                self.dot(50.0, 73.0, 6.2);
            }
            Symbol::Star => self.star(),
            Symbol::Heart => self.heart(),
            Symbol::Plus => {
                self.plate();
                self.line(&[(50.0, 29.0), (50.0, 71.0)], 10.0);
                self.line(&[(29.0, 50.0), (71.0, 50.0)], 10.0);
            }
            Symbol::Minus => {
                self.plate();
                self.line(&[(29.0, 50.0), (71.0, 50.0)], 10.0);
            }
            Symbol::Pointer => self.pointer(),
            Symbol::Hand => self.hand(),
            Symbol::Pin => self.pin(),
            Symbol::Flag => self.flag(),
            Symbol::Lamp => self.lamp(),
            Symbol::Lock => self.lock(),
            Symbol::Warning => self.warning(),
            Symbol::Info => {
                self.plate();
                self.dot(50.0, 28.0, 6.4);
                self.line(&[(50.0, 46.0), (50.0, 73.0)], 10.0);
            }
            Symbol::ThumbUp => self.thumb(false),
            Symbol::ThumbDown => self.thumb(true),
            Symbol::Smile => self.smile(),
            Symbol::Fire => self.fire(),
            Symbol::Clock => {
                self.plate();
                self.line(&[(50.0, 24.0), (50.0, 51.0), (67.0, 61.0)], 8.5);
            }
            Symbol::Eye => self.eye(),
            Symbol::Person => self.person(),
            Symbol::Key => self.key(),
            Symbol::Own(_) => self.missing(),
        }
    }

    fn question(&mut self) {
        self.plate();
        let hook = Trace::from(point(36.5, 39.0))
            .curve(point(36.5, 30.0), point(42.5, 24.5), point(50.5, 24.5))
            .curve(point(58.5, 24.5), point(64.5, 30.0), point(64.5, 37.5))
            .curve(point(64.5, 47.5), point(50.0, 48.5), point(50.0, 58.5));
        self.stroke(hook.done(), 9.5);
        self.dot(50.0, 74.5, 6.2);
    }

    fn star(&mut self) {
        let corners: Vec<_> = (0..10)
            .map(|at| {
                let turn = (at as f32 / 10.0 - 0.25) * std::f32::consts::TAU;
                let far = if at % 2 == 0 { 42.0 } else { 20.5 };
                point(50.0 + turn.cos() * far, 53.0 + turn.sin() * far)
            })
            .collect();
        self.round_body(polygon(&corners), 5.0);
    }

    fn heart(&mut self) {
        let half = Trace::from(point(50.0, 90.0))
            .curve(point(22.0, 69.0), point(5.0, 53.0), point(5.0, 34.0))
            .curve(point(5.0, 19.0), point(16.0, 9.0), point(29.0, 9.0))
            .curve(point(38.0, 9.0), point(46.0, 14.0), point(50.0, 22.0));
        let whole = half
            .curve(point(54.0, 14.0), point(62.0, 9.0), point(71.0, 9.0))
            .curve(point(84.0, 9.0), point(95.0, 19.0), point(95.0, 34.0))
            .curve(point(95.0, 53.0), point(78.0, 69.0), point(50.0, 90.0));
        self.body(whole.close().done());
    }

    /// With a light border, so that it is seen on its own color, too.
    fn pointer(&mut self) {
        let corners = [
            (24.0, 9.0),
            (24.0, 78.0),
            (40.5, 63.0),
            (51.5, 89.0),
            (63.5, 84.0),
            (52.5, 58.5),
            (75.0, 58.5),
        ];
        let path = polygon(&corners.map(|(x, y)| point(x, y)));
        self.stroke(path.clone(), 14.0);
        self.round_body(path, 2.5);
    }

    /// One finger points up, and the others are folded.
    fn hand(&mut self) {
        let palm = Trace::from(point(35.0, 48.0))
            .to(point(87.0, 56.0))
            .curve(point(87.0, 68.0), point(85.0, 74.0), point(80.0, 84.0))
            .to(point(80.0, 92.0))
            .to(point(45.0, 92.0))
            .curve(point(42.0, 82.0), point(35.0, 78.0), point(35.0, 66.0));
        self.round_body(palm.close().done(), 2.0);
        self.bar(&[(41.0, 13.0), (41.0, 60.0)], 15.0);
        self.bar(&[(56.0, 42.0), (56.0, 60.0)], 14.0);
        self.bar(&[(69.5, 45.0), (69.5, 62.0)], 13.5);
        self.bar(&[(82.0, 50.0), (82.0, 62.0)], 13.0);
        self.bar(&[(19.0, 53.0), (30.0, 62.0), (42.0, 82.0)], 13.0);
        for x in [48.8, 62.8, 75.9] {
            self.line(&[(x, 51.0), (x, 62.0)], 2.6);
        }
    }

    fn pin(&mut self) {
        let drop = Trace::from(point(50.0, 96.0))
            .curve(point(44.0, 82.0), point(17.0, 62.0), point(17.0, 37.0))
            .arc(around(point(50.0, 37.0), 33.0), 0.5, 1.0)
            .curve(point(83.0, 62.0), point(56.0, 82.0), point(50.0, 96.0));
        self.round_body(drop.close().done(), 1.0);
        self.dot(50.0, 37.0, 12.5);
    }

    fn flag(&mut self) {
        let cloth = Trace::from(point(24.0, 14.0))
            .curve(point(38.0, 6.0), point(50.0, 8.0), point(61.0, 13.5))
            .curve(point(72.0, 19.0), point(80.0, 18.0), point(90.0, 13.5))
            .to(point(90.0, 54.0))
            .curve(point(80.0, 58.5), point(72.0, 59.5), point(61.0, 54.0))
            .curve(point(50.0, 48.5), point(38.0, 46.5), point(24.0, 54.5));
        self.round_body(cloth.close().done(), 2.5);
        self.bar(&[(20.0, 9.0), (20.0, 92.0)], 8.5);
    }

    fn lamp(&mut self) {
        let bulb = Trace::from(point(36.0, 69.0))
            .curve(point(36.0, 58.0), point(18.0, 55.0), point(18.0, 37.0))
            .arc(around(point(50.0, 37.0), 32.0), 0.5, 1.0)
            .curve(point(82.0, 55.0), point(64.0, 58.0), point(64.0, 69.0));
        self.round_body(bulb.close().done(), 1.5);
        self.bar(&[(40.0, 79.5), (60.0, 79.5)], 7.5);
        self.bar(&[(45.5, 90.5), (54.5, 90.5)], 7.5);
        let shine = Trace::from(point(32.0, 37.0)).arc(around(point(50.0, 37.0), 18.0), 0.5, 0.75);
        self.stroke(shine.done(), 6.0);
    }

    fn lock(&mut self) {
        let bow = Trace::from(point(31.0, 48.0))
            .to(point(31.0, 29.0))
            .arc(around(point(50.0, 29.0), 19.0), 0.5, 1.0)
            .to(point(69.0, 48.0));
        let bow = bow.done().map(|path| Part::line(path, self.color, 10.5));
        self.parts.extend(bow);
        let chest = Area {
            x: 15.0,
            y: 43.0,
            width: 70.0,
            height: 52.0,
        };
        self.body(round_box(chest, 11.0));
        self.dot(50.0, 64.0, 7.0);
        self.line(&[(50.0, 64.0), (50.0, 77.0)], 6.5);
    }

    fn warning(&mut self) {
        let corners = [(50.0, 15.0), (88.0, 82.0), (12.0, 82.0)];
        self.round_body(polygon(&corners.map(|(x, y)| point(x, y))), 9.0);
        self.line(&[(50.0, 37.0), (50.0, 57.0)], 9.5);
        self.dot(50.0, 73.5, 6.0);
    }

    fn thumb(&mut self, down: bool) {
        let y = |y: f32| if down { 100.0 - y } else { y };
        let at = |x: f32, down: f32| point(x, y(down));
        let hand = Trace::from(at(35.0, 47.0))
            .to(at(49.0, 14.0))
            .curve(at(59.0, 12.0), at(64.0, 20.0), at(62.0, 29.0))
            .to(at(59.5, 41.0))
            .to(at(83.0, 41.0))
            .curve(at(90.0, 41.0), at(93.0, 46.0), at(92.0, 52.0))
            .to(at(86.0, 81.0))
            .curve(at(85.0, 86.0), at(82.0, 88.0), at(77.0, 88.0))
            .to(at(35.0, 88.0));
        self.round_body(hand.close().done(), 3.5);
        let cuff = Area {
            x: 5.0,
            y: y(45.0).min(y(91.5)),
            width: 20.0,
            height: 46.5,
        };
        self.body(round_box(cuff, 5.0));
    }

    fn smile(&mut self) {
        self.plate();
        for x in [35.5, 64.5] {
            self.detail(oval(Area {
                x: x - 5.2,
                y: 32.0,
                width: 10.4,
                height: 14.0,
            }));
        }
        let mouth = Trace::from(point(29.0, 59.0)).curve(
            point(36.0, 77.0),
            point(64.0, 77.0),
            point(71.0, 59.0),
        );
        self.stroke(mouth.done(), 7.5);
    }

    fn fire(&mut self) {
        let flame = Trace::from(point(53.0, 5.0))
            .curve(point(56.0, 24.0), point(83.0, 35.0), point(83.0, 62.0))
            .curve(point(83.0, 82.0), point(69.0, 95.0), point(50.0, 95.0))
            .curve(point(31.0, 95.0), point(17.0, 82.0), point(17.0, 63.0))
            .curve(point(17.0, 50.0), point(24.0, 41.0), point(30.0, 32.0))
            .curve(point(31.5, 40.0), point(35.0, 45.0), point(41.0, 47.0))
            .curve(point(38.0, 31.0), point(42.0, 15.0), point(53.0, 5.0));
        self.round_body(flame.close().done(), 1.5);
        let heart = Trace::from(point(52.0, 53.0))
            .curve(point(53.0, 63.0), point(66.0, 66.0), point(66.0, 77.0))
            .curve(point(66.0, 85.5), point(59.0, 90.5), point(50.0, 90.5))
            .curve(point(41.0, 90.5), point(34.0, 85.0), point(34.0, 76.5))
            .curve(point(34.0, 66.5), point(45.5, 64.0), point(52.0, 53.0));
        self.detail(heart.close().done());
    }

    fn eye(&mut self) {
        let lid = Trace::from(point(5.0, 50.0))
            .curve(point(19.0, 28.0), point(34.0, 19.0), point(50.0, 19.0))
            .curve(point(66.0, 19.0), point(81.0, 28.0), point(95.0, 50.0))
            .curve(point(81.0, 72.0), point(66.0, 81.0), point(50.0, 81.0))
            .curve(point(34.0, 81.0), point(19.0, 72.0), point(5.0, 50.0));
        self.round_body(lid.close().done(), 2.0);
        self.dot(50.0, 50.0, 20.5);
        self.body(circle(point(50.0, 50.0), 11.5));
        self.dot(54.0, 46.0, 3.6);
    }

    fn person(&mut self) {
        self.body(circle(point(50.0, 29.0), 21.0));
        let shoulders = Trace::from(point(13.0, 92.0))
            .curve(point(13.0, 68.0), point(28.0, 56.0), point(50.0, 56.0))
            .curve(point(72.0, 56.0), point(87.0, 68.0), point(87.0, 92.0));
        self.round_body(shoulders.close().done(), 3.0);
    }

    /// With the teeth at the top right, like a key that is about to be turned.
    fn key(&mut self) {
        self.bar(&[(40.0, 60.0), (86.0, 14.0)], 12.0);
        self.bar(&[(66.0, 34.0), (80.0, 48.0)], 11.0);
        self.bar(&[(80.0, 20.0), (91.0, 31.0)], 11.0);
        self.body(circle(point(31.0, 69.0), 25.0));
        self.dot(31.0, 69.0, 9.5);
    }

    /// For an own symbol whose picture is not there any more. A mark that nobody sees could not be deleted either.
    fn missing(&mut self) {
        let all = Area {
            x: 8.0,
            y: 8.0,
            width: 84.0,
            height: 84.0,
        };
        let frame = round_box(all, 14.0).map(|path| Part::line(path, self.color, 7.0));
        self.parts.extend(frame);
        self.bar(&[(34.0, 34.0), (66.0, 66.0)], 8.0);
        self.bar(&[(66.0, 34.0), (34.0, 66.0)], 8.0);
    }
}
