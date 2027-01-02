//! What happens to marks that are there: "make it blue", "move number 5 a little to the left", "delete the second one".

mod arrange;
mod shift;

use super::amount::{percent, steps};
use super::color::color;
use super::looks::{self, About, Look};
use super::open::written;
use super::phrase::{Phrase, Reader};
use super::which::{one_tool, surely, which};
use crate::editor::{Amount, Nth, Order, Setting, ShadowSetting, Tool, Which};

pub(super) use shift::degrees;

pub(super) fn read(p: Phrase) -> Option<Vec<Order>> {
    const READERS: [Reader; 11] = [
        arrange::read,
        delete,
        uncover,
        choose,
        use_color,
        again,
        resize,
        shift::read,
        say,
        fill,
        set,
    ];
    READERS.iter().find_map(|read| read(p))
}

fn delete(mut p: Phrase) -> Option<Vec<Order>> {
    let is_all = p.eat("clear everything|clear all|clear it all|remove everything|delete everything|delete all marks|\
        start with nothing");
    if is_all {
        return p.over(vec![Order::Delete(Which::All)]);
    }
    let is_taken = p.eat("delete|remove|erase|throw away|get rid of|take away|drop|scrap");
    // "Take it away" and "take the arrow off".
    let is_split = !is_taken && p.eat("take");
    if !is_taken && !is_split {
        return None;
    }
    let found = surely(&mut p)?;
    if is_split && !p.eat("away|off|out|off the picture|off again") {
        return None;
    }
    p.skip("again|from the picture|off the picture|completely");
    // "It" can be the part of the picture that is chosen, and somebody else takes that out.
    let is_part = found == Which::Chosen && p.now.has_part && !p.now.is_chosen;
    (!is_part).then_some(())?;
    p.over(vec![Order::Delete(found)])
}

/// "Uncover it", "undo the hiding". If several marks hide something, the editor asks which one. "It" can be another mark that was
/// put last, so nobody takes that for it.
fn uncover(mut p: Phrase) -> Option<Vec<Order>> {
    p.now.has_marks.then_some(())?;
    let hides = match p.eat(
        "undo the hiding|undo hiding|take back the hiding|take the hiding off|show what is hidden|show whats hidden|\
         show what was hidden",
    ) {
        true => Which::Tool(Tool::Hide, Nth::Only),
        false => {
            p.eat("uncover|unhide|stop hiding").then_some(())?;
            match p.eat("everything|all of it|it all|them all|all of them|all") {
                true => Which::AllOf(Tool::Hide),
                false => {
                    p.eat("it|this|that").then_some(())?;
                    Which::Tool(Tool::Hide, Nth::Only)
                }
            }
        }
    };
    p.skip("again|now");
    p.over(vec![Order::Delete(hides)])
}

/// Also for the part that is chosen in a video.
pub(crate) const NOTHING: &str = "choose nothing|select nothing|select none|choose none|deselect|deselect it|deselect all|\
    unselect|unselect it|unselect all|unselect everything|deselect everything|let go|let it go|let go of it|\
    clear the selection|nothing chosen|dont choose anything";

fn choose(mut p: Phrase) -> Option<Vec<Order>> {
    if p.eat(NOTHING) {
        return p.over(vec![Order::LetGo]);
    }
    let is_said = p.eat("choose|select|pick|take|go to");
    // "Delete the first one and the last one" does not choose the second of them.
    if !is_said && !p.is_alone {
        return None;
    }
    let begin = p;
    let found = which(&mut p)?;
    p.skip("on this picture|on the picture|in the list");
    p.over(())?;
    let is_certain = match &found {
        Which::Chosen => false,
        // "Take the arrow" is the tool, and so is "the arrow" as long as there is none.
        Which::Tool(_, Nth::Only) => is_said && !begins_with_take(begin) && p.now.has_marks,
        // "5" is one of the numbers that are shown, or else of the list.
        Which::Numbers(numbers) if !is_said && !begin.begins("number|numbers|mark number|the") => {
            let seen = p.sentence.seen;
            let is_there = |it: &usize| *it <= seen.numbers.max(seen.marks);
            numbers.len() == 1 && numbers.iter().all(is_there)
        }
        Which::Numbers(_) if !is_said && begin.begins("the") => {
            p.now.has_marks || p.sentence.seen.numbers > 0
        }
        Which::Saying(_) | Which::All => is_said,
        // "Steps" alone is the name of the tool.
        Which::AllOf(_) => {
            let is_all = begin.begins("all|every|each|both");
            is_all || is_said && !begins_with_take(begin) && p.now.has_marks
        }
        _ => true,
    };
    is_certain.then(|| vec![Order::Choose(found)])
}

fn begins_with_take(p: Phrase) -> bool {
    let before = p.at.checked_sub(1);
    before.is_some_and(|at| p.sentence.words[at].plain == "take")
}

/// "Use blue", "pick the color red".
fn use_color(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("use|take|pick|choose").then_some(())?;
    p.skip("the color|the colour|color|colour");
    let found = color(&mut p)?;
    let settings = vec![Setting::Color(found)];
    p.over(vec![Order::Set {
        which: Which::Chosen,
        settings,
    }])
}

/// "One more of the same", "duplicate the arrow".
fn again(mut p: Phrase) -> Option<Vec<Order>> {
    const SAME: &str = "one more of the same|one more of them|another one of the same|the same again|one more of these|\
        the same once more";
    if p.eat(SAME) {
        return p.over(vec![Order::Repeat(Which::Chosen)]);
    }
    p.eat("duplicate|repeat").then_some(())?;
    let found = if p.is_over() {
        Which::Chosen
    } else {
        surely(&mut p)?
    };
    p.over(vec![Order::Repeat(found)])
}

/// "Enlarge it a little", "shrink the arrow by 20 percent", "scale it to 120 percent".
fn resize(mut p: Phrase) -> Option<Vec<Order>> {
    let way = p.one_of(&[
        ("enlarge|scale up|blow up", 1.0),
        ("shrink|scale down", -1.0),
        ("scale|resize", 0.0),
    ])?;
    let found = surely(&mut p)?;
    // A part of the picture becomes a piece of its own first, and somebody has to say so.
    (found != Which::Chosen || p.now.is_chosen).then_some(())?;
    let has_to = p.eat("to");
    p.skip("by");
    let amount = match percent(&mut p).filter(|it| *it > 0.0) {
        Some(found) if has_to => Amount::To(found),
        Some(found) if way != 0.0 => Amount::To(100.0 + way * found),
        None if way != 0.0 && !has_to => Amount::Steps(way * steps(&mut p).unwrap_or(1.0)),
        _ => return None,
    };
    let is_possible = !matches!(amount, Amount::To(found) if found <= 0.0);
    is_possible.then(|| p.over(vec![Order::Resize(found, amount)]))?
}

/// "Make it say hello", "change the text to hello".
fn say(mut p: Phrase) -> Option<Vec<Order>> {
    let is_over = |p: Phrase| p.is_over();
    let of = if p.eat("make|let|have") {
        let found = surely(&mut p)?;
        p.eat("say|read").then_some(())?;
        found
    } else {
        p.eat("change|set").then_some(())?;
        p.skip("the|its");
        p.eat("text|words|word|writing").then_some(())?;
        let owner = p.read(|p| p.eat("of|in|on").then(|| surely(p)).flatten());
        p.eat("to").then_some(())?;
        // "Change the text to red" is about its color.
        if looks::all(p, &mut About::tool(Tool::Text)).is_some() {
            return None;
        }
        owner.unwrap_or(Which::Chosen)
    };
    let words = written(&mut p, &is_over)?;
    let settings = vec![Setting::Words(words.into())];
    Some(vec![Order::Set {
        which: of,
        settings,
    }])
}

/// "Fill the box with yellow". What is no mark is filled by somebody else.
fn fill(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("fill|fill in").then_some(())?;
    let which = surely(&mut p)?;
    if which == Which::Chosen && p.now.has_part && !p.now.is_chosen {
        return None;
    }
    p.skip("with|in");
    let settings = vec![Setting::Inside(Some(color(&mut p)?))];
    p.over(vec![Order::Set { which, settings }])
}

/// "Make the arrow blue", "give it a shadow", "set the width to 8", "number 5 in red".
fn set(mut p: Phrase) -> Option<Vec<Order>> {
    let begin = p;
    if let Some(found) = shadow_or_edge(p) {
        return Some(found);
    }
    let has_verb = p.eat("make|turn|change|color|colour|paint|give|set|let|switch|have|draw|increase|decrease|raise|lower");
    // "Draw a heart" is a new one, and not another symbol for what is chosen.
    if begin.begins("draw|make")
        && p.begins("a|an|another")
        && !p.begins("a little|a bit|a tiny bit|a lot")
    {
        return None;
    }
    let found = p.read(|p| which_has(p, has_verb));
    let Some(found) = found else {
        // "Set the width to 8", "make the color blue".
        return has_verb
            .then(|| with_these(p, Which::Chosen, None))
            .flatten();
    };
    // "It red" is half of a sentence.
    if !has_verb && found == Which::Chosen {
        return None;
    }
    if !has_verb && begin.at == p.at {
        return None;
    }
    let tool = match &found {
        Which::Tool(tool, _) | Which::AllOf(tool) => Some(*tool),
        _ => None,
    };
    p.skip("to|into|in|be|look|a|with");
    with_these(p, found, tool)
}

/// The marks that a verb is about. The line of an arrow is one of its looks, and so is its head.
fn which_has(p: &mut Phrase, has_verb: bool) -> Option<Which> {
    if p.now.is_chosen && p.begins("the line|the edge|the inside") && has_verb {
        return None;
    }
    surely(p).or_else(|| {
        // Without any mark, the tool in the hand can be meant: "make the arrow red".
        let in_hand = p.sentence.seen.tool;
        p.eat("the|my").then_some(())?;
        let is_it = in_hand.leaves_a_mark() && one_tool(p)? == in_hand;
        is_it.then_some(Which::Chosen)
    })
}

fn with_these(p: Phrase, which: Which, tool: Option<Tool>) -> Option<Vec<Order>> {
    let mut about = About {
        tool,
        ..About::default()
    };
    let looks = looks::all(p, &mut about)?;
    let which = about.owner.unwrap_or(which);
    only_sensible(p, &which, &looks)?;
    Some(looks::orders(&which, looks))
}

/// With nothing on the picture and no tool in the hand, "make it bigger" can mean the picture or how it is shown. A color then
/// belongs to the part that is chosen.
fn only_sensible(p: Phrase, which: &Which, looks: &[Look]) -> Option<()> {
    let is_it = *which == Which::Chosen;
    let is_part = p.now.has_part && !p.now.is_chosen;
    let has_something = p.now.is_chosen || p.now.has_marks || p.sentence.seen.tool.leaves_a_mark();
    let has_size = looks.iter().any(|look| matches!(look, Look::Big(_)));
    let is_eraser = p.sentence.seen.tool == Tool::Eraser;
    // "Make it square" can be about the picture, too.
    let has_form = looks
        .iter()
        .any(|look| matches!(look, Look::Is(Setting::Form(_))));
    match () {
        () if !is_it => Some(()),
        () if is_part => None,
        () if has_something || is_eraser && !has_size => Some(()),
        // What the next mark looks like can be said before.
        () => (!has_size && !has_form).then_some(()),
    }
}

/// "Add a shadow to it", "take the shadow off", "remove the edge of the box".
fn shadow_or_edge(mut p: Phrase) -> Option<Vec<Order>> {
    if p.eat("take|remove|delete|take away|take off|get rid of|turn off|switch off") {
        p.skip("the|its");
        let none = match () {
            () if p.eat("shadow") => Setting::Shadow(ShadowSetting::On(false)),
            () if p.eat("edge|outline") => Setting::Edge(None),
            () if p.eat("inside|filling") => Setting::Inside(None),
            () => return None,
        };
        p.skip("off|away");
        let owner = p.read(|p| p.eat("of|from|off").then(|| surely(p)).flatten());
        p.skip("again");
        // A picture can have a shadow, too.
        let is_shadow = matches!(none, Setting::Shadow(_));
        if owner.is_none() && is_shadow && !a_mark_is_meant(p) {
            return None;
        }
        return p.over(vec![Order::Set {
            which: owner.unwrap_or(Which::Chosen),
            settings: vec![none],
        }]);
    }
    let verb = p.eat("add|put|give|set|draw");
    let begin = p;
    let to = |mut p: Phrase| {
        let found = p
            .eat("to|on|behind|around")
            .then(|| surely(&mut p))
            .flatten()?;
        p.over(found)
    };
    if !verb || !begin.contains("shadow|edge|outline") {
        return None;
    }
    // The looks reach up to the mark that they are for.
    let end = (p.at + 1..p.end).find(|at| to(p.from(*at)).is_some());
    let which = end.and_then(|end| to(p.from(end)));
    let looks = looks::all(p.until(end.unwrap_or(p.end)), &mut About::default())?;
    let is_it = which.as_ref().is_none_or(|it| *it == Which::Chosen);
    if is_it && !a_mark_is_meant(p) {
        return None;
    }
    Some(looks::orders(&which.unwrap_or(Which::Chosen), looks))
}

/// "A shadow" belongs to a mark if one is chosen or about to be drawn, and else to the whole picture.
pub(super) fn a_mark_is_meant(p: Phrase) -> bool {
    p.now.is_chosen || p.sentence.seen.tool.leaves_a_mark()
}

/// Only how it is to look: "blue", "a little thicker", "dashed and red".
pub(super) fn looks(p: Phrase) -> Option<Vec<Order>> {
    // "Make it red and blue" are no two orders, and "fine" is an answer.
    let is_an_answer = p.rest().len() == 1 && p.begins("fine|full|high|think|thinking|thought");
    (p.is_alone && !is_an_answer).then_some(())?;
    if p.begins("shadow|a shadow|with a shadow|no shadow|without a shadow") && !a_mark_is_meant(p) {
        return None;
    }
    let mut about = About::default();
    let looks = looks::all(p, &mut about)?;
    // One of the names on the buttons belongs to the tool that is in the hand.
    let in_hand = p.sentence.seen.tool;
    let is_form = |look: &Look| matches!(look, Look::Is(Setting::Form(_)));
    if looks.iter().any(is_form) && in_hand != Tool::Shape && !p.now.is_chosen {
        // "Make it square" can be about the picture.
        if p.begins("make") {
            return None;
        }
        let take = [Order::LetGo, Order::Take(Tool::Shape)];
        let set = looks::orders(&Which::Chosen, looks);
        return p.is_alone.then(|| take.into_iter().chain(set).collect());
    }
    only_sensible(p, &Which::Chosen, &looks)?;
    let which = about.owner.unwrap_or(Which::Chosen);
    Some(looks::orders(&which, looks))
}
