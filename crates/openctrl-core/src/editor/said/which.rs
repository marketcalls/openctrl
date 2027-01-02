//! Which marks a person means: "it", "number 5", "the second arrow", "all red ones".

use super::amount::{count, nth};
use super::color::color;
use super::phrase::Phrase;
use super::reading::{Joint, joint, reads_on};
use super::words::Mark;
use crate::editor::{Nth, Tool, Which};

/// "Numbers 2 to 5" are four of them. Nobody has hundreds.
const MOST: u32 = 200;

/// What one mark of a tool is called, and what several are. A box and a circle both come from the tool for shapes, so "the circle"
/// is one of its marks, but "all circles" are not all of them.
const MARKS: &[(Tool, &str, &str)] = &[
    (Tool::Arrow, "arrow", "arrows"),
    (Tool::Line, "line", "lines"),
    (
        Tool::Pen,
        "pen|pen line|pen stroke",
        "pen lines|pen strokes",
    ),
    (
        Tool::Marker,
        "marker|highlight|highlighting",
        "markers|highlights",
    ),
    (Tool::Shape, "shape", "shapes"),
    (
        Tool::Shape,
        "box|circle|rectangle|square|triangle|hexagon|diamond|rounded box|oval",
        "",
    ),
    (Tool::Symbol, "symbol", "symbols"),
    (
        Tool::Symbol,
        "check|checkmark|check mark|question mark|exclamation mark|exclamation point|heart|flag",
        "",
    ),
    (Tool::Text, "text|label|writing", "texts|labels"),
    (
        Tool::Bubble,
        "bubble|speech bubble|thought bubble|balloon",
        "bubbles|speech bubbles",
    ),
    (Tool::Steps, "step", "steps"),
    (
        Tool::Hide,
        "black bar|cover|blackout|hide mark",
        "black bars|covers|hide marks",
    ),
    (
        Tool::Magnify,
        "magnifier|magnifying glass|lens",
        "magnifiers",
    ),
];

/// "It" and everything else that only points.
const IT: &str = "it|this|that|them|these|those|this one|that one|these ones|those ones|the one|the chosen one|the chosen ones|\
    the selected one|the selected ones|the selection|whats chosen|what is chosen|whats selected|what is selected|the mark";

pub(super) fn which(p: &mut Phrase) -> Option<Which> {
    p.read(several)
        .or_else(|| p.read(by_number))
        .or_else(|| p.read(nth_of_all))
        .or_else(|| p.read(saying))
        .or_else(|| p.read(nth_of_a_tool))
        .or_else(|| p.eat(IT).then_some(Which::Chosen))
}

/// The same, but only what cannot be something in the picture. "The box" can be one in the picture if there is no mark yet.
pub(super) fn surely(p: &mut Phrase) -> Option<Which> {
    if p.now.has_marks {
        return which(p);
    }
    p.read(by_number)
        .or_else(|| p.eat(IT).then_some(Which::Chosen))
}

/// "All arrows", "everything", "all red ones".
fn several(p: &mut Phrase) -> Option<Which> {
    if let Some(tool) = p.read(|p| {
        p.skip("all of the|all the|all|every|each|both|both the|the");
        tool_of_several(p)
    }) {
        return Some(Which::AllOf(tool));
    }
    if let Some(tool) = p.read(|p| {
        let is_every = p.eat("every|each");
        is_every.then(|| one_tool(p)).flatten()
    }) {
        return Some(Which::AllOf(tool));
    }
    if let Some(color) = p.read(|p| {
        let is_all = p.eat("all of the|all the|all|every|each|both");
        let color = color(p)?;
        let ones = p.eat("ones|marks|one|mark|things");
        (is_all && ones).then_some(color)
    }) {
        return Some(Which::AllOfColor(color));
    }
    p.eat("everything|all of them|all of it|them all|it all|all the marks|all marks|every mark|all of these|all of those|all")
        .then_some(Which::All)
}

fn tool_of_several(p: &mut Phrase) -> Option<Tool> {
    let known: Vec<_> = MARKS.iter().map(|(tool, _, all)| (*all, *tool)).collect();
    p.one_of(&known)
}

/// Without an article: "arrow", "speech bubble".
pub(super) fn one_tool(p: &mut Phrase) -> Option<Tool> {
    let known: Vec<_> = MARKS.iter().map(|(tool, one, _)| (*one, *tool)).collect();
    p.one_of(&known)
}

/// "Number 5", "number 2 and 3", "numbers 2 to 5", "5".
fn by_number(p: &mut Phrase) -> Option<Which> {
    p.skip("the|mark|marks|the mark|the marks");
    let are_many = p.begins("numbers");
    let is_named = p.eat("number|numbers|no");
    let mut all = vec![count(p).filter(|it| *it < 10_000)?];
    if are_many
        && let Some(last) = p.read(|p| p.eat("to|through|until").then(|| count(p)).flatten())
        && let Some(first) = all
            .first()
            .copied()
            .filter(|it| *it < last && last - it < MOST)
    {
        all = (first..=last).collect();
    }
    while let Some(next) = p.read(|p| {
        let goes_on = p.eat("and") || p.mark_before() == Mark::Comma;
        // "Move number 2, 3 points to the left" is about one of them.
        let has_name = p.eat("number");
        let next = count(p)?;
        let is_unit = p.begins("points|point|pixels|pixel|percent|degrees|times|steps");
        (goes_on && (is_named || has_name) && !is_unit).then_some(next)
    }) {
        all.push(next);
    }
    let numbers = all.into_iter().map(|it| usize::try_from(it).ok());
    Some(Which::Numbers(numbers.collect::<Option<_>>()?))
}

/// "The last one", "the first two", "the second one". They are counted as in the list.
fn nth_of_all(p: &mut Phrase) -> Option<Which> {
    const ONES: &str = "ones|one|marks|mark|things|thing";
    let marks = p.sentence.seen.marks;
    p.skip("the|my");
    if let Some(place) = p.read(|p| {
        let place = nth(p)?;
        p.eat("one|mark|thing").then_some(place)
    }) {
        return Some(Which::Numbers(vec![place]));
    }
    let is_last = p.eat("last|latest|newest");
    if !is_last && !p.eat("first") {
        return None;
    }
    // "The last one" is one of them, and no number.
    let many = p.read(|p| count(p).filter(|_| p.begins(ONES)));
    let many = usize::try_from(many.unwrap_or(1)).ok()?;
    if !p.eat(ONES) || many > marks {
        return None;
    }
    let first = if is_last { marks - many + 1 } else { 1 };
    Some(Which::Numbers((first..first + many).collect()))
}

/// "The second arrow", "the last arrow", "arrow number 2", "the red arrow", "the arrow".
fn nth_of_a_tool(p: &mut Phrase) -> Option<Which> {
    let has_article = p.eat("the|this|that|my");
    let place = match p.eat("last|latest|newest") {
        true => Some(Nth::Last),
        false => nth(p).map(Nth::Number),
    };
    // If there are several arrows, the editor asks which one, and nobody has to trust the color that was heard.
    // A "black bar" is a name, and no color of one.
    let is_named = one_tool(&mut { *p }).is_some();
    let has_color = !is_named && color(p).is_some();
    let before = p.at;
    let tool = one_tool(p)?;
    if let Some(place) = place {
        // "The second circle" can be the fourth shape.
        let is_any_shape = names_the_tool(p.from(before), tool);
        return (!has_color && is_any_shape).then_some(Which::Tool(tool, place));
    }
    if let Some(number) = p.read(|p| {
        p.skip("number");
        count(p).filter(|_| !p.begins("points|pixels|percent|degrees|times|steps"))
    }) {
        let number = usize::try_from(number).ok()?;
        return Some(Which::Tool(tool, Nth::Number(number)));
    }
    has_article.then_some(Which::Tool(tool, Nth::Only))
}

/// Whether the word is the name of the whole tool, and not of one of its forms.
fn names_the_tool(mut p: Phrase, tool: Tool) -> bool {
    let (_, name, _) = MARKS
        .iter()
        .find(|(known, ..)| *known == tool)
        .unwrap_or(&MARKS[0]);
    p.eat(name)
}

/// "The text that says click here", "the one saying click here", and "click here" in quotes.
fn saying(p: &mut Phrase) -> Option<Which> {
    let quoted = |p: &mut Phrase| {
        let words = p.until(p.at + 1).said();
        p.next()
            .filter(|word| word.is_quoted())
            .map(|_| Which::Saying(words.into()))
    };
    if let Some(found) = p.read(quoted) {
        return Some(found);
    }
    p.skip("the");
    if !p.eat("one|mark") {
        one_tool(p)?;
    }
    if !p.eat("that says|which says|saying|with the words|with the text|that reads") {
        return None;
    }
    if let Some(found) = p.read(quoted) {
        return Some(found);
    }
    // Without quotes, the words go on up to the next order.
    let begin = *p;
    while !p.is_empty() {
        p.at += 1;
        if joint(*p) != Joint::Nothing && reads_on(*p) {
            break;
        }
    }
    let words = begin.until(p.at).said();
    (!words.is_empty()).then(|| Which::Saying(words.into()))
}
