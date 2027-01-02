//! Made-up pictures and marks for tests.

use super::Letters;
use crate::mark::{Kind, Mark, MarkId, Shadow, Style};
use crate::sheet::{About, Sheet, Thing, ThingKind, Whole};
use openctrl_core::editor::{Area, Color, Point};
use std::sync::{Arc, LazyLock};
use tiny_skia::{Paint, Pixmap, Rect, Transform};

/// The same for all tests, because looking for all fonts takes a moment.
pub fn letters() -> Letters {
    static LETTERS: LazyLock<Letters> = LazyLock::new(Letters::new);
    LETTERS.clone()
}

pub fn sheet(ground: Pixmap, scale: f32, marks: Vec<Mark>) -> Sheet {
    Sheet {
        ground: Arc::new(ground),
        scale,
        things: Arc::new([]),
        marks: marks.into_iter().map(Arc::new).collect(),
        whole: Whole::default(),
        about: Arc::new(About::default()),
    }
}

pub fn paper(width: u32, height: u32, color: Color) -> Pixmap {
    let mut picture = Pixmap::new(width, height).expect("a picture with pixels");
    picture.fill(tiny_skia::Color::from_rgba8(color.0, color.1, color.2, 255));
    picture
}

pub fn mark(id: u32, kind: Kind) -> Mark {
    let style = Style::of(kind.tool());
    Mark {
        id: MarkId(id),
        kind,
        style,
        turned: 0.0,
        group: None,
        fixed: false,
    }
}

pub fn styled(id: u32, kind: Kind, change: impl FnOnce(&mut Style)) -> Mark {
    let mut mark = mark(id, kind);
    change(&mut mark.style);
    mark
}

pub fn at(x: f32, y: f32) -> Point {
    Point { x, y }
}

pub fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

pub fn fill(picture: &mut Pixmap, area: Area, Color(red, green, blue): Color) {
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, 255);
    let rect = Rect::from_xywh(area.x, area.y, area.width, area.height);
    picture.fill_rect(rect.expect("a box"), &paint, Transform::identity(), None);
}

/// One mark of each kind, at places that are spread over a picture of this size.
pub fn every_kind(width: f32, height: f32) -> Vec<Mark> {
    let x = |share: f32| width * share;
    let y = |share: f32| height * share;
    let wave = |at_x: f32, at_y: f32| {
        (0..60)
            .map(|step| {
                let step = step as f32;
                at(
                    x(at_x) + step * width / 500.0,
                    y(at_y) + (step / 5.0).sin() * height / 50.0,
                )
            })
            .collect::<Vec<_>>()
    };
    let small = |at_x: f32, at_y: f32| area(x(at_x), y(at_y), x(0.12), y(0.1));
    let kinds = vec![
        Kind::Arrow {
            from: at(x(0.05), y(0.1)),
            to: at(x(0.2), y(0.2)),
            bend: None,
        },
        Kind::Line {
            from: at(x(0.3), y(0.1)),
            to: at(x(0.45), y(0.12)),
            bend: Some(at(x(0.37), y(0.2))),
        },
        Kind::Pen(wave(0.5, 0.1)),
        Kind::Marker(vec![
            wave(0.7, 0.1),
            vec![at(x(0.7), y(0.2)), at(x(0.85), y(0.2))],
        ]),
        Kind::Shape(small(0.05, 0.3)),
        Kind::Symbol(small(0.25, 0.3)),
        Kind::Text {
            at: at(x(0.45), y(0.3)),
            width: None,
        },
        Kind::Bubble {
            area: small(0.7, 0.3),
            tip: at(x(0.65), y(0.5)),
        },
        Kind::Step(at(x(0.1), y(0.55))),
        Kind::Magnify {
            from: area(x(0.1), y(0.5), x(0.05), y(0.05)),
            at: area(x(0.25), y(0.5), x(0.15), y(0.15)),
        },
        Kind::Hide(vec![small(0.5, 0.55)]),
        Kind::Simplify {
            words: vec![small(0.7, 0.6)],
            pictures: vec![small(0.05, 0.75)],
        },
        Kind::Piece {
            pixels: Arc::new(paper(40, 30, Color::BLUE)),
            area: small(0.3, 0.75),
            things: Some(Arc::new([Thing {
                name: "The lake".into(),
                kind: ThingKind::Word { first: true },
                area: area(2.0, 3.5, 30.0, 9.0),
            }])),
        },
    ];
    let marks = (1..).zip(kinds).map(|(id, kind)| {
        styled(id, kind, |style| {
            style.words = "Free until Friday".to_owned();
            style.shadow = Some(Shadow::default());
        })
    });
    marks.collect()
}

/// Numbers that look like chance and are the same in every run.
pub struct Dice(pub u32);

impl Dice {
    /// From 0 up to this, but not this itself.
    pub fn below(&mut self, limit: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) % limit
    }
}

/// A picture with many small boxes of all colors, so that every pixel that is wrong can be seen.
pub fn colorful(width: u32, height: u32, seed: u32) -> Pixmap {
    let mut dice = Dice(seed);
    let mut picture = paper(width, height, Color::WHITE);
    for _ in 0..width * height / 60 {
        let place = area(
            dice.below(width) as f32,
            dice.below(height) as f32,
            dice.below(12) as f32 + 1.0,
            dice.below(12) as f32 + 1.0,
        );
        let color = Color(
            dice.below(256) as u8,
            dice.below(256) as u8,
            dice.below(256) as u8,
        );
        fill(&mut picture, place, color);
    }
    picture
}

pub fn pixel(picture: &Pixmap, x: u32, y: u32) -> Color {
    let pixel = picture
        .pixel(x, y)
        .expect("a place in the picture")
        .demultiply();
    Color(pixel.red(), pixel.green(), pixel.blue())
}

/// As if a person had taken it with the mouse. A magnifier looks at another place then.
pub fn moved(mark: &mut Mark, by: Point) {
    let to = |point: &mut Point| *point = at(point.x + by.x, point.y + by.y);
    let area = |area: &mut Area| {
        area.x += by.x;
        area.y += by.y;
    };
    match &mut mark.kind {
        Kind::Arrow {
            from,
            to: end,
            bend,
        }
        | Kind::Line {
            from,
            to: end,
            bend,
        } => {
            to(from);
            to(end);
            bend.iter_mut().for_each(to);
        }
        Kind::Pen(points) => points.iter_mut().for_each(to),
        Kind::Marker(strokes) => strokes.iter_mut().flatten().for_each(to),
        Kind::Shape(place) | Kind::Symbol(place) | Kind::Piece { area: place, .. } => area(place),
        Kind::Text { at, .. } | Kind::Step(at) => to(at),
        Kind::Bubble { area: place, tip } => {
            area(place);
            to(tip);
        }
        Kind::Magnify { from, .. } => area(from),
        Kind::Hide(areas) => areas.iter_mut().for_each(area),
        Kind::Simplify { words, pictures } => words.iter_mut().chain(pictures).for_each(area),
    }
}
