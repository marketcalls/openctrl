//! Cutting: "cut out from 0:12 to 0:18", "cut off the start", "start at the second marker", "bring it back".

use super::reading::{Before, Now};
use super::when::{length, moment, stretch, time};
use crate::editor::said::amount::{nth, number};
use crate::editor::said::change::NOTHING;
use crate::editor::said::phrase::Phrase;
use crate::film::{Back, Millis, Moment, Order, Stretch};

/// What the person said to openctrl while it recorded.
const COMMANDS: &str = "my commands|the commands|my own commands|own commands|my voice commands|the voice commands|commands|\
    what i said to openctrl|what i said to you|what i told you|my orders|the orders|my words to openctrl|my words to you|\
    the words to openctrl|my command|the spoken commands|my spoken commands";
const CUT: &str = "cut out|cut off|cut away|cut|remove|delete|take out|take away|take off|get rid of|drop|throw out|throw away|\
    leave out|snip|snip out|snip off|trim|trim off|trim away|chop off|chop|clip off|clip|erase|lose";
const OUT: &str =
    "out|off|away|out of it|out of the video|from the video|off the video|again|out again|from it";
const START: &str = "the start|the beginning|start|beginning|the front|the intro|the very beginning|the start of the video|\
    the beginning of the video|the very start";
const END: &str =
    "the end|the ending|the tail|end|the outro|the very end|the end of the video|the last part";

pub(super) fn read(p: Phrase, now: Now) -> Option<Vec<Order>> {
    const READERS: [fn(Phrase, Now) -> Option<Order>; 7] = [
        keep_only,
        begins_and_ends,
        commands,
        cut,
        bring_back,
        let_go,
        choose,
    ];
    READERS
        .iter()
        .find_map(|read| read(p, now))
        .map(|one| vec![one])
}

/// "Keep only this part", "only keep from 0:12 to 0:30".
fn keep_only(mut p: Phrase, now: Now) -> Option<Order> {
    let has_only = p.eat("keep only|only keep|just keep|keep just|keep nothing but|cut out everything except|\
        remove everything except|cut everything except|cut out everything but|remove everything but|trim it to|trim the video to|\
        trim to|cut it down to|crop to|cut it to|cut the video to|cut the video down to|shorten it to|shorten the video to|only|just");
    if !has_only && !p.eat("keep") {
        return None;
    }
    // "Trim it to 30 seconds".
    if has_only
        && let Some(length) = p.read(|p| {
            let length = length(p)?;
            p.over(length)
        })
    {
        return Some(Order::TrimEnd(Moment::AfterStart(length)));
    }
    let part = stretch(&mut p, now.seen.marks)?;
    let is_named = has_only || matches!(part, Stretch::Between(..));
    (is_named && part != Stretch::Everything).then(|| p.over(Order::KeepOnly(part)))?
}

/// "Start at the second marker", "the video ends at 1:20", "make it 30 seconds long".
fn begins_and_ends(mut p: Phrase, now: Now) -> Option<Order> {
    if let Some(length) = p.read(|p| {
        p.eat("make it|make the video|the video should be|it should be")
            .then_some(())?;
        let found = time(p)?.millis;
        p.eat("long|in length").then_some(())?;
        p.over(found)
    }) {
        return (length > Millis(0)).then_some(Order::TrimEnd(Moment::AfterStart(length)));
    }
    p.skip("let it|let the video|make it|make the video|it should|the video should|the video|it");
    let is_start = p.one_of(&[
        (
            "start|begin|starts|begins|start the video|begin the video|start it|begin it",
            true,
        ),
        (
            "end|finish|ends|finishes|end the video|finish the video|end it",
            false,
        ),
    ])?;
    p.skip("only");
    if !p.begins("here|right here|there") && !p.eat("at|with|from|on|after") {
        return None;
    }
    p.skip("right");
    let place = moment(&mut p, now.seen.marks)?;
    p.over(match is_start {
        true => Order::TrimStart(place),
        false => Order::TrimEnd(place),
    })
}

/// "Cut out my commands again", and "bring my commands back".
fn commands(mut p: Phrase, _now: Now) -> Option<Order> {
    const AGAIN: &str =
        "back|back in|again|in|back again|in the video|in it|back into the video|out again|out|off";
    let is_out = p.one_of(&[
        (CUT, true),
        ("hide|without|no", true),
        ("bring back|bring|put back|put|get back|get|show|show me|keep|restore|i want|i want back|with|add|leave|include|\
            dont cut out|do not cut out|dont cut|i need", false),
    ])?;
    p.eat(COMMANDS).then_some(())?;
    p.skip(AGAIN);
    p.over(match is_out {
        true => Order::CutOwnCommands,
        false => Order::BringBack(Back::OwnCommands),
    })
}

fn cut(mut p: Phrase, now: Now) -> Option<Order> {
    let begin = p;
    if !p.eat(CUT) {
        let part = (now.before == Before::Cut).then(|| stretch(&mut p, now.seen.marks))??;
        p.skip(OUT);
        return matches!(part, Stretch::Between(..)).then(|| p.over(as_trim(part)))?;
    }
    let is_cut = begin.begins("cut|cut out|cut off|cut away|snip|chop|trim|clip");
    p.skip("out");
    // "Cut that part out from 0:12 to 0:18".
    p.read(|p| {
        let is_it = p.eat("it|this|that|this part|that part|the part") && p.eat("out|off|away");
        (is_it && !p.is_over()).then_some(())
    });
    if p.is_over() {
        // "Delete" alone can mean the whole recording.
        return (is_cut || now.seen.is_chosen).then_some(Order::CutOut(Stretch::Chosen));
    }
    p.read(|p| at_the_start_or_end(p, now)).or_else(|| {
        let part = stretch(&mut p, now.seen.marks)?;
        p.skip(OUT);
        let is_named = begin.contains("part|piece|section|bit|selection|selected|chosen");
        let is_certain =
            is_cut || is_named || now.seen.is_chosen || matches!(part, Stretch::Between(..));
        // "Everything" is never meant, and the cutter says so if it is.
        is_certain.then(|| p.over(as_trim(part)))?
    })
}

/// "Everything after 1:20" is the end, and "the first five seconds" are the start.
fn as_trim(part: Stretch) -> Order {
    const START: Moment = Moment::AfterStart(Millis(0));
    const END: Moment = Moment::BeforeEnd(Millis(0));
    match part {
        Stretch::Between(START, to) if to != END => Order::TrimStart(to),
        Stretch::Between(from, END) if from != START => Order::TrimEnd(from),
        part => Order::CutOut(part),
    }
}

/// "The start", "the start up to here", "five seconds from the end".
fn at_the_start_or_end(p: &mut Phrase, now: Now) -> Option<Order> {
    let ends = [(START, true), (END, false)];
    let much = p.read(|p| {
        p.skip("the");
        let length = length(p)?;
        p.eat("at|from|off|of|in").then_some(())?;
        let is_start = p.one_of(&ends)?;
        Some((length, is_start))
    });
    if let Some((length, is_start)) = much {
        return p.over(match is_start {
            true => Order::TrimStart(Moment::AfterStart(length)),
            false => Order::TrimEnd(Moment::BeforeEnd(length)),
        });
    }
    let is_start = p.one_of(&ends)?;
    p.skip(OUT);
    if p.is_over() {
        return Some(match is_start {
            true => Order::TrimStart(Moment::Here),
            false => Order::TrimEnd(Moment::Here),
        });
    }
    if p.eat("by") {
        let length = length(p)?;
        return p.over(match is_start {
            true => Order::TrimStart(Moment::AfterStart(length)),
            false => Order::TrimEnd(Moment::BeforeEnd(length)),
        });
    }
    match is_start {
        true => p.eat("up to|until|till|to|at|before|up until|from"),
        false => p.eat("from|after|at|to|starting at|starting from"),
    }
    .then_some(())?;
    let place = moment(p, now.seen.marks)?;
    p.skip("on|onwards");
    // "From the start to 0:12" is no place behind the start.
    p.over(match is_start {
        true => Order::TrimStart(place),
        false => Order::TrimEnd(place),
    })
}

/// "Bring it back", "put the start back", "bring back everything from 0:12 to 0:18".
fn bring_back(mut p: Phrase, now: Now) -> Option<Order> {
    const LAST: &str = "it|that|this|the last one|the last cut|the last part|what i cut out|what i cut|the cut|the part|that part|\
        this part|what i cut out last|what i just cut|what i just cut out|the last thing|them";
    const ALL: &str = "everything|all|all of it|everything i cut out|everything that i cut out|everything that was cut out|\
        all cuts|all the cuts|all parts|all the parts|all of them|what was cut out|everything i cut|the whole video";
    if p.eat("uncut|undo the cut|undo the last cut|take back the cut|take the cut back") {
        p.skip("it");
        return p.over(Order::BringBack(Back::Last));
    }
    let is_back = p.eat("bring back|put back|get back|give me back|restore|add back|bring me back");
    if !is_back && !p.eat("bring|put|get|i want|give me|take|add|i need") {
        return None;
    }
    p.skip("in");
    let begin = p;
    let back = p.one_of(&[
        (ALL, Back::Everything),
        (LAST, Back::Last),
        (START, Back::Start),
        (END, Back::End),
    ]);
    let after_it = |p: &mut Phrase| {
        let has_back = p.eat("back|back in|back into the video|back again|back in again|in again");
        p.skip("again|please");
        (is_back || has_back) && p.is_over()
    };
    if let Some(back) = back
        && p.read(|p| after_it(p).then_some(())).is_some()
    {
        return Some(Order::BringBack(back));
    }
    let mut p = begin;
    if let Some(number) = p.read(|p| {
        let number = numbered(p)?;
        after_it(p).then_some(number)
    }) {
        return Some(Order::BringBack(Back::Number(number)));
    }
    // "Everything from 0:12 to 0:18".
    let part = stretch(&mut p, now.seen.marks)?;
    after_it(&mut p).then_some(Order::BringBack(Back::Part(part)))
}

/// "Number 3", "cut 3", "the third cut": one of the cuts as the timeline counts them.
fn numbered(p: &mut Phrase) -> Option<usize> {
    const CUTS: &str = "cut|part|cut out part|piece|cut piece|one";
    p.skip("the");
    if let Some(place) = p.read(|p| {
        let place = nth(p)?;
        p.eat(CUTS).then_some(place)
    }) {
        return Some(place);
    }
    let is_named = p.eat("cut|part|piece");
    // "Bring back 3" could also be the third second.
    (p.eat("number") || is_named).then_some(())?;
    let found = number(p).filter(|it| *it >= 1.0 && it.fract() == 0.0)?;
    Some(found as usize)
}

/// "Choose nothing", "deselect it".
fn let_go(mut p: Phrase, _now: Now) -> Option<Order> {
    p.eat(NOTHING).then(|| p.over(Order::LetGo))?
}

/// "Choose from 0:12 to 0:18", or only "from 0:12 to 0:18".
fn choose(mut p: Phrase, now: Now) -> Option<Order> {
    let has_verb = p.eat("choose|select|mark|pick|take|highlight");
    if !has_verb && !p.is_alone {
        return None;
    }
    let part = stretch(&mut p, now.seen.marks)?;
    match part {
        Stretch::Between(from, to) => p.over(Order::Choose(from, to)),
        Stretch::Everything if has_verb => p.over(Order::Choose(
            Moment::AfterStart(Millis(0)),
            Moment::BeforeEnd(Millis(0)),
        )),
        _ => None,
    }
}
