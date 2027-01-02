//! Playing, going to a place, and how close the timeline is. None of it changes the video.

use super::reading::{Now, Reader};
use super::when::{CLOCK, MARK, length, moment, stretch};
use crate::editor::said::amount::{number, percent};
use crate::editor::said::phrase::Phrase;
use crate::editor::said::wider::closer;
use crate::film::{Millis, Moment, Order, Speed, Stretch};

/// "Back" without saying how far.
const A_LITTLE: i64 = 5_000;
const START: Moment = Moment::AfterStart(Millis(0));
const IT: &str = "it|this|that|the video|the recording|the film";

pub(super) fn read(p: Phrase, now: Now) -> Option<Vec<Order>> {
    const READERS: [Reader; 7] = [play, pause, speed, one_picture, further, go_to, zoom];
    READERS.iter().find_map(|read| read(p, now))
}

/// "Play", "play from the second marker", "listen to the last ten seconds".
fn play(mut p: Phrase, now: Now) -> Option<Vec<Order>> {
    if p.eat("continue|go on|resume|keep playing|carry on|keep going") {
        p.skip("playing|with it");
        return p.over(vec![Order::Play]);
    }
    if p.eat("listen first|play it first|listen before") {
        return p.over(vec![Order::Listen(Stretch::Chosen)]);
    }
    let is_play = p.eat("play|start playing|run|watch|show me|let me see|let me hear|let me watch|listen to|listen|replay|hear");
    if !is_play {
        return None;
    }
    let is_plain = p.sentence.words[p.at - 1].plain.starts_with("play");
    if let Some(place) = p.read(|p| {
        p.skip(IT);
        if p.eat("again|once more|from the top|all over again") {
            return p.over(START);
        }
        p.eat("from|starting at|starting from|at").then_some(())?;
        let place = moment(p, now.seen.marks)?;
        p.skip("on|again|onwards");
        p.over(place)
    }) {
        return Some(match place {
            Moment::Here => vec![Order::Play],
            place => vec![Order::GoTo(place), Order::Play],
        });
    }
    let is_it = p.begins(IT) && p.from(p.at + 1).is_over();
    if let Some(part) = p.read(|p| {
        let part = stretch(p, now.seen.marks)?;
        p.skip("again|first|once more");
        p.over(part)
    }) {
        return match part {
            Stretch::Everything => Some(vec![Order::GoTo(START), Order::Play]),
            Stretch::Chosen if is_it && !now.seen.is_chosen => is_plain.then(|| vec![Order::Play]),
            part => Some(vec![Order::Listen(part)]),
        };
    }
    p.skip(IT);
    is_plain.then(|| p.over(vec![Order::Play]))?
}

fn pause(mut p: Phrase, _now: Now) -> Option<Vec<Order>> {
    p.eat("pause|stop|wait|halt|hold on|hold it|stop playing|freeze")
        .then_some(())?;
    p.skip(IT);
    p.skip("here|there|right here|right there|a moment|a second|for a moment|playing");
    p.over(vec![Order::Pause])
}

/// "Faster", "at double speed", "play it 1.5 times as fast". Only for watching.
fn speed(mut p: Phrase, _now: Now) -> Option<Vec<Order>> {
    p.skip("play|make|play it|play the video|go|set|run|show it");
    p.skip(IT);
    p.skip("at|with|to|the|a bit|a little|much|in|on");
    let order = |speed: Speed| vec![Order::Speed(speed)];
    if let Some(speed) = p.one_of(&[
        (
            "faster|quicker|speed up|speed it up|more speed|speed the video up",
            Speed::Faster,
        ),
        (
            "slower|slow down|slow it down|less speed|slow the video down",
            Speed::Slower,
        ),
        (
            "normal speed|usual speed|regular speed|original speed|normal|normally|usual",
            Speed::Times(1.0),
        ),
        (
            "double speed|twice as fast|twice the speed|double the speed",
            Speed::Times(2.0),
        ),
        (
            "half speed|half the speed|half as fast|slow motion",
            Speed::Times(0.5),
        ),
    ]) {
        p.skip("please|again");
        return p.over(order(speed));
    }
    let has_word = p.eat("speed|speed to|speed at|the speed to|playback speed to|the speed at");
    let found = percent(&mut p)
        .map(|it| it / 100.0)
        .or_else(|| number(&mut p))?;
    let is_times = p.eat("times the speed|times speed|times as fast|times faster|times|speed|x");
    let is_named = has_word || is_times && p.sentence.words[p.at - 1].plain != "times";
    // "Three times" can be how often something is to be done. Too fast is understood as well, and then the cutter says why not.
    (is_named && found > 0.0).then(|| p.over(order(Speed::Times(found))))?
}

/// "One picture back", "back one frame", "the next frame".
fn one_picture(mut p: Phrase, _now: Now) -> Option<Vec<Order>> {
    const PICTURE: &str = "one picture|one frame|one image|a picture|a frame|a single frame";
    p.skip("go|jump|move|step|to|the");
    let way = |p: &mut Phrase| {
        p.one_of(&[
            ("back|backward|backwards", true),
            ("forward|forwards|ahead|further|on", false),
        ])
    };
    let is_back = p
        .one_of(&[("next frame", false), ("previous frame|frame before", true)])
        .or_else(|| {
            p.read(|p| {
                p.eat(PICTURE).then_some(())?;
                way(p)
            })
        })
        .or_else(|| {
            p.read(|p| {
                let is_back = way(p)?;
                p.skip("by");
                p.eat(PICTURE).then_some(is_back)
            })
        })?;
    let one = Moment::ONE_PICTURE;
    let step = Moment::By(if is_back { -one } else { one });
    p.over(vec![Order::GoTo(step)])
}

/// "Back five seconds", "a little further", "rewind".
fn further(mut p: Phrase, _now: Now) -> Option<Vec<Order>> {
    let has_verb = p.eat("go|jump|skip|move|scroll");
    p.skip("a little|a bit");
    let before = p.read(|p| {
        p.skip("by");
        length(p)
    });
    let is_back = p.one_of(&[
        ("back|backward|backwards|rewind|to the left|earlier", true),
        ("forward|forwards|ahead|further|on|fast forward|to the right|later|farther|wind forward", false),
    ]);
    let is_back = match (is_back, before) {
        (Some(is_back), _) => is_back,
        // "Skip ten seconds".
        (None, Some(_)) if has_verb => false,
        _ => return None,
    };
    if !has_verb && before.is_none() && p.sentence.words[p.at - 1].plain == "on" {
        return None;
    }
    p.skip("by|for");
    let after = match before {
        Some(_) => None,
        None => p.read(length),
    };
    p.skip("a little|a bit|a little bit|a little more|a bit more|some more|more");
    let steps = before
        .or(after)
        .map_or(Some(A_LITTLE), |it| i64::try_from(it.0).ok())?;
    let steps = if is_back { -steps } else { steps };
    p.over(vec![Order::GoTo(Moment::By(steps))])
}

/// "Go to 0:30", "to the second marker", "back to the start".
fn go_to(mut p: Phrase, now: Now) -> Option<Vec<Order>> {
    // Only "0:30", or only "the second marker".
    if p.is_alone && (p.plain().starts_with(CLOCK) || p.contains(MARK)) {
        let mut only = p;
        let place = moment(&mut only, now.seen.marks);
        if let Some(place) = place.filter(|_| only.is_over()) {
            return Some(vec![Order::GoTo(place)]);
        }
    }
    p.eat("go to|jump to|skip to|move to|show|show me|take me to|go back to|jump back to|back to|scroll to|to|go forward to|\
        rewind to|fast forward to|find|go|jump|continue at|set it to|move the cursor to|rewind|put it at|go straight to")
        .then_some(())?;
    let is_bare = p.sentence.words[p.at - 1].plain == "rewind";
    if is_bare && p.is_over() {
        return Some(vec![Order::GoTo(START)]);
    }
    let place = moment(&mut p, now.seen.marks)?;
    (place != Moment::Here).then(|| p.over(vec![Order::GoTo(place)]))?
}

/// "Zoom in", "zoom out a little", "show the whole timeline".
fn zoom(mut p: Phrase, _now: Now) -> Option<Vec<Order>> {
    const ALL: &str = "show all of it|show the whole timeline|show me the whole timeline|show all of the timeline|\
        zoom out completely|zoom out all the way|zoom to fit|fit the timeline";
    if p.eat(ALL) {
        return p.over(vec![Order::Zoom(None)]);
    }
    let steps = match p.eat("closer|go closer|come closer") {
        true => 1.0,
        false => {
            p.eat("zoom the timeline|zoom").then_some(())?;
            closer(&mut p)?
        }
    };
    p.skip("on the timeline|in the timeline");
    p.over(vec![Order::Zoom(Some(steps))])
}
