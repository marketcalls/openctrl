//! Text, bubble and steps.

use super::{
    Now, Row, Slide, amount, inks, inks_or_none, one_of, ready_rows, see_through, set, shadow,
    switch,
};
use crate::photo::color::Ink;
use openctrl_core::editor::{Align, Count, Setting, Tool};

const LETTERS: (f32, f32) = (6.0, 80.0);

pub fn writing(tool: Tool, now: &Now) -> Vec<Row> {
    let mut rows = vec![ready_rows(tool, now)];
    match tool {
        Tool::Text => text(&mut rows, now),
        Tool::Bubble => bubble(&mut rows, now),
        _ => steps(&mut rows, now),
    }
    rows.push(Row::Switches(vec![shadow(now)]));
    rows
}

fn text(rows: &mut Vec<Row>, now: &Now) {
    let style = now.style;
    let spaces = (0.8, 2.6);
    let edge = match style.edge {
        Some(_) => style.edge_width,
        None => 0.0,
    };
    rows.extend([
        inks("Color", Ink::Color, now),
        inks_or_none("Edge", Ink::Edge, now),
        Row::Letters,
        lines(now),
        Row::Slide(amount("Size", style.size, LETTERS, Setting::Size)),
        Row::Slide(amount("Edge width", edge, (0.0, 22.0), Setting::EdgeWidth)),
        Row::Slide(amount("Line space", style.line_space, spaces, Setting::LineSpace).step(0.1)),
        see_through(now),
    ]);
}

fn bubble(rows: &mut Vec<Row>, now: &Now) {
    let style = now.style;
    let grow = set(Setting::GrowsWithWords(!style.grows));
    rows.extend([
        inks("Inside", Ink::Inside, now),
        inks_or_none("Edge", Ink::Edge, now),
        inks("Words", Ink::Color, now),
        lines(now),
        Row::Slide(amount("Size", style.size, LETTERS, Setting::Size)),
        see_through(now),
        Row::Switches(vec![switch("Grow with the words", style.grows, grow)]),
    ]);
}

fn steps(rows: &mut Vec<Row>, now: &Now) {
    let style = now.style;
    let counts = [
        ("1 2 3", Count::Numbers),
        ("A B C", Count::Capitals),
        ("a b c", Count::Letters),
    ];
    let number = |number: f32| set(Setting::Number(number.max(1.0) as u32));
    rows.extend([
        inks("Inside", Ink::Color, now),
        inks("Number", Ink::Number, now),
        one_of("Count", &counts, style.count, |count| {
            set(Setting::Count(count))
        }),
    ]);
    // Several steps would all get the same one.
    if now.chosen < 2 {
        let next = Slide::new("Next one", style.number as f32, (1.0, 26.0), number);
        rows.push(Row::Slide(next));
    }
    rows.extend([
        Row::Slide(amount("Size", style.size, (10.0, 88.0), Setting::Size)),
        see_through(now),
    ]);
}

fn lines(now: &Now) -> Row {
    let all = [
        ("Left", Align::Left),
        ("Center", Align::Center),
        ("Right", Align::Right),
    ];
    one_of("Lines", &all, now.style.align, |align| {
        set(Setting::Align(align))
    })
}
