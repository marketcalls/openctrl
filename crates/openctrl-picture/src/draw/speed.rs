//! How long drawing takes. Only numbers of a release build say anything:
//!
//! `cargo test --release -p openctrl-picture speed:: -- --ignored --nocapture`

use super::samples::{Dice, area, at, colorful, every_kind, moved, sheet};
use super::{Letters, Painter};
use crate::mark::{Kind, Mark, MarkId};
use crate::sheet::Sheet;
use openctrl_core::editor::{Cover, Tool};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A picture of a whole fine display, and a view of it that fills most of that display.
const WIDTH: u32 = 2880;
const HEIGHT: u32 = 1800;
const ZOOM: f32 = 2288.0 / 2880.0;
const TIMES: usize = 21;

/// So many marks of all kinds, each as large as a person would make it, all over the picture.
fn many(count: usize) -> Vec<Mark> {
    let mut dice = Dice(11);
    let kinds = every_kind(1400.0, 900.0);
    let marks = kinds.iter().cycle().take(count).enumerate();
    marks
        .map(|(number, mark)| {
            let mut mark = mark.clone();
            mark.id = MarkId(number as u32);
            mark.style.cover = [Cover::BlackOut, Cover::Blur, Cover::Squares][number / 13 % 3];
            let way = at(dice.below(1400) as f32, dice.below(850) as f32);
            moved(&mut mark, way);
            if let Kind::Magnify { at, .. } = &mut mark.kind {
                (at.x, at.y) = (at.x + way.x, at.y + way.y);
            }
            mark
        })
        .collect()
}

/// The shortest time, which says what the computer can do when nothing else runs on it, the one in the middle, and the longest.
fn measure(name: &str, mut draw: impl FnMut(usize) -> Duration) {
    let mut times: Vec<Duration> = (0..TIMES).map(&mut draw).collect();
    times.sort();
    let [shortest, middle, longest] =
        [0, TIMES / 2, TIMES - 1].map(|at| times[at].as_secs_f64() * 1000.0);
    println!("{name:<40} {shortest:>7.1} {middle:>7.1} {longest:>7.1} ms");
}

fn timed(painter: &mut Painter, sheet: &Sheet, zoom: f32) -> Duration {
    let start = Instant::now();
    let picture = painter.draw(sheet, zoom);
    let time = start.elapsed();
    assert!(picture.width() > 0);
    time
}

#[test]
#[ignore = "measures, and only a release build says something"]
fn how_long_a_change_takes() {
    let letters = Letters::new();
    let mut sheet = sheet(colorful(WIDTH, HEIGHT, 1), 2.0, many(50));
    let mut painter = Painter::new(letters.clone());
    println!("first of all: {:?}", timed(&mut painter, &sheet, ZOOM));
    measure("first drawing, letters known", |_| {
        timed(&mut Painter::new(letters.clone()), &sheet, ZOOM)
    });
    measure("nothing changed", |_| timed(&mut painter, &sheet, ZOOM));
    for tool in [
        Tool::Arrow,
        Tool::Marker,
        Tool::Shape,
        Tool::Text,
        Tool::Bubble,
        Tool::Steps,
        Tool::Magnify,
        Tool::Hide,
        Tool::Simplify,
        Tool::Area,
    ] {
        for (place, last) in [("at the back", false), ("in front", true)] {
            let mut of_kind =
                (0..sheet.marks.len()).filter(|at| sheet.marks[*at].kind.tool() == tool);
            let chosen = if last {
                of_kind.next_back()
            } else {
                of_kind.next()
            };
            let chosen = chosen.expect("a mark of every kind");
            measure(&format!("{tool:?} moved, {place}"), |time| {
                let way = if time % 8 < 4 { 7.0 } else { -7.0 };
                moved(Arc::make_mut(&mut sheet.marks[chosen]), at(way, way));
                timed(&mut painter, &sheet, ZOOM)
            });
        }
    }
    let more = many(50 + TIMES);
    measure("one added", |time| {
        let mut mark = more[50 + time].clone();
        mark.id = MarkId(1000 + time as u32);
        sheet.marks.push(Arc::new(mark));
        timed(&mut painter, &sheet, ZOOM)
    });
    measure("one taken away", |_| {
        sheet.marks.pop();
        timed(&mut painter, &sheet, ZOOM)
    });
    measure("another zoom", |time| {
        timed(&mut painter, &sheet, if time % 2 == 0 { 1.0 } else { ZOOM })
    });
    let all = area(0.0, 0.0, WIDTH as f32, HEIGHT as f32);
    let mut large = many(50);
    large[4].kind = Kind::Shape(all.grown(-40.0));
    sheet.marks = large.into_iter().map(Arc::new).collect();
    painter.draw(&sheet, ZOOM);
    measure("a shape as large as the picture moved", |time| {
        let way = if time % 8 < 4 { 3.0 } else { -3.0 };
        moved(Arc::make_mut(&mut sheet.marks[4]), at(way, way));
        timed(&mut painter, &sheet, ZOOM)
    });
}
