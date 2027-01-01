//! Arrow, line, pen and marker.

use super::{
    Now, Press, Row, Slide, amount, inks, one_of, ready_rows, see_through, set, shadow, switch,
};
use crate::photo::color::Ink;
use openctrl_core::editor::{Dashes, Order, Setting, Tip, Tool, Which};

const TIPS: [(&str, Tip); 3] = [
    ("Plain", Tip::Plain),
    ("Head", Tip::Head),
    ("Dot", Tip::Dot),
];
pub const LINES: [(&str, Dashes); 3] = [
    ("Full", Dashes::Full),
    ("Dashes", Dashes::Dashes),
    ("Dots", Dashes::Dots),
];
/// Where the knobs stand in the design says how far these go.
const WIDTHS: (f32, f32) = (0.5, 25.0);
const TIP_SIZES: (f32, f32) = (1.0, 7.0);

pub fn drawing(tool: Tool, now: &Now) -> Vec<Row> {
    let style = now.style;
    let mut rows = vec![ready_rows(tool, now)];
    if tool != Tool::Marker {
        rows.push(inks("Color", Ink::Color, now));
    }
    match tool {
        Tool::Arrow => {
            rows.push(one_of("Start", &TIPS, style.start, |tip| {
                set(Setting::Start(tip))
            }));
            rows.push(one_of("End", &TIPS, style.end, |tip| {
                set(Setting::End(tip))
            }));
            rows.push(line(now));
            rows.push(width(now));
            rows.extend(sizes_of_the_tips(now).into_iter().map(Row::Slide));
        }
        Tool::Line => {
            let ends = [
                ("Round", Tip::Plain),
                ("Flat", Tip::Flat),
                ("Dot", Tip::Dot),
            ];
            rows.push(one_of("Ends", &ends, style.end, both_ends));
            rows.push(line(now));
            rows.push(width(now));
        }
        Tool::Pen => {
            let tips = [("Round", false), ("Square", true)];
            rows.push(one_of("Tip", &tips, style.square_tip, |square| {
                set(Setting::SquareTip(square))
            }));
            rows.push(width(now));
        }
        _ => {}
    }
    rows.push(see_through(now));
    rows.extend(switches(tool, now).into_iter().map(Row::Switches));
    rows
}

fn both_ends(tip: Tip) -> Press {
    Press::Order(Order::Set {
        which: Which::Chosen,
        settings: vec![Setting::Start(tip), Setting::End(tip)],
    })
}

fn line(now: &Now) -> Row {
    one_of("Line", &LINES, now.style.line, |line| {
        set(Setting::Line(line))
    })
}

fn width(now: &Now) -> Row {
    Row::Slide(amount("Width", now.style.width, WIDTHS, Setting::Width).step(0.5))
}

/// One slider as long as only one end has a tip. Without any there is nothing to size.
fn sizes_of_the_tips(now: &Now) -> Vec<Slide> {
    let style = now.style;
    let has_size = |tip| matches!(tip, Tip::Head | Tip::Dot);
    let (start, end) = (has_size(style.start), has_size(style.end));
    let word = |both: &'static str, tip| match (start && end, tip) {
        (true, _) => both,
        (false, Tip::Dot) => "Dot",
        (false, _) => "Head",
    };
    let slide = |label, value, gives| amount(label, value, TIP_SIZES, gives).step(0.5);
    let at_start = start.then(|| {
        let label = word("Start size", style.start);
        slide(label, style.start_size, Setting::StartSize)
    });
    let at_end = end.then(|| {
        let label = word("End size", style.end);
        slide(label, style.end_size, Setting::EndSize)
    });
    at_start.into_iter().chain(at_end).collect()
}

fn switches(tool: Tool, now: &Now) -> Vec<Vec<super::Switch>> {
    let style = now.style;
    match tool {
        Tool::Arrow | Tool::Line => {
            let curved = set(Setting::Curved(!style.curved));
            vec![vec![switch("Curved", style.curved, curved), shadow(now)]]
        }
        Tool::Pen => {
            let smooth = set(Setting::Smooth(!style.smooth));
            vec![
                vec![switch("Smooth the line", style.smooth, smooth)],
                vec![shadow(now)],
            ]
        }
        _ => {
            let on = style.follows_text;
            let follow = set(Setting::FollowsText(!on));
            vec![vec![switch("Follow the line of text", on, follow)]]
        }
    }
}
