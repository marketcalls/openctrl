//! What lies around a mark, in it and at its ends: "a thick red edge", "filled with yellow", "a dot at the start".

use super::{About, WIDTH};
use crate::editor::said::amount::{Measure, measured, number};
use crate::editor::said::color::color;
use crate::editor::said::phrase::Phrase;
use crate::editor::{Amount, Dashes, Setting, Tip, Tool};

const DASHES: &[(&str, Dashes)] = &[
    ("dashed|dashes", Dashes::Dashes),
    ("dotted|dots", Dashes::Dots),
    ("full|solid", Dashes::Full),
];

pub(super) fn edge(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    if p.eat("no edge|without an edge|without edge|without the edge|no outline|without an outline|without outline") {
        return Some(vec![Setting::Edge(None)]);
    }
    p.skip("the|a|an|its");
    // The border of a picture is something else, so this word counts only where a mark is put.
    let noun = match about.tool {
        Some(_) => "edge|edges|outline|border|frame",
        None => "edge|edges|outline",
    };
    let one = |p: &mut Phrase| {
        color(p)
            .map(|it| Setting::Edge(Some(it)))
            .or_else(|| p.one_of(DASHES).map(Setting::Line))
            .or_else(|| measured(p, &WIDTH).map(Setting::EdgeWidth))
    };
    let mut found = Vec::new();
    while !p.begins(noun) {
        found.push(one(p)?);
    }
    p.eat(noun);
    p.skip("line|color|colour");
    about.owned(p);
    while let Some(next) = p.read(|p| {
        p.skip("and|with|thats|that is|which is|in|to|is|of");
        // "A red edge on Save" goes on with the place, and "a red edge and yellow inside" with the inside.
        let edge = one(p).filter(|_| !p.begins("inside|on the inside|filling|fill"));
        edge.or_else(|| {
            let found = number(p)?;
            p.eat("points|point|pixels|pixel").then_some(())?;
            Some(Setting::EdgeWidth(Amount::To(found)))
        })
    }) {
        found.push(next);
    }
    (!found.is_empty()).then_some(found)
}

pub(super) fn inside(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    const NOTHING: &str = "nothing inside|no inside|an empty inside|empty inside|not filled|not filled in|without a filling|\
        no filling|without filling|unfilled|inside empty|the inside empty|inside open|empty";
    if !about.is(Tool::SameColor) && p.eat(NOTHING) {
        return Some(vec![Setting::Inside(None)]);
    }
    p.skip("the|a|an");
    if let Some(found) = p.read(|p| {
        let found = color(p)?;
        p.eat("inside|filling|on the inside|fill").then_some(found)
    }) {
        return Some(vec![Setting::Inside(Some(found))]);
    }
    if !p.eat("filled|filled in|filled with|inside|filling|fill|fill color|fill colour|inside color|inside colour") {
        return None;
    }
    about.owned(p);
    p.skip("with|in|to|is|of|be");
    p.skip("a|an");
    let found = color(p)?;
    Some(vec![Setting::Inside(Some(found))])
}

/// The ends of an arrow and of a line, and how big they are.
pub(super) fn tips(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    const BOTH: &str =
        "both ends|both sides|each end|each side|either end|the start and the end|start and end";
    const START: &str = "start|beginning|back|tail|other end";
    const END: &str = "end|front|tip";
    if !about.may_be(Tool::Arrow) && !about.is(Tool::Line) {
        return None;
    }
    // That of a pen. An arrow has ends.
    if about.tool.is_none() && p.begins("round tip|a round tip|the round tip") {
        return None;
    }
    if p.eat("without a head|no head|without head|without the head|no arrowhead|without an arrowhead|without heads") {
        return Some(vec![Setting::End(Tip::Plain)]);
    }
    let is_double = about.before_noun && p.eat("double");
    if is_double || p.eat("double headed|two headed|two heads|a double head") {
        return Some(vec![Setting::Start(Tip::Head), Setting::End(Tip::Head)]);
    }
    if let Some(found) = p.read(|p| size_of_a_tip(p, about)) {
        return Some(vec![found]);
    }
    let tips = [
        ("dot|dots|point|points", Tip::Dot),
        ("head|heads|arrowhead|arrowheads|arrow head", Tip::Head),
        ("flat|a flat end|flat end|flat ends", Tip::Flat),
        (
            "plain|round|nothing|no head|a round end|round end|round ends|plain end|plain ends",
            Tip::Plain,
        ),
    ];
    let begin = *p;
    p.skip("a|an|the|with a|with");
    if let Some(tip) = p.one_of(&tips) {
        let all_ends = begin.until(p.at).rest().last()?.plain == "ends";
        p.skip("at|on|in");
        p.skip("the|its");
        return match () {
            () if p.eat(BOTH) => Some(vec![Setting::Start(tip), Setting::End(tip)]),
            () if p.eat(START) => Some(vec![Setting::Start(tip)]),
            () if p.eat(END) => Some(vec![Setting::End(tip)]),
            () if all_ends => Some(vec![Setting::Start(tip), Setting::End(tip)]),
            () => None,
        };
    }
    // "Start with a dot", "the end flat".
    let is_start = p.eat("start|starts|starting|beginning|begins");
    if !is_start && !p.eat("end|ends|ending") {
        return None;
    }
    p.skip("with|in|as|is|to");
    p.skip("a|an");
    let tip = p.one_of(&tips)?;
    Some(vec![match is_start {
        true => Setting::Start(tip),
        false => Setting::End(tip),
    }])
}

/// "End size 5", "a bigger head", "the start a little smaller".
fn size_of_a_tip(p: &mut Phrase, about: &mut About) -> Option<Setting> {
    const START: &str = "start size|size of the start";
    const HEADS: &str = "head|heads|tip|arrowhead|end";
    const SIZE: Measure = Measure {
        noun: "end size|head size|size of the head|size of the end|size of the tip",
        more: "bigger|larger",
        much: "big|large|huge",
        less: "smaller",
        little: "small|tiny",
    };
    let set = |is_start: bool, amount| match is_start {
        true => Setting::StartSize(amount),
        false => Setting::EndSize(amount),
    };
    p.skip("the|a");
    if p.begins(START) || p.begins(SIZE.noun) {
        let is_start = p.eat(START);
        if !is_start {
            p.eat(SIZE.noun);
        }
        p.skip("to|of|at|is");
        return Some(set(is_start, Amount::To(number(p)?)));
    }
    if let Some(found) = p.read(|p| {
        let amount = measured(p, &SIZE)?;
        let is_start = p.eat("start");
        (is_start || p.eat(HEADS)).then(|| set(is_start, amount))
    }) {
        return Some(found);
    }
    // "Make the head bigger".
    let is_start = p.eat("start");
    if !is_start && !p.eat(HEADS) {
        return None;
    }
    about.owned(p);
    Some(set(is_start, measured(p, &SIZE)?))
}
