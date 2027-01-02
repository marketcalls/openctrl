//! Verbs that say by themselves what is put: "write", "hide", "highlight", "number", "underline".

use super::nouns::without_place;
use super::{BLACK, Piece, State, orders, tail};
use crate::address::is_site_ending;
use crate::editor::said::about::{is_a_window, is_written_elsewhere, tells_somebody};
use crate::editor::said::amount::{count, times};
use crate::editor::said::color::color;
use crate::editor::said::looks::{About, look};
use crate::editor::said::open::written;
use crate::editor::said::phrase::{Phrase, Reader};
use crate::editor::said::place::{Wanted, thing, two};
use crate::editor::said::which::surely;
use crate::editor::said::words::Word;
use crate::editor::{Amount, At, Cover, Form, Order, Setting, Side, Tool};
use crate::indian;
use crate::touch::is_to_be_written;

pub(super) fn read(p: Phrase) -> Option<Vec<Order>> {
    const READERS: [Reader; 10] = [
        write,
        hide,
        simplify,
        turn_into_bars,
        number,
        highlight,
        magnify,
        connect,
        around,
        underline,
    ];
    READERS.iter().find_map(|read| read(p))
}

fn state(tool: Tool, wanted: Wanted) -> State {
    State {
        wanted,
        ..State::new(tool).with_place()
    }
}

/// What the verb is about, and what is said behind that.
fn object(mut p: Phrase, state: State) -> Option<(At, Vec<Piece>)> {
    let at = thing(&mut p, state.wanted, &|rest| tail(rest, state).is_some())?;
    Some((at, tail(p, state)?))
}

fn write(mut p: Phrase) -> Option<Vec<Order>> {
    let is_certain = p.eat(
        "write the words|write the text|write the word|put the words|put the text|put the word|add the words|add the text|\
         add the word|insert the words|insert the text|put the writing",
    );
    let is_verb = is_certain || p.eat("write|write down|type|type in");
    // "Put 'click here' on Save" is a text, whatever the verb.
    if !is_verb && !p.eat("put|add|place|insert") {
        return None;
    }
    if is_verb {
        skip_do(&mut p);
    }
    let is_quoted = p.begins_with_quotes();
    if !is_quoted {
        // "Write it", "write a summary" and "write to Sam" say what to write about, and not the words.
        let about_it = "for it|for this|for that|about it|about this|for the picture|about the picture|of the picture|of it|\
            for me";
        let is_about_it = (p.at..p.end).any(|at| {
            let mut rest = p.from(at);
            rest.eat(about_it) && rest.is_over()
        });
        // "Write a big red hello" says how it is to look, and nobody knows where that ends.
        let describes = {
            let mut text = p;
            text.eat("a|an") && look(&mut text, &mut About::tool(Tool::Text)).is_some()
        };
        let thinks = describes || !is_certain && (is_to_be_written(p.said()) || is_about_it);
        let is_question = p.sentence.text.trim_end().ends_with('?');
        let asks = !is_question && p.begins("to|about|what|how|why|where|something");
        let is_for_others = !is_certain && (is_written_elsewhere(p) || is_for_a_field(p));
        if !is_verb || thinks || asks || tells_somebody(p) || is_for_others {
            return None;
        }
    }
    let state = State::new(Tool::Text).with_words();
    let words = written(&mut p, &|rest| tail(rest, state).is_some())?;
    let first = vec![Setting::Words(words.into())];
    Some(orders(Tool::Text, first, None, tail(p, state)?))
}

/// "Type karo hello" writes "hello".
fn skip_do(p: &mut Phrase) {
    let said = p.said();
    let without = said.len() - indian::after_do(said).len();
    let rest = p.rest();
    let Some(first) = rest.first() else { return };
    let is_gone = |word: &&Word| word.place.start < first.place.start + without;
    p.at += rest.iter().take_while(is_gone).count();
}

/// "My name", "it into my notes", "on the button hello", "hello and press enter", "Sam at example dot com". Some of it is no text,
/// and nobody knows for sure which part.
fn is_for_a_field(p: Phrase) -> bool {
    const GOES_ON: &str = "and press|and hit|and send|and then press|but dont|then press|then hit|then click|and press enter";
    let begins_with_it = p.begins("it|this|that")
        && p.from(p.at + 1)
            .begins("down|into|in|on|onto|to|at|there|here|next");
    let begins_with_a_place =
        p.begins("in the|in my|into|on the|onto|at the|next to|below the|above the|under the");
    let is_an_address = p
        .rest()
        .windows(2)
        .any(|two| two[0].plain == "dot" && is_site_ending(&two[1].plain));
    let goes_on = (p.at + 1..p.end).any(|at| p.from(at).begins(GOES_ON));
    begins_with_it
        || begins_with_a_place
        || is_an_address
        || goes_on
        || p.begins("my") && p.rest().len() == 2
}

fn hide(mut p: Phrase) -> Option<Vec<Order>> {
    let is_only_black = p.begins("black") && !p.begins("black out");
    let first = match p.one_of(&[
        (
            "hide|cover|cover up|conceal|mask|censor|redact|black out|blackout|blank out|black",
            Cover::BlackOut,
        ),
        ("blur|blur out|smudge", Cover::Blur),
        (
            "pixelate|put squares over|put squares on|put coarse squares over",
            Cover::Squares,
        ),
    ])? {
        Cover::BlackOut => BLACK,
        cover => Setting::Cover(cover),
    };
    // "Hide the arrow" can mean the mark or what stands in the picture.
    let can_be_a_mark = p.now.has_marks && p.begins("the|this|that");
    if can_be_a_mark && surely(&mut { p }).is_some() {
        return None;
    }
    let state = state(Tool::Hide, Wanted::HIDDEN);
    // "Black the name out".
    let has_out = |mut rest: Phrase| rest.eat("out") && tail(rest, state).is_some();
    let at = thing(&mut p, state.wanted, &|rest| {
        has_out(rest) || !is_only_black && tail(rest, state).is_some()
    })?;
    p.skip("out");
    // To hide a mark can mean to cover it or to take it away.
    let is_seen = match &at {
        At::Mark(_) => false,
        // "Hide the browser" is for whoever moves windows.
        At::Named(name) => !is_a_window(name),
        _ => true,
    };
    is_seen.then_some(())?;
    Some(orders(Tool::Hide, vec![first], Some(at), tail(p, state)?))
}

/// "Simplify the form".
fn simplify(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("simplify|make simple").then_some(())?;
    let (at, pieces) = object(p, state(Tool::Simplify, Wanted::HIDDEN))?;
    Some(orders(Tool::Simplify, Vec::new(), Some(at), pieces))
}

/// "Turn all words into gray bars".
fn turn_into_bars(mut p: Phrase) -> Option<Vec<Order>> {
    const INTO: &str = "into|to|with|by|as";
    p.eat("turn|change|replace|make|show|cover").then_some(())?;
    p.skip("all the|all of the|all|the");
    p.eat("words|text|texts|writing|letters").then_some(())?;
    let at = match p.eat("in|of|on") {
        true => thing(&mut p, Wanted::ONE, &|rest| rest.begins(INTO))?,
        false => At::Everything,
    };
    p.skip(INTO);
    let mut first = vec![Setting::PicturesToo(false)];
    if let Some(color) = color(&mut p) {
        first.extend([Setting::ColorsFromPicture(false), Setting::Color(color)]);
    }
    p.eat("bars|lines|bar|blocks").then_some(())?;
    let pieces = tail(p, state(Tool::Simplify, Wanted::HIDDEN))?;
    Some(orders(Tool::Simplify, first, Some(at), pieces))
}

/// "Number From, To, Your mail and Book".
fn number(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("number|enumerate").then_some(())?;
    // "Number 3" is the name of a mark.
    if p.plain()
        .starts_with(|c: char| c.is_ascii_digit() || c == '-')
        || count(&mut { p }).is_some()
    {
        return None;
    }
    let (at, pieces) = object(p, state(Tool::Steps, Wanted::SEEN))?;
    // "Number them" leaves open what they are, and so does "the buttons".
    let is_named = match &at {
        At::Each(_) => true,
        At::Named(name) => p.begins_with_quotes() || name.starts_with(char::is_uppercase),
        _ => false,
    };
    is_named.then(|| orders(Tool::Steps, Vec::new(), Some(at), pieces))
}

/// Something in the picture, and not a mark or all of it.
fn is_seen(at: &At) -> bool {
    !matches!(at, At::Mark(_) | At::Everything)
}

/// "Mark the two dates in yellow", and "mark the price with a box".
fn highlight(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("mark|highlight").then_some(())?;
    if let Some((at, pieces)) = object(p, state(Tool::Marker, Wanted::SEEN)) {
        return is_seen(&at).then(|| orders(Tool::Marker, Vec::new(), Some(at), pieces));
    }
    let with_a_mark = |mut p: Phrase| p.eat("with|by").then(|| without_place(p)).flatten();
    let at = thing(&mut p, Wanted::SEEN, &|rest| with_a_mark(rest).is_some())?;
    Some(at_this(with_a_mark(p)?, at))
}

fn at_this(mut orders: Vec<Order>, place: At) -> Vec<Order> {
    if let Some(Order::Put { at, .. }) = orders.first_mut() {
        *at = place;
    }
    orders
}

/// "Magnify the price", "show the window of the cabin bigger".
fn magnify(mut p: Phrase) -> Option<Vec<Order>> {
    let state = state(Tool::Magnify, Wanted::SEEN);
    if p.eat("magnify|enlarge|blow up") {
        let (at, pieces) = object(p, state)?;
        return is_seen(&at).then(|| orders(Tool::Magnify, Vec::new(), Some(at), pieces));
    }
    p.eat("show|show me").then_some(())?;
    let bigger = |mut p: Phrase| -> Option<(Vec<Setting>, Vec<Piece>)> {
        p.skip("in");
        if let Some(found) = times(&mut p) {
            let is_big = p.eat("as big|bigger|larger|as large|the size|its size|magnified");
            let first = vec![Setting::Bigger(Amount::To(found))];
            return Some((first, is_big.then(|| tail(p, state))??));
        }
        p.skip("much|a lot|a little|a bit");
        let is_big = p.eat("bigger|larger|enlarged|magnified|big|up close|close up");
        Some((Vec::new(), is_big.then(|| tail(p, state))??))
    };
    let at = thing(&mut p, state.wanted, &|rest| bigger(rest).is_some())?;
    let (first, pieces) = bigger(p)?;
    is_seen(&at).then(|| orders(Tool::Magnify, first, Some(at), pieces))
}

/// "Connect From and To with an arrow".
fn connect(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("connect|join").then_some(())?;
    let state = state(Tool::Line, Wanted::ONE);
    let with = |mut p: Phrase| match p.eat("with|by") {
        true => without_place(p),
        false => Some(orders(Tool::Line, Vec::new(), None, tail(p, state)?)),
    };
    let (one, other) = two(&mut p, "and|to|with", &|rest| with(rest).is_some())?;
    let found = with(p)?;
    let is_line = |order: &Order| matches!(order, Order::Put { tool, .. } if [Tool::Line, Tool::Arrow].contains(tool));
    let between = At::FromTo(Box::new(one), Box::new(other));
    found
        .first()
        .is_some_and(is_line)
        .then(|| at_this(found, between))
}

/// "Circle the price", "frame the form", "point to Save".
fn around(mut p: Phrase) -> Option<Vec<Order>> {
    if p.eat("point to|point at") {
        let (at, pieces) = object(p, state(Tool::Arrow, Wanted::SEVERAL))?;
        return Some(orders(Tool::Arrow, Vec::new(), Some(at), pieces));
    }
    let form = p.one_of(&[
        ("circle|encircle", Form::Circle),
        ("frame|box in", Form::Box),
    ])?;
    // "Circle red on Save" is no circle around something red.
    let is_about = p.begins("the|a|this|that|it|my") || p.begins_with_quotes();
    let (at, pieces) = is_about.then(|| object(p, state(Tool::Shape, Wanted::ONE)))??;
    let first = vec![Setting::Form(form)];
    Some(orders(Tool::Shape, first, Some(at), pieces))
}

/// "Underline the price by hand".
fn underline(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("underline").then_some(())?;
    let read = |mut p: Phrase| {
        let is_by_hand = p.eat("by hand|with the pen|freehand");
        let tool = if is_by_hand { Tool::Pen } else { Tool::Line };
        Some((tool, tail(p, state(tool, Wanted::SEEN))?))
    };
    let at = thing(&mut p, Wanted::SEEN, &|rest| read(rest).is_some())?;
    let (tool, pieces) = read(p)?;
    let under = |at| At::Beside(Box::new(at), Side::Below);
    let under = match at {
        // A text that is a mark is underlined like any letters, and that is for somebody who knows what it is.
        At::Mark(_) => return None,
        At::Each(all) => At::Each(all.into_iter().map(under).collect()),
        at => under(at),
    };
    Some(orders(tool, Vec::new(), Some(under), pieces))
}
