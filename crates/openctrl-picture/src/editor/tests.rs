//! What a person sees of the editor. The size of words comes from the fonts of this computer, so no test counts on a certain one.

mod anything;
mod arranging;
mod covering;
mod effects;
mod finding;
mod mouse;
mod parts;
mod picture;
mod putting;
mod series;
mod styling;
mod undoing;

use super::shape::{to_area, turned_box};
use super::*;
use crate::mark::{Kind, Mark};
use crate::sheet::{About, Thing, ThingKind, Whole};
use openctrl_core::editor::{Area, At, Color, Nth, Order, Point, Setting, Side, Spot, Tool, Which};
use std::sync::OnceLock;

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

/// Loading the fonts takes a moment, so all tests share them.
fn letters() -> Letters {
    static LETTERS: OnceLock<Letters> = OnceLock::new();
    LETTERS.get_or_init(Letters::new).clone()
}

fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

fn point(x: f32, y: f32) -> Point {
    Point { x, y }
}

fn thing(name: &str, kind: ThingKind, area: Area) -> Thing {
    Thing {
        name: name.into(),
        kind,
        area,
    }
}

fn sheet(width: u32, height: u32, scale: f32, things: Vec<Thing>) -> Sheet {
    Sheet {
        ground: Arc::new(Pixmap::new(width, height).unwrap()),
        scale,
        things: things.into(),
        marks: Vec::new(),
        whole: Whole::default(),
        about: Arc::new(About::default()),
    }
}

const SAVE: Area = Area {
    x: 300.0,
    y: 250.0,
    width: 80.0,
    height: 24.0,
};
const CANCEL: Area = Area { x: 420.0, ..SAVE };
const PRICE: Area = Area {
    x: 60.0,
    y: 80.0,
    width: 90.0,
    height: 20.0,
};

/// 800 by 600 points with two buttons and a price.
fn page(scale: f32) -> Editor {
    let on = |area: Area| at_scale(area, scale);
    let things = vec![
        thing("Save", ThingKind::Control, on(SAVE)),
        thing("Cancel", ThingKind::Control, on(CANCEL)),
        thing("Price 20", ThingKind::Text, on(PRICE)),
    ];
    let side = |points: f32| (points * scale) as u32;
    Editor::new(sheet(side(800.0), side(600.0), scale, things), letters())
}

fn at_scale(it: Area, scale: f32) -> Area {
    area(
        it.x * scale,
        it.y * scale,
        it.width * scale,
        it.height * scale,
    )
}

/// Another picture without a word in it.
fn plain_one(picture: Pixmap, scale: f32) -> Neighbor {
    Neighbor {
        picture: Arc::new(picture),
        scale,
        things: Some(Arc::new([])),
    }
}

/// 800 by 600 pixels with nothing in it.
fn empty() -> Editor {
    Editor::new(sheet(800, 600, 1.0, Vec::new()), letters())
}

fn named(name: &str) -> At {
    At::Named(name.into())
}

fn put_with(tool: Tool, at: At, settings: Vec<Setting>) -> Order {
    Order::Put { tool, settings, at }
}

fn put(tool: Tool, at: At) -> Order {
    put_with(tool, at, Vec::new())
}

fn words(text: &str) -> Vec<Setting> {
    vec![Setting::Words(text.into())]
}

fn set(which: Which, setting: Setting) -> Order {
    Order::Set {
        which,
        settings: vec![setting],
    }
}

/// Carries it out, and fails if nothing was changed.
#[track_caller]
fn does(editor: &mut Editor, order: Order) -> String {
    match editor.carry_out(&order) {
        Done::Changed(words) => words,
        other => panic!("{order:?}: {other:?}"),
    }
}

/// The reason why it is not done. Everything has to be as before then.
#[track_caller]
fn refuses(editor: &mut Editor, order: Order) -> String {
    let before = editor.now.clone();
    match editor.carry_out(&order) {
        Done::Not(words) => {
            assert!(
                editor.now.looks_like(&before.sheet),
                "{order:?} changed something"
            );
            assert!(words.len() > 10 && words.ends_with(['.', '?']), "{words}");
            words
        }
        other => panic!("{order:?}: {other:?}"),
    }
}

/// The mark with this number in the list.
#[track_caller]
fn mark(editor: &Editor, number: usize) -> &Mark {
    &editor.sheet().marks[number - 1]
}

fn count(editor: &Editor) -> usize {
    editor.sheet().marks.len()
}

fn bounds(editor: &Editor, number: usize) -> Area {
    let mark = mark(editor, number);
    turned_box(&mark.area(editor.sheet().scale, &letters()), mark.turned)
}

fn is_inside(editor: &Editor, area: &Area) -> bool {
    let all = editor.picture().grown(0.05);
    all.with(area) == all
}

/// Every mark lies in the picture, and no number of it is broken.
#[track_caller]
fn all_inside(editor: &Editor) {
    for number in 1..=count(editor) {
        let area = bounds(editor, number);
        assert!(
            is_inside(editor, &area),
            "{number}: {area:?} {:?}",
            mark(editor, number)
        );
    }
}

fn ends(mark: &Mark) -> (Point, Point) {
    match &mark.kind {
        Kind::Arrow { from, to, .. } | Kind::Line { from, to, .. } => (*from, *to),
        other => panic!("{other:?} has no ends"),
    }
}

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.05
}

#[track_caller]
fn same_area(one: &Area, other: &Area) {
    let same = near(one.x, other.x)
        && near(one.y, other.y)
        && near(one.width, other.width)
        && near(one.height, other.height);
    assert!(same, "{one:?} is not {other:?}");
}
