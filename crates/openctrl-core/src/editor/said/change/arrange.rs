//! How marks lie to each other: to the front, in a line, together.

use crate::editor::said::phrase::Phrase;
use crate::editor::said::which::surely;
use crate::editor::{Align, Layer, LineUp, Order, Setting, Tool, Which};

pub(super) fn read(p: Phrase) -> Option<Vec<Order>> {
    layer(p)
        .or_else(|| line_up(p))
        .or_else(|| gaps(p))
        .or_else(|| group(p))
        .or_else(|| fix(p))
}

fn layer(mut p: Phrase) -> Option<Vec<Order>> {
    const LAYERS: &[(&str, Layer)] = &[
        (
            "to the front|to the very front|to the top of everything|all the way to the front|in front of everything|in front|\
             on top of everything|to front",
            Layer::Front,
        ),
        (
            "to the back|to the very back|all the way to the back|behind everything|behind everything else|to back|\
             to the background",
            Layer::Back,
        ),
        (
            "forward|one forward|one step forward|forwards|a step forward|one to the front",
            Layer::Forward,
        ),
        (
            "backward|backwards|one back|one step back|a step back|one backward|one backwards|one to the back",
            Layer::Backward,
        ),
    ];
    let has_verb = p.eat("bring|send|move|put|take|get|push|pull|lay");
    let found = match has_verb {
        true => surely(&mut p).unwrap_or(Which::Chosen),
        false => Which::Chosen,
    };
    let layer = p.one_of(LAYERS)?;
    // "Forward" alone says nothing as long as there is no mark.
    (has_verb || p.now.has_marks).then_some(())?;
    p.over(vec![Order::Layer(found, layer)])
}

/// The marks, or what is chosen if nobody says which.
fn these(p: &mut Phrase) -> Which {
    surely(p).unwrap_or(Which::Chosen)
}

fn line_up(mut p: Phrase) -> Option<Vec<Order>> {
    const SIDES: &[(&str, LineUp)] = &[
        ("left|left side|left edge|left edges", LineUp::Left),
        ("right|right side|right edge|right edges", LineUp::Right),
        ("top|top edge|top edges", LineUp::Top),
        ("bottom|bottom edge|bottom edges", LineUp::Bottom),
        ("center|centre|centers|centres", LineUp::Center),
        ("middle|middles", LineUp::Middle),
    ];
    const LINE_UP: &str = "line up|align|lineup";
    let found = if p.eat(LINE_UP) {
        these(&mut p)
    } else {
        p.eat("line|lined").then_some(())?;
        let found = surely(&mut p)?;
        p.eat("up").then_some(())?;
        found
    };
    p.skip("on the|at the|to the|along the|by their|at their|in the|on|to|at|by|along");
    let side = p.one_of(SIDES)?;
    // One text has lines of its own.
    let align = match (&found, side) {
        (Which::Tool(Tool::Text | Tool::Bubble, _), LineUp::Left) => Some(Align::Left),
        (Which::Tool(Tool::Text | Tool::Bubble, _), LineUp::Right) => Some(Align::Right),
        (Which::Tool(Tool::Text | Tool::Bubble, _), LineUp::Center) => Some(Align::Center),
        _ => None,
    };
    let order = match align {
        Some(align) => Order::Set {
            which: found,
            settings: vec![Setting::Align(align)],
        },
        None => Order::LineUp(found, side),
    };
    p.over(vec![order])
}

/// "Same gaps", "space them evenly from top to bottom".
fn gaps(mut p: Phrase) -> Option<Vec<Order>> {
    const EVEN: &str = "same gaps|the same gaps|equal gaps|even gaps|the same gap|the same distance|the same space|\
        same distance|same space|same spacing|the same spacing|evenly|out evenly|equally";
    let has_verb = p.eat("make|give|space|put|spread|distribute|leave|set");
    let mut found = Which::Chosen;
    if has_verb && let Some(these) = surely(&mut p) {
        found = these;
    }
    p.skip("have|at|with|out|all");
    p.eat(EVEN).then_some(())?;
    p.skip("between");
    if let Some(these) = surely(&mut p) {
        found = these;
    }
    let is_down = p.eat("from top to bottom|downwards|down|vertically|from the top to the bottom");
    if !is_down {
        p.skip("from left to right|across|horizontally|sideways|from the left to the right");
    }
    let way = if is_down {
        LineUp::GapsDown
    } else {
        LineUp::GapsAcross
    };
    p.over(vec![Order::LineUp(found, way)])
}

fn group(mut p: Phrase) -> Option<Vec<Order>> {
    let together = match () {
        () if p.eat("ungroup|take the group apart|split the group|break the group|break up the group|take apart") => false,
        () if p.eat("group|group together|put in a group") => true,
        () => {
            // "Take them apart", "put them together".
            p.eat("take|put|keep|make|break|split").then_some(())?;
            let found = surely(&mut p)?;
            let together = match () {
                () if p.eat("apart|apart again|up") => false,
                () if p.eat("together|into a group|in a group|a group|into one group") => true,
                () => return None,
            };
            return p.over(vec![Order::Group(found, together)]);
        }
    };
    let found = these(&mut p);
    p.skip("together|again");
    p.over(vec![Order::Group(found, together)])
}

/// "Fix it to the picture".
fn fix(mut p: Phrase) -> Option<Vec<Order>> {
    let fixed = match () {
        () if p.eat("unfix|loosen|unlock|unpin|free|release") => false,
        () if p.eat("fix|lock|pin|pin down") => true,
        () => return None,
    };
    let found = surely(&mut p)?;
    p.skip("to the picture|in place|there|down|on the picture|to its place|from the picture|again");
    p.over(vec![Order::Fix(found, fixed)])
}
