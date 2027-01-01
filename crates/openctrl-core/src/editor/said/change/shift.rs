//! Moving and turning marks: "a little to the left", "to Cancel", "in the top left corner", "by 30 degrees".

use crate::editor::said::amount::{number, steps};
use crate::editor::said::phrase::Phrase;
use crate::editor::said::place::{self, Wanted, spot_or_half, thing};
use crate::editor::said::which::surely;
use crate::editor::{At, Behind, Order, Shift, Side, Which};

/// "Turn it a little", in degrees.
const A_LITTLE: f32 = 10.0;
const AWAY: [&str; 6] = ["trash", "bin", "recycle bin", "archive", "spam", "inbox"];

pub(super) fn read(p: Phrase) -> Option<Vec<Order>> {
    turn(p).or_else(|| shift(p)).or_else(|| bare(p))
}

fn shift(mut p: Phrase) -> Option<Vec<Order>> {
    let is_move = p.eat("move|drag|push|pull|shift|nudge|slide|bring|take|get");
    // "Put it a little to the left". What is new is put by somebody else.
    if !is_move && !p.eat("put|place|set|point") {
        return None;
    }
    let which = surely(&mut p)?;
    // A part of the picture is a piece of its own before it can move.
    let lifted = which == Which::Chosen && p.now.has_part && !p.now.is_chosen;
    // "Put number 3 on Save" can also be a new one of some steps.
    if !is_move && matches!(which, Which::Numbers(_)) {
        return None;
    }
    p.skip("over|back");
    let all = shifts(p).or_else(|| to(p).map(|at| vec![Shift::To(at)]))?;
    let first = lifted.then_some(Order::Lift(Behind::FilledIn));
    let moves = all
        .into_iter()
        .map(|shift| Order::Move(which.clone(), shift));
    Some(first.into_iter().chain(moves).collect())
}

/// "A little higher", for what is chosen or was put last, and "number 2 to the left".
fn bare(mut p: Phrase) -> Option<Vec<Order>> {
    if !p.now.is_chosen && !p.now.has_marks {
        return None;
    }
    let (which, all) = match shifts(p) {
        Some(all) => (Which::Chosen, all),
        None => {
            // "It higher" is half of a sentence.
            let which = surely(&mut p).filter(|it| *it != Which::Chosen)?;
            (which, shifts(p)?)
        }
    };
    let moves = all.into_iter();
    Some(
        moves
            .map(|shift| Order::Move(which.clone(), shift))
            .collect(),
    )
}

/// One way, or two: "up and a bit to the left".
fn shifts(mut p: Phrase) -> Option<Vec<Shift>> {
    let mut all = Vec::new();
    while !p.is_over() {
        p.skip_and();
        all.push(p.read(one)?);
    }
    (!all.is_empty()).then_some(all)
}

fn one(p: &mut Phrase) -> Option<Shift> {
    const WAYS: &[(&str, Side)] = &[
        ("left|leftwards", Side::Left),
        ("right|rightwards", Side::Right),
        ("up|upwards|higher|higher up", Side::Above),
        ("down|downwards|lower|lower down|deeper", Side::Below),
    ];
    let way = |p: &mut Phrase| {
        p.skip("more|further|farther");
        p.skip("to the|towards the");
        p.one_of(WAYS)
    };
    p.skip("by");
    if let Some((points, side)) = p.read(|p| {
        let points = number(p).filter(|it| *it > 0.0)?;
        p.eat("points|point|pixels|pixel").then_some(())?;
        Some((points, way(p)?))
    }) {
        return Some(by(side, points));
    }
    let before = steps(p);
    let side = way(p)?;
    p.skip("by");
    if let Some(points) = p.read(|p| {
        let points = number(p).filter(|it| *it > 0.0)?;
        p.eat("points|point|pixels|pixel").then_some(points)
    }) {
        return Some(by(side, points));
    }
    let behind = before.or_else(|| steps(p));
    Some(Shift::Steps(side, behind.unwrap_or(1.0)))
}

fn by(side: Side, points: f32) -> Shift {
    match side {
        Side::Left => Shift::By(-points, 0.0),
        Side::Right => Shift::By(points, 0.0),
        Side::Above => Shift::By(0.0, -points),
        Side::Below => Shift::By(0.0, points),
    }
}

/// "To Cancel", "next to the price", "in the top left corner".
fn to(mut p: Phrase) -> Option<At> {
    let is_over = |p: Phrase| p.is_over();
    if let Some(found) = p.read(|p| {
        p.eat("all the way to|to|in|on|at|into").then_some(())?;
        spot_or_half(p).filter(|_| p.is_over())
    }) {
        return Some(found);
    }
    let found = place::at(&mut p, Wanted::ONE, &is_over).or_else(|| {
        // "Move it there" says where only for somebody who sees the finger.
        p.eat("onto|on top of")
            .then(|| thing(&mut p, Wanted::ONE, &is_over))?
    })?;
    // "To the trash" is no place in the picture.
    if matches!(&found, At::Named(name) if AWAY.contains(&name.to_lowercase().as_str())) {
        return None;
    }
    // To itself is nowhere.
    let is_itself = found == At::Mark(Which::Chosen) || found == At::Free && !p.now.has_part;
    (!is_itself).then_some(found)
}

fn turn(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("turn|rotate|spin|tilt").then_some(())?;
    let which = surely(&mut p)?;
    // Without a mark that is chosen, "it" is the whole picture.
    if which == Which::Chosen && !p.now.is_chosen {
        return None;
    }
    let degrees = degrees(&mut p)?;
    p.over(vec![Order::Rotate(which, degrees)])
}

/// To the right, in degrees.
pub(in crate::editor::said) fn degrees(p: &mut Phrase) -> Option<f32> {
    const WAYS: &[(&str, f32)] = &[
        (
            "right|to the right|clockwise|to the right side|rightwards",
            1.0,
        ),
        (
            "left|to the left|counterclockwise|counter clockwise|anticlockwise|anti clockwise|to the left side|leftwards",
            -1.0,
        ),
    ];
    if p.eat("upside down|on its head|around completely|halfway around|half way around") {
        return Some(180.0);
    }
    let many = |p: &mut Phrase| {
        let has_by = p.eat("by");
        if let Some(found) = p.read(|p| {
            let found = number(p)?;
            (p.eat("degrees|degree") || has_by).then_some(found)
        }) {
            return Some(found);
        }
        p.eat("a little|a bit|slightly|a little bit")
            .then_some(A_LITTLE)
    };
    let before = many(p);
    let way = p.one_of(WAYS);
    let all = before.or_else(|| p.read(|p| many(p)));
    match (all, way) {
        (None, None) => None,
        (Some(all), way) => Some(all * way.unwrap_or(1.0)),
        (None, Some(way)) => Some(90.0 * way),
    }
}
