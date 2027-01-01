//! "Hide the top right corner from 0:05 to 0:20", "hide the mail address", "show it again".
//!
//! What is hidden is named as in the editor for pictures, so the editor reads that part.

use super::reading::Now;
use super::when::{moment, stretch};
use crate::editor::said::amount::{nth, number};
use crate::editor::said::phrase::Phrase;
use crate::editor::{self, At, Tool};
use crate::film::{Millis, Moment, Order, Stretch};

const HIDE: &str = "hide|cover|cover up|black out|blacken|blur|redact|censor|block out|obscure|mask|pixelate|make black|\
    paint over|put a black box over|put a black box on|dont show|do not show|black";

/// In words. Whoever says more describes something, and looking for that is for an AI.
const LONGEST_NAME: usize = 12;

pub(super) fn read(p: Phrase, now: Now) -> Option<Vec<Order>> {
    hide(p, now)
        .map(|one| vec![one])
        .or_else(|| show_again(p, now))
}

/// Without a time it is hidden from the beginning to the end. That is the safe side: too much can be seen and taken back.
fn hide(mut p: Phrase, now: Now) -> Option<Order> {
    if let Some(during) = p.read(|p| {
        let during = during(p, now)?;
        p.eat(HIDE).then_some(during)
    }) {
        return Some(Order::Hide(thing(p)?, during));
    }
    p.eat(HIDE).then_some(())?;
    // A name can hold any word, so a time behind it is looked for first.
    let with_a_time = (p.at + 1..p.end).find_map(|behind| {
        let mut time = p.from(behind);
        let during = during(&mut time, now)?;
        time.is_over().then_some(())?;
        Some(Order::Hide(thing(p.until(behind))?, during))
    });
    with_a_time.or_else(|| {
        let at = thing(p)?;
        // Nobody wants a video that is black from the beginning to the end.
        (at != At::Everything).then_some(Order::Hide(at, Stretch::Everything))
    })
}

/// When. Also "after 0:20" and "until 0:20", which are parts of their own here.
fn during(p: &mut Phrase, now: Now) -> Option<Stretch> {
    p.skip("during|in|within|throughout|through");
    if let Some(from) = p.read(|p| {
        p.eat("after|from|starting at|starting from")
            .then_some(())?;
        let from = moment(p, now.seen.marks)?;
        p.skip("on|onwards|onward");
        p.over(from)
    }) {
        return Some(Stretch::Between(from, Moment::BeforeEnd(Millis(0))));
    }
    // "It" and "this" are what is hidden, and no time.
    p.read(|p| {
        let is_it = p.begins("it|this|that")
            && !p.begins("this part|that part|this section|this bit|this piece");
        if is_it {
            return None;
        }
        // "For five seconds" is a part as it is, and "for the whole video" only without the first word.
        let marks = now.seen.marks;
        p.read(|p| stretch(p, marks)).or_else(|| {
            p.eat("for").then_some(())?;
            stretch(p, marks)
        })
    })
}

/// What the editor understands behind "hide". A mark is nothing that a video has.
fn thing(p: Phrase) -> Option<At> {
    let said = p.said();
    if said.is_empty() || p.end - p.at > LONGEST_NAME {
        return None;
    }
    let orders = editor::understand(&format!("hide {said}"), &editor::Seen::default());
    let editor::Said::Orders(orders) = orders else {
        return None;
    };
    match &orders[..] {
        [
            editor::Order::Put {
                tool: Tool::Hide,
                at,
                ..
            },
        ] if is_in_a_video(at) => Some(at.clone()),
        _ => None,
    }
}

fn is_in_a_video(at: &At) -> bool {
    match at {
        At::Each(all) => all.iter().all(is_in_a_video),
        At::Beyond(at, _) => is_in_a_video(at),
        At::Everything | At::Private | At::Named(_) | At::Spot(_) => true,
        _ => false,
    }
}

/// "Show it again", "remove the second black box", "take all boxes away".
fn show_again(mut p: Phrase, now: Now) -> Option<Vec<Order>> {
    const BOX: &str = "black box|box|black area|hidden area|area|black bar|bar|cover|black part|black thing|black boxes|boxes|\
        hidden part|hidden place|black place|black square|square|black rectangle|rectangle|hidden areas|areas|covers|bars|blur";
    if p.eat("show everything again|hide nothing|dont hide anything|show all again|unhide everything|stop hiding everything|\
        stop hiding anything|uncover everything")
    {
        return p.over(all_of_them(now));
    }
    if p.eat("unhide it|unhide that|unhide|uncover it|uncover|stop hiding it|stop hiding that|stop hiding|show it again|\
        show that again|show this again|dont hide it|do not hide it|show what is hidden|show what i hid")
    {
        return p.over(vec![Order::ShowAgain(None)]);
    }
    p.eat("remove|delete|take away|take off|get rid of|take|unhide|show")
        .then_some(())?;
    if p.eat("all|all the|all of the|every") {
        p.eat(BOX).then_some(())?;
        p.skip("away|off|again");
        return p.over(all_of_them(now));
    }
    p.skip("the");
    let place = p.read(nth);
    p.skip("last");
    p.eat(BOX).then_some(())?;
    let place = match place {
        Some(place) => Some(place),
        None => p.read(|p| {
            p.skip("number");
            let found = number(p).filter(|it| *it >= 1.0 && it.fract() == 0.0)?;
            Some(found as usize)
        }),
    };
    p.skip("away|off|again|from the video");
    p.over(vec![Order::ShowAgain(place)])
}

/// At least one, so that the cutter can say that nothing is hidden.
fn all_of_them(now: Now) -> Vec<Order> {
    vec![Order::ShowAgain(None); now.seen.hidden.max(1)]
}
