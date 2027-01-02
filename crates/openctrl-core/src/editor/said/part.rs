//! A part of the picture itself: choosing it, cutting it, filling it and taking it out.

use super::amount::{count, number};
use super::change::a_mark_is_meant;
use super::color::{color, ends_with_a_color};
use super::effect::is_an_effect;
use super::looks::{self, About, FORMS, Look};
use super::open::{Ends, name};
use super::phrase::Phrase;
use super::place::{Wanted, at, beyond, spot_or_half, thing};
use super::which::surely;
use crate::editor::{Across, At, Behind, Crop, EdgeForm, Form, Order, Ratio, Setting, Spot, Tool};

pub(super) fn read(p: Phrase) -> Option<Vec<Order>> {
    const READERS: [fn(Phrase) -> Option<Order>; 9] = [
        strip, take_out, lift, crop, cut_off, keep_only, same_color, erase, fill,
    ];
    let one = READERS.iter().find_map(|read| read(p));
    one.map(|one| vec![one]).or_else(|| choose(p))
}

fn is_over(p: Phrase) -> bool {
    p.is_over()
}

/// "Take out the strip between the photo and the price".
fn strip(mut p: Phrase) -> Option<Order> {
    p.eat("take out|cut out|cut|remove|take|delete")
        .then_some(())?;
    let all = "everything|all|whatever is|what is";
    let (is_strip, across) = match p.eat(all) {
        true => (false, None),
        false => {
            p.skip("the|a");
            let ways = [
                ("vertical|upright", Across::TopToBottom),
                ("horizontal", Across::LeftToRight),
            ];
            let across = p.one_of(&ways);
            let is_strip = p.eat("strip|stripe");
            (is_strip || p.eat("part|piece|section")).then_some(())?;
            (is_strip, across)
        }
    };
    p.skip("out");
    let across = across.unwrap_or_default();
    let ends = |rest: Phrase| strip_ends(rest, across).is_some();
    let found = at(&mut p, Wanted::ONE, &ends)?;
    // "The part on the left" is no strip, but between two things there is one.
    (is_strip || matches!(found, At::Between(..))).then_some(())?;
    let (across, edge, gap) = strip_ends(p, across)?;
    Some(Order::CutOut {
        at: found,
        across,
        edge,
        gap,
    })
}

/// How the strip lies, and what the place looks like where it was.
fn strip_ends(mut p: Phrase, across: Across) -> Option<(Across, Option<EdgeForm>, f32)> {
    let (mut across, mut edge, mut gap) = (across, None, 0.0);
    const WAYS: &[(&str, Across)] = &[
        (
            "across|from left to right|horizontally|from side to side",
            Across::LeftToRight,
        ),
        (
            "down|from top to bottom|vertically|up and down",
            Across::TopToBottom,
        ),
    ];
    while !p.is_over() {
        p.skip_and();
        p.skip("out");
        if let Some(way) = p.one_of(WAYS) {
            across = way;
            continue;
        }
        p.skip("with|leave|leaving");
        p.skip("a|an");
        if let Some(form) = p.read(|p| {
            let form = p.one_of(EDGES)?;
            p.eat("edge|edges|cut").then_some(form)
        }) {
            edge = Some(form);
            continue;
        }
        gap = p.read(|p| {
            if p.eat("no gap|without a gap") {
                return Some(0.0);
            }
            if p.eat("gap") {
                p.skip("of");
            }
            let found = number(p).filter(|it| *it >= 0.0)?;
            p.skip("points|point|pixels|pixel");
            p.skip("gap|of a gap|of room|between them");
            Some(found)
        })?;
    }
    Some((across, edge, gap))
}

/// How an edge can look, for a strip that was cut out and for the whole picture.
pub(super) const EDGES: &[(&str, EdgeForm)] = &[
    ("torn|ragged|ripped|jagged|rough", EdgeForm::Torn),
    ("wavy|waves|wave|curly", EdgeForm::Waves),
    ("faded|fading|fade|soft|blurred", EdgeForm::Fade),
    ("zigzag|zig zag|zigzagged", EdgeForm::Zigzag),
    ("scalloped|scallop|half circles|bumpy", EdgeForm::Round),
];

const BEHINDS: &[(&str, Behind)] = &[
    (
        "leave it empty|empty|leaving it empty|leave a hole|leaving a hole|with a hole|with nothing behind it|see through|\
         leave nothing behind",
        Behind::Empty,
    ),
    (
        "fill it in|filled in|fill the hole|fill the gap|filling the gap|filling the hole|and fill it",
        Behind::FilledIn,
    ),
];

fn behind(mut p: Phrase) -> Option<Behind> {
    p.skip_and();
    let found = p.one_of(BEHINDS).unwrap_or_default();
    p.over(found)
}

/// "Take it out", "cut it out and leave it empty", "delete it", for the part that is chosen.
fn take_out(mut p: Phrase) -> Option<Order> {
    const IT: &str = "it|this|that|this part|that part|the chosen part|the selected part|the selection|the chosen area|\
        the selected area|what is chosen|whats chosen";
    if !p.now.has_part || p.now.is_chosen {
        return None;
    }
    let is_gone = p.eat("delete|remove|erase|get rid of|cut out|take out|clear");
    if !is_gone && !p.eat("cut|take") {
        return None;
    }
    p.eat(IT).then_some(())?;
    if !is_gone && !p.eat("out|away") {
        return None;
    }
    behind(p).map(Order::TakeOut)
}

/// "Make it movable", "lift it out".
fn lift(mut p: Phrase) -> Option<Order> {
    if !p.now.has_part || p.now.is_chosen {
        return None;
    }
    const IT: &str = "it|this|that|this part|that part|the chosen part|the selected part|the selection|the chosen area";
    if p.eat("lift|lift up|lift out|pick up|detach") {
        p.eat(IT).then_some(())?;
        p.skip("up|out|off");
    } else {
        p.eat("make|turn").then_some(())?;
        p.eat(IT).then_some(())?;
        p.eat("movable|moveable|a mark|a mark of its own|into a mark|a piece of its own|a piece")
            .then_some(())?;
    }
    behind(p).map(Order::Lift)
}

fn crop(mut p: Phrase) -> Option<Order> {
    p.eat("crop|trim|cut").then_some(())?;
    let is_crop = p.sentence.words[p.at - 1].plain == "crop";
    let begin = p;
    p.skip("it|this|the picture|the image|the screenshot|this picture|the whole picture");
    p.skip("down");
    if p.is_over() {
        let has_part = p.now.has_part && !p.now.is_chosen;
        return is_crop.then_some(match has_part {
            true => Order::Crop(Crop::To(At::Free)),
            // Nobody has said to what, so it is about the tool.
            false => Order::Take(Tool::Crop),
        });
    }
    if let Some(found) = p.read(|p| {
        p.skip("to|as|in");
        let found = sides(p)?;
        p.over(found)
    }) {
        return Some(Order::Crop(found));
    }
    if p.eat("to|around|down to") {
        p.skip("just|only");
        // "To 0 by 0" is no place, and no size either.
        if number(&mut { p }).is_some() {
            return None;
        }
        return thing(&mut p, Wanted::ONE, &is_over).map(|at| Order::Crop(Crop::To(at)));
    }
    // "Crop everything below Book", also with "off" at the end.
    let ends = |mut rest: Phrase| {
        rest.skip("off|away");
        rest.is_over()
    };
    let at = beyond(&mut { begin }, &ends)?;
    Some(Order::Crop(Crop::Off(at)))
}

/// "16 by 9", "square", "800 by 600 pixels".
fn sides(p: &mut Phrase) -> Option<Crop> {
    /// A ratio has small numbers, and nobody wants a picture of 16 pixels.
    const LARGEST_RATIO: u32 = 32;
    p.skip("a|the");
    p.skip("ratio of|format|size of|ratio");
    if p.eat("square|a square") {
        return Some(Crop::Ratio(Ratio(1, 1)));
    }
    if p.eat("widescreen|wide screen") {
        return Some(Crop::Ratio(Ratio(16, 9)));
    }
    let width = count(p)?;
    let is_ratio_word = p.begins("to");
    p.eat("by|to|times").then_some(())?;
    let height = count(p)?;
    let is_size = p.eat("pixels|pixel|points");
    let is_ratio = width.max(height) <= LARGEST_RATIO && !is_size;
    match is_ratio {
        true => Some(Crop::Ratio(Ratio(width, height))),
        false => (!is_ratio_word).then_some(Crop::Size(width, height)),
    }
}

/// "Cut off everything below Book", "cut off the bottom".
fn cut_off(mut p: Phrase) -> Option<Order> {
    let has_off = p.eat("cut off|crop off|cut away|crop away|trim off|chop off|crop out|trim away");
    if !has_off && !p.eat("cut|crop|remove|take away|trim|delete|erase|take") {
        return None;
    }
    let off = |mut p: Phrase| {
        let is_off = p.eat("off|away") || has_off;
        p.over(()).is_some() && is_off
    };
    if let Some(at) = beyond(&mut { p }, &|rest| rest.is_over() || off(rest)) {
        return Some(Order::Crop(Crop::Off(at)));
    }
    p.begins("the").then_some(())?;
    let side = spot_or_half(&mut p).filter(|_| off(p))?;
    // The middle cannot be cut off.
    (side != At::Spot(Spot::Middle)).then_some(Order::Crop(Crop::Off(side)))
}

/// "Keep only the form".
fn keep_only(mut p: Phrase) -> Option<Order> {
    p.eat("keep only|only keep|leave only|keep just|show only|cut it down to|cut down to")
        .then_some(())?;
    let at = thing(&mut p, Wanted::ONE, &is_over)?;
    (at != At::Everything).then_some(Order::Crop(Crop::To(at)))
}

/// Settings up to the end of the order, and only those that somebody has who chooses by color or fills.
fn settings(p: Phrase, tool: Tool) -> Option<Vec<Setting>> {
    if p.is_over() {
        return Some(Vec::new());
    }
    let looks = looks::all(p, &mut About::tool(tool))?;
    let of_this = |look| match look {
        Look::Is(
            setting @ (Setting::Alike(_)
            | Setting::Everywhere(_)
            | Setting::Behind(_)
            | Setting::SeeThrough(_)
            | Setting::Width(_)
            | Setting::SoftEdge(_)),
        ) => Some(setting),
        _ => None,
    };
    looks.into_iter().map(of_this).collect()
}

/// "Choose everything that is white", "choose the same color as the button".
fn same_color(mut p: Phrase) -> Option<Order> {
    p.eat("choose|select|pick|take").then_some(())?;
    let tool = Tool::SameColor;
    if let Some(at) = p.read(|p| {
        p.skip("everything|all|everything with|all with");
        p.skip("in|with|that has");
        p.eat(
            "the same color as|the same colour as|the color of|the colour of|the same color like",
        )
        .then_some(())?;
        thing(p, Wanted::ONE, &|rest| settings(rest, tool).is_some())
    }) {
        return Some(Order::SameColor(Err(at), settings(p, tool)?));
    }
    p.eat("everything that is|everything thats|everything which is|everything|all that is|all the|all|anything that is|\
        all parts that are|every")
        .then_some(())?;
    p.skip("in");
    let found = color(&mut p)?;
    // "All red ones" are marks.
    if p.begins("ones|one|marks") {
        return None;
    }
    p.skip("parts|areas|things|pixels|places|spots");
    Some(Order::SameColor(Ok(found), settings(p, tool)?))
}

/// Whether the words up to the end of the order say which mark is meant.
fn is_a_mark(mut p: Phrase, ends: Ends) -> bool {
    surely(&mut p).is_some() && ends(p)
}

/// "Erase the sun".
fn erase(mut p: Phrase) -> Option<Order> {
    let is_erased = p.eat("erase|rub out|wipe out|wipe away|wipe off|rub away|retouch");
    if !is_erased && !p.eat("remove") {
        return None;
    }
    let ends = |rest: Phrase| {
        let mut rest = rest;
        rest.skip("from the picture|out of the picture|from the image");
        settings(rest, Tool::Eraser).is_some()
    };
    // "Erase the second arrow" takes the mark away, and not what is under it. "Remove the edge" is about one as well.
    let is_of_a_mark =
        a_mark_is_meant(p) && p.begins("the edge|the shadow|the outline|the inside|the filling");
    if is_of_a_mark || is_a_mark(p, &ends) {
        return None;
    }
    let at = thing(&mut p, Wanted::SEEN, &ends)?;
    let is_seen = match &at {
        At::Mark(_) | At::Everything | At::Private => false,
        // "Remove the file" is about something else, and nobody can take that back.
        At::Named(name) => is_erased || !super::about::is_outside(name),
        // "Remove the border and the logo" is half an effect.
        At::Each(all) => is_erased || !all.iter().any(is_an_effect),
        _ => true,
    };
    p.skip("from the picture|out of the picture|from the image");
    is_seen.then_some(Order::Erase(at, settings(p, Tool::Eraser)?))
}

/// "The edge" and "the inside" are changed with the mark that has them. In "the button red and the sky blue", the first color was
/// taken for a part of the name.
fn is_of_a_mark(at: &At) -> bool {
    const LOOKS: &str = "color|colour|text|arrow|words|it|shadow|edge|edges|outline|inside|letters|line|head|border|frame";
    let has_look = |name: &str| {
        let name = name.to_lowercase();
        let first = name.split(' ').next().unwrap_or_default();
        LOOKS.split('|').any(|known| known == first)
    };
    match at {
        At::Named(name) => has_look(name),
        At::Each(all) => all.iter().any(|at| match at {
            At::Named(name) => has_look(name) || ends_with_a_color(name),
            _ => false,
        }),
        _ => false,
    }
}

/// "Make the button blue", "fill the box with yellow".
fn fill(mut p: Phrase) -> Option<Order> {
    let colored = |mut p: Phrase| {
        p.skip("with|in|to|into");
        p.skip("a|the");
        let found = color(&mut p)?;
        p.skip("and");
        p.skip("with|in");
        Some((found, settings(p, Tool::Fill)?))
    };
    p.eat("make|fill|fill in|color|colour|paint|turn|change|color in|colour in")
        .then_some(())?;
    // A mark that is called so is changed, and not the picture under it.
    let is_mark = surely(&mut { p }).is_some() && !(p.now.has_part && !p.now.is_chosen);
    if is_mark || p.begins("all|every|everything|the background|background|the canvas|canvas") {
        return None;
    }
    let at = thing(&mut p, Wanted::SEEN, &|rest| colored(rest).is_some())?;
    let is_seen = matches!(at, At::Named(_) | At::Free | At::Each(_) | At::Spot(_));
    let (color, settings) = colored(p).filter(|_| is_seen && !is_of_a_mark(&at))?;
    Some(Order::Fill(color, at, settings))
}

/// "Choose the part with the form", "choose a circle around the cabin".
fn choose(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("choose|select|pick|mark out").then_some(())?;
    if p.now.has_marks && is_a_mark(p, &is_over) && !p.begins("the whole picture|everything") {
        return None;
    }
    let begin = p;
    p.skip("the|a|an");
    let form = p.one_of(FORMS);
    let is_part = form.is_some() || p.eat("part|area|region|place|piece|section");
    if is_part && p.eat("with|around|of|round|that shows|containing|on|in") {
        let at = thing(&mut p, Wanted::ONE, &is_over)?;
        return Some(vec![Order::Area(form.unwrap_or_default(), at)]);
    }
    if is_part {
        // "Choose the part between From and To".
        let at = between_or_beyond(begin)?;
        return Some(vec![Order::Area(form.unwrap_or_default(), at)]);
    }
    p = begin;
    if p.eat("the whole picture|the picture|all of the picture|the whole image|the image") {
        return p.over(vec![Order::Area(Form::Box, At::Everything)]);
    }
    if let Some(found) = p.read(|p| spot_or_half(p).filter(|_| p.is_over())) {
        return Some(vec![Order::Area(Form::Box, found)]);
    }
    // "Choose the form". Without an article it may be a word from another window.
    let has_article = p.begins("the|this|that") || p.begins_with_quotes();
    let found = has_article.then(|| name(&mut p, &is_over))??;
    let is_here =
        !super::about::is_outside(found) && !found.contains("color") && !found.contains("colour");
    is_here.then(|| vec![Order::Area(Form::Box, At::Named(found.into()))])
}

fn between_or_beyond(mut p: Phrase) -> Option<At> {
    beyond(&mut { p }, &is_over).or_else(|| {
        p.skip("the|a");
        p.eat("part|area|region|place|piece|section")
            .then_some(())?;
        p.begins("between")
            .then(|| at(&mut p, Wanted::ONE, &is_over))?
    })
}
