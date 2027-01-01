//! Shape, symbol, magnifier, hide, simplify, fill and eraser.

use super::{
    Now, Press, ROUND_OR_BOX, Row, amount, choices, inks, inks_or_none, one_of, percent,
    ready_rows, see_through, set, shadow, switch,
};
use crate::photo::color::Ink;
use crate::photo::ready;
use crate::photo::rows::drawing::LINES;
use openctrl_core::editor::{Amount, Cover, Setting, Tool};

pub fn covering(tool: Tool, now: &Now) -> Vec<Row> {
    match tool {
        Tool::Shape => shape(now),
        Tool::Symbol => symbol(now),
        Tool::Magnify => magnify(now),
        Tool::Hide => hide(now),
        Tool::Simplify => simplify(now),
        Tool::Fill => fill(now),
        _ => eraser(now),
    }
}

fn shape(now: &Now) -> Vec<Row> {
    let edge_line = one_of("Edge line", &LINES, now.style.line, |line| {
        set(Setting::Line(line))
    });
    let width = now.style.edge_width;
    vec![
        ready_rows(Tool::Shape, now),
        inks_or_none("Inside", Ink::Inside, now),
        // Also none, or a full one could never lose its edge again.
        inks_or_none("Edge", Ink::Edge, now),
        edge_line,
        Row::Slide(amount("Width", width, (0.5, 25.0), Setting::EdgeWidth).step(0.5)),
        see_through(now),
        Row::Switches(vec![shadow(now)]),
    ]
}

fn symbol(now: &Now) -> Vec<Row> {
    let all = match now.ways.collection {
        0 => ready::symbols(&ready::EVERYDAY, &now.paper),
        1 => ready::symbols(&ready::MORE, &now.paper),
        _ => ready::own_symbols(now.own_pictures, &now.paper),
    };
    let chosen = all.iter().position(|ready| {
        ready.settings.first() == Some(&Setting::Symbol(now.style.symbol.clone()))
    });
    let mut rows = vec![Row::Collection];
    if all.is_empty() {
        rows.push(Row::Note(
            "You have none yet. Press “Add your own” to choose a picture.",
        ));
    } else {
        rows.push(Row::Ready(choices(all, chosen, Tool::Symbol)));
    }
    rows.extend([
        Row::Slide(amount("Size", now.style.size, (8.0, 120.0), Setting::Size)),
        see_through(now),
        Row::Switches(vec![shadow(now)]),
    ]);
    rows
}

fn magnify(now: &Now) -> Vec<Row> {
    let bigger = |percent: f32| set(Setting::Bigger(Amount::To(percent / 100.0)));
    let bigger = super::Slide::new(
        "Bigger by",
        now.style.bigger * 100.0,
        (100.0, 550.0),
        bigger,
    );
    let edge = now.style.edge_width;
    vec![
        ready_rows(Tool::Magnify, now),
        one_of("Form", &ROUND_OR_BOX, now.style.form, |form| {
            set(Setting::Form(form))
        }),
        Row::Slide(bigger.step(10.0).shown(percent)),
        Row::Slide(amount("Edge width", edge, (0.0, 22.0), Setting::EdgeWidth)),
    ]
}

fn hide(now: &Now) -> Vec<Row> {
    let covers = [
        ("Black out", Cover::BlackOut),
        ("Blur", Cover::Blur),
        ("Squares", Cover::Squares),
    ];
    let strong = (now.style.cover != Cover::BlackOut).then(|| {
        let strength = now.style.strength;
        Row::Slide(amount(
            "How strong",
            strength,
            (1.0, 100.0),
            Setting::Strength,
        ))
    });
    let mut rows = vec![
        ready_rows(Tool::Hide, now),
        one_of("", &covers, now.style.cover, |cover| {
            set(Setting::Cover(cover))
        }),
    ];
    rows.extend(strong);
    rows.push(Row::Note(
        "Blacked out is gone for good. Blurred words can sometimes be read again.",
    ));
    rows
}

fn simplify(now: &Now) -> Vec<Row> {
    let own = now.style.colors_from_picture;
    let all = now.ways.all_at_once;
    let all = all.is_some_and(|all| now.sheet.marks.iter().any(|mark| mark.id == all));
    vec![
        ready_rows(Tool::Simplify, now),
        inks("Color", Ink::Color, now),
        Row::Switches(vec![switch(
            "Colors from the picture",
            own,
            set(Setting::ColorsFromPicture(!own)),
        )]),
        Row::Switches(vec![switch(
            "The whole picture at once",
            all,
            Press::AllAtOnce(!all),
        )]),
    ]
}

fn fill(now: &Now) -> Vec<Row> {
    vec![
        ready_rows(Tool::Fill, now),
        how_alike(now),
        see_through(now),
        Row::Switches(vec![super::takes_color(Ink::Color, now)]),
    ]
}

pub fn how_alike(now: &Now) -> Row {
    Row::Slide(amount(
        "How alike",
        now.style.alike,
        (0.0, 100.0),
        Setting::Alike,
    ))
}

fn eraser(now: &Now) -> Vec<Row> {
    /// What the switch turns on. By voice it can be any other.
    const SOFT: f32 = 20.0;
    let soft = now.style.soft_edge > 0.0;
    let change = set(Setting::SoftEdge(Amount::To(if soft { 0.0 } else { SOFT })));
    vec![
        ready_rows(Tool::Eraser, now),
        Row::Slide(amount(
            "Width",
            now.style.width,
            (2.0, 40.0),
            Setting::Width,
        )),
        see_through(now),
        Row::Switches(vec![switch("Soft edge", soft, change)]),
    ]
}
