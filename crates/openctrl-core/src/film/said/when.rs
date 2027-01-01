//! Times and parts of a video, as people say them and as a model for speech writes them: "1:20", "one twenty", "1 minute 20",
//! "80 seconds", "half a minute", "the second marker", "the last ten seconds".

use crate::editor::said::amount::{nth, number};
use crate::editor::said::phrase::Phrase;
use crate::editor::said::words::{Mark, Word};
use crate::film::{Millis, Moment, Stretch};
use std::ops::Range;

/// A time as on a clock is one word, and this stands in front of its thousandths of a second. No person says it.
pub(super) const CLOCK: char = '\u{231a}';
/// Between two times each of them says "to".
const DASHES: [&str; 3] = ["-", "\u{2013}", "\u{2014}"];
/// "A few seconds".
const A_FEW: f32 = 5.0;
/// A recording is not longer, so a larger number was heard wrong.
const MOST: u64 = 24 * 60 * 60 * 1_000;

/// The same words, but "1:20", "1:02:03", "12s" and "0:12-0:18" are times.
pub(super) fn with_clocks(text: &str, words: Vec<Word>) -> Vec<Word> {
    let mut all: Vec<Word> = Vec::new();
    let mut words = words.into_iter().peekable();
    let pieces = pieces(text);
    for (at, piece) in pieces.iter().enumerate() {
        while let Some(before) = words.next_if(|it| it.place.start < piece.start) {
            all.push(before);
        }
        let next = pieces.get(at + 1);
        let is_between = all.last().is_some_and(|it| it.plain.starts_with(CLOCK))
            && next.is_some_and(|it| !clocks(text, it).is_empty());
        if is_between && DASHES.contains(&&text[piece.clone()]) {
            all.push(Word {
                plain: "to".into(),
                place: piece.clone(),
                mark: Mark::Nothing,
            });
            continue;
        }
        let clocks = clocks(text, piece);
        let mut mark = Mark::Nothing;
        let mut inside = Vec::new();
        while let Some(word) = words.next_if(|it| it.place.start < piece.end) {
            mark = mark.max(word.mark);
            inside.push(word);
        }
        // What stands in quotes is a name, and so is a word that goes on behind this piece.
        let is_time = inside
            .iter()
            .all(|it| !it.is_quoted() && it.place.end <= piece.end);
        if clocks.is_empty() || inside.is_empty() || !is_time {
            all.extend(inside);
            continue;
        }
        all.extend(clocks);
        if let Some(last) = all.last_mut() {
            last.mark = mark;
        }
    }
    all.extend(words);
    all
}

/// Everything between two spaces.
fn pieces(text: &str) -> Vec<Range<usize>> {
    let mut all = Vec::new();
    let mut at = 0;
    for piece in text.split(char::is_whitespace) {
        if !piece.is_empty() {
            all.push(at..at + piece.len());
        }
        let end = at + piece.len();
        at = end + text[end..].chars().next().map_or(0, char::len_utf8);
    }
    all
}

/// One time, or "to" between two of them. Nothing if it is anything else.
fn clocks(text: &str, piece: &Range<usize>) -> Vec<Word> {
    let is_around = |c: char| !c.is_alphanumeric();
    let whole = &text[piece.clone()];
    let trimmed = whole.trim_start_matches(is_around);
    let start = piece.start + (whole.len() - trimmed.len());
    let trimmed = trimmed.trim_end_matches(is_around);
    let word = |plain: String, place: Range<usize>| Word {
        plain,
        place,
        mark: Mark::Nothing,
    };
    let clock = |text: &str, start: usize| {
        let millis = clock(text)?;
        Some(word(format!("{CLOCK}{millis}"), start..start + text.len()))
    };
    if let Some(one) = clock(trimmed, start) {
        return vec![one];
    }
    let both = DASHES.iter().find_map(|sign| {
        let (from, to) = trimmed.split_once(sign)?;
        let middle = start + from.len();
        let behind = middle + sign.len();
        let (from, to) = (clock(from, start)?, clock(to, behind)?);
        Some(vec![from, word("to".into(), middle..behind), to])
    });
    both.unwrap_or_default()
}

/// "1:20", "1:02:03.5", "0:12,5", and with the units behind the numbers: "80s", "1m20s", "2min".
fn clock(text: &str) -> Option<u64> {
    let digits = |text: &str| -> Option<u64> {
        let is_short = (1..=4).contains(&text.len()) && text.bytes().all(|it| it.is_ascii_digit());
        is_short.then(|| text.parse().ok())?
    };
    if text.contains(':') {
        let (whole, part) = text.split_once(['.', ',']).unwrap_or((text, ""));
        let mut millis = 0;
        for (place, number) in whole.split(':').enumerate() {
            let is_right = place == 0 || number.len() == 2 && digits(number)? < 60;
            if !is_right || place > 2 {
                return None;
            }
            millis = millis * 60 + digits(number)? * 1_000;
        }
        let thousandths = match part {
            "" => 0,
            part if part.len() <= 3 => digits(part)? * 10_u64.pow(3 - part.len() as u32),
            _ => return None,
        };
        return Some(millis + thousandths).filter(|it| *it <= MOST);
    }
    let lower = text.to_ascii_lowercase();
    let mut rest = lower.as_str();
    let mut millis = 0;
    for (units, length) in [
        (["hours", "hrs", "hr", "h"], 3_600_000.0),
        (["mins", "min", "minutes", "m"], 60_000.0),
        (["secs", "sec", "seconds", "s"], 1_000.0),
    ] {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.');
        let (many, behind) = rest.split_at(end.unwrap_or(rest.len()));
        let mut behind = units.iter().filter_map(|unit| behind.strip_prefix(unit));
        // "20 m" of "20 mb" is no time, so nothing but a number may follow.
        let next = behind.find(|it| it.is_empty() || it.starts_with(|c: char| c.is_ascii_digit()));
        if let Some(next) = next {
            millis += (many.parse::<f64>().ok()? * length).round() as u64;
            rest = next;
        }
    }
    (rest.is_empty() && lower.len() > 1 && millis <= MOST).then_some(millis)
}

/// A length of time, or a place as the timeline shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Time {
    pub millis: Millis,
    /// Only a number was said, so it takes its unit from the other end: "from one to two minutes", "from 1:20 to 35".
    bare: Option<f32>,
    /// Nothing but whole minutes, such as "two minutes".
    is_minutes: bool,
}

/// Any time. With or without a unit, because "go to 30" is certain in a video.
pub(super) fn time(p: &mut Phrase) -> Option<Time> {
    let of = |millis: u64| {
        (millis <= MOST).then_some(Time {
            millis: Millis(millis),
            bare: None,
            is_minutes: false,
        })
    };
    p.read(|p| {
        let plain = p.plain().strip_prefix(CLOCK)?;
        let millis = plain.parse().ok()?;
        p.at += 1;
        of(millis)
    })
    .or_else(|| p.read(part_of_a_unit).and_then(of))
    .or_else(|| p.read(with_units))
    .or_else(|| p.read(named_first).and_then(of))
    .or_else(|| p.read(without_unit))
}

const HOUR: u32 = 3_600_000;
const MINUTE: u32 = 60_000;
const SECOND: u32 = 1_000;

/// How many thousandths of a second it has.
fn unit(p: &mut Phrase) -> Option<u32> {
    p.one_of(&[
        ("hours|hour", HOUR),
        ("minutes|minute|mins|min|minuets", MINUTE),
        ("seconds|second|secs|sec|s", SECOND),
    ])
}

fn in_millis(many: f32, unit: u32) -> u64 {
    // In two steps, because a large number of thousandths is not exact in so few digits.
    (f64::from(many) * f64::from(unit)).round() as u64
}

/// "Half a minute", "a quarter of an hour", "three quarters of a minute".
fn part_of_a_unit(p: &mut Phrase) -> Option<u64> {
    let part = p.one_of(&[
        ("half a|half of a|a half|half an|half", 0.5),
        (
            "a quarter of a|a quarter of an|a quarter|quarter of a|one quarter of a",
            0.25,
        ),
        ("three quarters of a|three quarters of an", 0.75),
    ])?;
    let unit = unit(p)?;
    Some(in_millis(part, unit))
}

/// "One hour two minutes and three seconds", "a minute and a half", "1 minute 20".
fn with_units(p: &mut Phrase) -> Option<Time> {
    let mut millis = 0;
    let mut smallest = None;
    loop {
        let next = p.read(|p| {
            if smallest.is_some() {
                p.skip_and();
            }
            let many = how_many(p)?;
            match unit(p) {
                Some(unit) if smallest.is_none_or(|it| unit < it) => {
                    let half = if p.eat("and a half|and half") {
                        0.5
                    } else {
                        0.0
                    };
                    Some((in_millis(many, unit) + in_millis(half, unit), unit))
                }
                // "1 minute 20", and not "one minute 20 percent".
                None if smallest == Some(MINUTE)
                    && many < 60.0
                    && !p.begins("percent|times|per cent|steps") =>
                {
                    Some((in_millis(many, SECOND), SECOND))
                }
                _ => None,
            }
        });
        let Some((more, unit)) = next else {
            break;
        };
        millis += more;
        smallest = Some(unit);
        if unit == SECOND {
            return (millis <= MOST).then_some(Time {
                millis: Millis(millis),
                bare: None,
                is_minutes: false,
            });
        }
    }
    smallest?;
    (millis <= MOST).then_some(Time {
        millis: Millis(millis),
        bare: None,
        is_minutes: smallest == Some(MINUTE) && millis % u64::from(MINUTE) == 0,
    })
}

fn how_many(p: &mut Phrase) -> Option<f32> {
    let some = p.one_of(&[
        ("a couple of|a couple|couple of", 2.0),
        ("a few|few|some|several", A_FEW),
    ]);
    some.or_else(|| p.read(number))
        .or_else(|| p.eat("a|an").then_some(1.0))
        .filter(|it| *it >= 0.0)
}

/// "Second thirty" and "minute two", as some people read a clock.
fn named_first(p: &mut Phrase) -> Option<u64> {
    let unit = p.one_of(&[("second", SECOND), ("minute", MINUTE)])?;
    if unit == MINUTE
        && let Some((minutes, seconds)) = p.read(spoken_clock)
    {
        return Some(u64::from(minutes * MINUTE + seconds * SECOND));
    }
    let many = number(p).filter(|it| *it >= 0.0)?;
    Some(in_millis(many, unit))
}

/// "12", "one twenty", "120", "1.20", "one oh five".
fn without_unit(p: &mut Phrase) -> Option<Time> {
    let clock = |minutes: u32, seconds: u32| Time {
        millis: Millis(u64::from(minutes * 60 + seconds) * 1_000),
        bare: None,
        is_minutes: false,
    };
    let plain = p.plain();
    let is_written = plain.bytes().all(|it| it.is_ascii_digit() || it == b'.');
    if is_written && let Some((minutes, seconds)) = written_clock(plain) {
        p.at += 1;
        return Some(clock(minutes, seconds));
    }
    if let Some((minutes, seconds)) = p.read(spoken_clock) {
        return Some(clock(minutes, seconds));
    }
    let first = p.read(number).filter(|it| *it >= 0.0)?;
    // Three digits that are no clock: nobody knows what was meant by 190.
    let is_odd = is_written && first >= 100.0 && first % 100.0 != 0.0;
    (!is_odd && first < 3_600.0).then_some(Time {
        millis: Millis(in_millis(first, SECOND)),
        bare: Some(first),
        is_minutes: false,
    })
}

/// "One twenty" and "twenty five thirty". The minutes have one or two words, because all of them together are also a number.
fn spoken_clock(p: &mut Phrase) -> Option<(u32, u32)> {
    [2, 1].into_iter().find_map(|words| {
        p.read(|p| {
            let mut first = p.until((p.at + words).min(p.end));
            let minutes = number(&mut first).filter(|it| it.fract() == 0.0)?;
            let is_right = first.is_empty() && (0.0..60.0).contains(&minutes);
            if !is_right || first.mark_before() != Mark::Nothing {
                return None;
            }
            p.at = first.at;
            Some((minutes as u32, two_digits(p)?))
        })
    })
}

/// How a model for speech writes "one twenty" and "twelve thirty": 120, 1.20 and 1230.
fn written_clock(plain: &str) -> Option<(u32, u32)> {
    let (minutes, seconds) = match plain.split_once('.') {
        Some(both) => both,
        None if plain.len() >= 3 && !plain.ends_with("00") => plain.split_at(plain.len() - 2),
        None => return None,
    };
    let is_clock = seconds.len() == 2 && (1..=2).contains(&minutes.len());
    let (minutes, seconds): (u32, u32) = (minutes.parse().ok()?, seconds.parse().ok()?);
    (is_clock && seconds < 60).then_some((minutes, seconds))
}

/// The seconds of a clock: "twenty", "45", "05", "oh five".
fn two_digits(p: &mut Phrase) -> Option<u32> {
    let is_below_ten = p.eat("oh|o|zero") || p.plain().len() == 2 && p.plain().starts_with('0');
    let found = number(p).filter(|it| it.fract() == 0.0 && *it >= 0.0)? as u32;
    let fits = if is_below_ten { 0..10 } else { 10..60 };
    fits.contains(&found).then_some(found)
}

/// How many places were marked. "The last marker" needs it.
pub(super) type Marks = usize;

pub(super) const MARK: &str = "mark|marker|marks|markers|marked place|marking|bookmark|place i marked|place that i marked|spot i marked";

/// One that they marked while it recorded, from 1.
fn mark(p: &mut Phrase, marks: Marks) -> Option<Moment> {
    p.skip("the|my");
    let near = p.read(|p| {
        let near = p.one_of(&[
            ("next|following", Moment::NextMark),
            ("previous", Moment::MarkBefore),
        ])?;
        p.eat(MARK).then_some(near)
    });
    if near.is_some() {
        return near;
    }
    if p.eat("last") {
        return p.eat(MARK).then_some(Moment::Mark(marks.max(1)));
    }
    if let Some(place) = p.read(|p| {
        let place = nth(p)?;
        p.eat(MARK).then_some(place)
    }) {
        return Some(Moment::Mark(place));
    }
    if !p.eat(MARK) {
        return None;
    }
    p.skip("number");
    match p.read(number) {
        Some(place) if place >= 1.0 && place.fract() == 0.0 => Some(Moment::Mark(place as usize)),
        Some(_) => None,
        // "The marker" is clear only if there is one.
        None => (marks <= 1).then_some(Moment::Mark(1)),
    }
}

const HERE: &str = "here|this|that|right here|now|right now|this moment|this point|this place|this spot|this position|the current position|\
    the current place|the current moment|where i am|where i am now|where we are|where it is now|this one here|that point|\
    that moment|there";
const START: &str = "the start|the beginning|the very beginning|the very start|start|beginning|the front|the first picture|\
    the begin|the start of the video|the beginning of the video|zero";
const END: &str = "the end|the very end|end|the last picture|the end of the video|the finish";

/// One place, and how it was said if it was a time.
#[derive(Clone, Copy)]
struct Place {
    moment: Moment,
    time: Option<Time>,
}

impl Place {
    fn of(moment: Moment) -> Place {
        Place { moment, time: None }
    }
}

/// "Here", "0:12", "the second marker", "five seconds before the end".
pub(super) fn moment(p: &mut Phrase, marks: Marks) -> Option<Moment> {
    p.read(|p| place(p, marks)).map(|it| it.moment)
}

fn place(p: &mut Phrase, marks: Marks) -> Option<Place> {
    p.skip("exactly at|exactly|at about|at around|about|around|at");
    if let Some(moment) = p.read(|p| mark(p, marks)) {
        return Some(Place::of(moment));
    }
    if let Some(place) = p.read(a_time) {
        return Some(place);
    }
    let fixed = [
        (HERE, Moment::Here),
        (START, Moment::AfterStart(Millis(0))),
        (END, Moment::BeforeEnd(Millis(0))),
    ];
    p.one_of(&fixed).map(Place::of)
}

fn a_time(p: &mut Phrase) -> Option<Place> {
    let has_article = p.eat("the");
    let time = time(p)?;
    // "The thirty second mark".
    let is_named = p.eat("mark|point|position");
    if has_article && !is_named {
        return None;
    }
    let length = time.millis;
    let steps = i64::try_from(length.0).ok()?;
    let moment = match () {
        () if is_named => Moment::At(length),
        () if p.eat("before the end|from the end|before it ends|before the very end|before the end of the video") => {
            Moment::BeforeEnd(length)
        }
        () if p.eat("after the start|after the beginning|from the start|from the beginning|after it starts|after it begins|\
            into the video|into it|in")
            && !p.begins("the|this") =>
        {
            Moment::AfterStart(length)
        }
        () if p.eat("from here|after here|after this|later|from now|further|ahead|further on|from here on") => {
            Moment::By(steps)
        }
        () if p.eat("before here|before this|earlier|ago|back|before now") => Moment::By(-steps),
        // "Five seconds after the second marker": nobody here knows where that is.
        () if p.begins("before|after") => return None,
        () => Moment::At(length),
    };
    Some(Place {
        moment,
        time: (moment == Moment::At(length)).then_some(time),
    })
}

const TO: &str =
    "to|till|until|up to|up until|through|and|on to|til|all the way to|all the way up to";

/// From where to where. Both ends can be anything that [`moment`] knows.
pub(super) fn stretch(p: &mut Phrase, marks: Marks) -> Option<Stretch> {
    const READERS: [fn(&mut Phrase, Marks) -> Option<Stretch>; 8] = [
        both_marks,
        between,
        onward,
        up_to,
        at_one_end,
        near_a_place,
        for_a_while,
        named,
    ];
    READERS.iter().find_map(|read| p.read(|p| read(p, marks)))
}

fn between(p: &mut Phrase, marks: Marks) -> Option<Stretch> {
    let has_all = p.eat(ALL);
    let is_certain = p.eat("from|between|starting at|starting from|beginning at|in between");
    if has_all && !is_certain {
        return None;
    }
    p.skip("about");
    let from = place(p, marks)?;
    // "To" is often heard as the number.
    let goes_on = p.eat(TO) || is_certain && p.eat("two|2|too");
    if !goes_on {
        return None;
    }
    let to = place(p, marks)?;
    let (from, to) = with_one_unit(from, to);
    Some(Stretch::Between(from, to))
}

/// "From one to two minutes" begins at one minute, and "from 1:20 to 35" ends at 1:35.
fn with_one_unit(from: Place, to: Place) -> (Moment, Moment) {
    let (Some(first), Some(second)) = (from.time, to.time) else {
        return (from.moment, to.moment);
    };
    if let Some(many) = first.bare
        && second.is_minutes
    {
        let from = Moment::At(Millis(in_millis(many, MINUTE)));
        return (from, to.moment);
    }
    let minutes = first.millis.0 / u64::from(MINUTE) * u64::from(MINUTE);
    let later = Millis(minutes + second.millis.0);
    if second.bare.is_some_and(|it| it < 60.0) && minutes > 0 && later > first.millis {
        return (from.moment, Moment::At(later));
    }
    (from.moment, to.moment)
}

const ALL: &str = "everything|all|all of it|the part|the rest|whatever comes|what comes|whatever is|what is|everything that comes|\
    everything that is|the whole part|the video|all that comes|anything";

/// "Everything after 1:20", "from here on", "the rest".
fn onward(p: &mut Phrase, marks: Marks) -> Option<Stretch> {
    let end = Moment::BeforeEnd(Millis(0));
    if p.eat("the rest|the remaining part|the remainder|all the rest|the rest of it|the rest of the video") && p.is_over() {
        return Some(Stretch::Between(Moment::Here, end));
    }
    let has_all = p.eat(ALL);
    let word = p.one_of(&[
        ("after|behind|past|following|later than", true),
        ("from|starting at|starting from", false),
    ])?;
    let from = place(p, marks)?.moment;
    let goes_on = p.eat("on|onward|onwards|to the end|till the end|until the end|up to the end|and after|on to the end|on until the end");
    (word || has_all || goes_on).then_some(Stretch::Between(from, end))
}

/// "Everything before 0:12", "the beginning up to here", "until the first marker".
fn up_to(p: &mut Phrase, marks: Marks) -> Option<Stretch> {
    p.skip(ALL);
    p.skip("from the start|from the beginning");
    p.eat("before|up to|until|till|up until|til|ahead of")
        .then_some(())?;
    let to = place(p, marks)?.moment;
    Some(Stretch::Between(Moment::AfterStart(Millis(0)), to))
}

/// "The first five seconds", "the last minute", "the next ten seconds".
fn at_one_end(p: &mut Phrase, _marks: Marks) -> Option<Stretch> {
    #[derive(Clone, Copy)]
    enum End {
        First,
        Last,
        Next,
        Before,
    }
    p.skip("the|these|those|my");
    let end = p.one_of(&[
        ("first|very first|opening|initial", End::First),
        ("last|final|very last|closing", End::Last),
        ("next|following|coming", End::Next),
        ("previous|past", End::Before),
    ])?;
    let length = length(p)?;
    let steps = i64::try_from(length.0).ok()?;
    let (start, stop) = (Moment::AfterStart(Millis(0)), Moment::BeforeEnd(Millis(0)));
    Some(match end {
        End::First => Stretch::Between(start, Moment::AfterStart(length)),
        End::Last => Stretch::Between(Moment::BeforeEnd(length), stop),
        End::Next => Stretch::Between(Moment::Here, Moment::By(steps)),
        End::Before => Stretch::Between(Moment::By(-steps), Moment::Here),
    })
}

/// How long something is. "The first second" is one.
pub(super) fn length(p: &mut Phrase) -> Option<Millis> {
    let alone = p.read(|p| {
        let unit = unit(p)?;
        // "Second thirty" is a place.
        p.read(number).is_none().then(|| Millis(unit.into()))
    });
    alone.or_else(|| {
        let time = p.read(time)?;
        Some(time.millis).filter(|it| it.0 > 0)
    })
}

/// "Five seconds after 0:20", "the ten seconds before here".
fn near_a_place(p: &mut Phrase, marks: Marks) -> Option<Stretch> {
    p.skip("the");
    let length = length(p)?;
    let is_after = p.one_of(&[("after|from|starting at|behind", true), ("before", false)])?;
    let at = place(p, marks)?.moment;
    match is_after {
        true => Some(Stretch::Between(at, further(at, length)?)),
        false => Some(Stretch::Between(earlier(at, length)?, at)),
    }
}

/// "For five seconds", "at 0:12 for five seconds", "for five seconds from 0:12".
fn for_a_while(p: &mut Phrase, marks: Marks) -> Option<Stretch> {
    if p.eat("for") {
        p.skip("the next");
        let length = length(p)?;
        let from = p.read(|p| {
            p.eat("from|starting at|starting from|at|after|beginning at")
                .then_some(())?;
            place(p, marks)
        });
        let from = from.map_or(Moment::Here, |it| it.moment);
        return Some(Stretch::Between(from, further(from, length)?));
    }
    p.skip("from|starting at");
    let from = place(p, marks)?.moment;
    p.eat("for").then_some(())?;
    Some(Stretch::Between(from, further(from, length(p)?)?))
}

/// So much after a place. Nobody here knows where a marker is, so there is nothing after one.
fn further(at: Moment, by: Millis) -> Option<Moment> {
    Some(match at {
        Moment::Here => Moment::By(i64::try_from(by.0).ok()?),
        Moment::At(time) => Moment::At(Millis(time.0 + by.0)),
        Moment::AfterStart(time) => Moment::AfterStart(Millis(time.0 + by.0)),
        Moment::BeforeEnd(time) => Moment::BeforeEnd(Millis(time.0.saturating_sub(by.0))),
        Moment::By(steps) => Moment::By(steps + i64::try_from(by.0).ok()?),
        Moment::Mark(_) | Moment::NextMark | Moment::MarkBefore => return None,
    })
}

fn earlier(at: Moment, by: Millis) -> Option<Moment> {
    Some(match at {
        Moment::Here => Moment::By(-i64::try_from(by.0).ok()?),
        Moment::At(time) => Moment::At(Millis(time.0.saturating_sub(by.0))),
        Moment::AfterStart(time) => Moment::AfterStart(Millis(time.0.saturating_sub(by.0))),
        Moment::BeforeEnd(time) => Moment::BeforeEnd(Millis(time.0 + by.0)),
        Moment::By(steps) => Moment::By(steps - i64::try_from(by.0).ok()?),
        Moment::Mark(_) | Moment::NextMark | Moment::MarkBefore => return None,
    })
}

/// "Between the two markers", "from marker 1 to 2", "from the first to the second marker".
fn both_marks(p: &mut Phrase, marks: Marks) -> Option<Stretch> {
    p.skip(ALL);
    if let Some((one, other)) = p.read(|p| {
        p.eat("from|between").then_some(())?;
        p.skip("the|my");
        let one = nth(p)?;
        p.eat("to|and|until|till|two").then_some(())?;
        p.skip("the|my");
        let other = nth(p)?;
        p.eat(MARK).then_some((one, other))
    }) {
        return Some(Stretch::Between(Moment::Mark(one), Moment::Mark(other)));
    }
    let both = Stretch::Between(Moment::Mark(1), Moment::Mark(2));
    if p.eat("between") {
        p.skip("the|my|both");
        if p.eat("first two markers|first two marks") {
            return Some(both);
        }
        p.skip("two");
        let is_named = p.eat("markers|marks|marked places");
        if let Some((one, other)) = p.read(two_numbers) {
            return is_named.then_some(Stretch::Between(one, other));
        }
        return (is_named && marks == 2).then_some(both);
    }
    p.eat("from").then_some(())?;
    p.skip("the");
    p.eat("marker|mark|markers|marks").then_some(())?;
    let (one, other) = two_numbers(p)?;
    Some(Stretch::Between(one, other))
}

fn two_numbers(p: &mut Phrase) -> Option<(Moment, Moment)> {
    let one = |p: &mut Phrase| {
        p.skip("number");
        let found = number(p).filter(|it| *it >= 1.0 && it.fract() == 0.0)?;
        Some(Moment::Mark(found as usize))
    };
    let first = one(p)?;
    p.eat("to|and|till|until|two").then_some(())?;
    Some((first, one(p)?))
}

/// What is chosen in the timeline, or all of it.
fn named(p: &mut Phrase, _marks: Marks) -> Option<Stretch> {
    const CHOSEN: &str = "the chosen part|the selected part|the selection|the chosen piece|this part|that part|this piece|\
        that piece|the marked part|it|this|that|what i chose|what i have chosen|what i selected|what is chosen|what is selected|\
        the part i chose|the part|this section|that section|this bit|that bit|the piece";
    const EVERYTHING: &str = "the whole time|all the time|always|the whole video|the entire video|the entire time|everything|\
        all of it|the whole recording|the video|the complete video|the full video|it all|from the start to the end|\
        from the beginning to the end|from start to end|from beginning to end";
    p.one_of(&[(CHOSEN, Stretch::Chosen), (EVERYTHING, Stretch::Everything)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Seen;
    use crate::editor::said::phrase::Sentence;
    use crate::editor::said::words::words;

    fn read<T>(text: &str, read: impl Fn(&mut Phrase) -> Option<T>) -> Option<T> {
        let seen = Seen::default();
        let sentence = Sentence::new(text, &seen);
        let sentence = Sentence::of(with_clocks(text, words(text)), &sentence);
        let mut p = sentence.all(sentence.now());
        let it = read(&mut p)?;
        p.is_empty().then_some(it)
    }

    #[test]
    fn a_time_as_people_say_it_and_as_it_is_written() {
        // "One eight" is a row of digits, and that is one number everywhere.
        for (seconds, all) in [
            (12.0, "0:12|00:12|0:12.|12|twelve|12 seconds|12s|second 12"),
            (
                80.0,
                "1:20|1.20|120|1 20|one twenty|1 minute 20|1 minute 20 seconds|one minute twenty|\
                 one minute and twenty seconds|80 seconds|eighty seconds|1m20s|1 min 20 sec|minute 1 20|\
                 a minute twenty|eighty|80|minute one twenty",
            ),
            (
                30.0,
                "half a minute|a half minute|30 secs|thirty|second thirty|0:30",
            ),
            (
                90.0,
                "a minute and a half|one and a half minutes|1.5 minutes|one minute thirty|1:30|90|\
                 one thirty",
            ),
            (
                65.0,
                "one oh five|1:05|1 05|105|one minute five|1 minute and 5 seconds",
            ),
            (15.0, "a quarter of a minute|fifteen seconds|0:15"),
            (45.0, "three quarters of a minute|forty five|45 seconds"),
            (
                750.0,
                "twelve thirty|12:30|1230|twelve minutes thirty|twelve and a half minutes",
            ),
            (85.0, "one twenty five|1:25|125"),
            (120.0, "two minutes|2 minutes|2min|minute two|2:00"),
            (60.0, "a minute|one minute|1 minute"),
            (100.0, "one hundred seconds|a hundred|100"),
            (3_723.0, "1:02:03|one hour two minutes three seconds|1h2m3s"),
            (1_800.0, "half an hour|30 minutes"),
            (
                12.5,
                "0:12.5|12.5 seconds|twelve point five seconds|twelve and a half seconds|12.5s",
            ),
            (1.0, "a second|one second"),
            (5.0, "a few seconds|five"),
            (18.0, "one eight"),
            (0.0, "0:00|zero seconds"),
        ] {
            for text in all.split('|') {
                let found = read(text, time).map(|it| it.millis.0 as f64 / 1_000.0);
                assert_eq!(found, Some(seconds), "{text}");
            }
        }
    }

    #[test]
    fn what_is_no_time_stays_out() {
        for text in [
            "",
            "a",
            "190",
            "the",
            "1:2",
            "1:75",
            "20mb",
            "one percent",
            "3x",
            "-5",
            "99999",
        ] {
            assert_eq!(read(text, time), None, "{text}");
        }
    }

    #[test]
    fn a_place_can_be_said_in_many_ways() {
        let second = Millis::of_seconds;
        for (text, expected) in [
            ("here", Moment::Here),
            ("this moment", Moment::Here),
            ("0:12", Moment::At(second(12))),
            ("the 30 second mark", Moment::At(second(30))),
            ("the two minute mark", Moment::At(second(120))),
            ("the start", Moment::AfterStart(Millis(0))),
            ("the end", Moment::BeforeEnd(Millis(0))),
            ("five seconds before the end", Moment::BeforeEnd(second(5))),
            (
                "ten seconds after the start",
                Moment::AfterStart(second(10)),
            ),
            ("five seconds later", Moment::By(5_000)),
            ("five seconds back", Moment::By(-5_000)),
            ("the second marker", Moment::Mark(2)),
            ("the 2nd mark", Moment::Mark(2)),
            ("marker two", Moment::Mark(2)),
            ("mark number 3", Moment::Mark(3)),
            ("the last marker", Moment::Mark(4)),
        ] {
            assert_eq!(read(text, |p| moment(p, 4)), Some(expected), "{text}");
        }
        assert_eq!(read("the marker", |p| moment(p, 1)), Some(Moment::Mark(1)));
        for text in [
            "the marker",
            "the",
            "five seconds after the second marker",
            "the 30",
            "mark 0",
        ] {
            assert_eq!(read(text, |p| moment(p, 4)), None, "{text}");
        }
    }

    #[test]
    fn a_part_can_be_said_in_many_ways() {
        let at = |seconds: u64| Moment::At(Millis::of_seconds(seconds));
        let (start, end) = (Moment::AfterStart(Millis(0)), Moment::BeforeEnd(Millis(0)));
        let both = Stretch::Between;
        for (text, expected) in [
            ("from 0:12 to 0:18", both(at(12), at(18))),
            (
                "from twelve seconds to eighteen seconds",
                both(at(12), at(18)),
            ),
            ("between twelve and eighteen seconds", both(at(12), at(18))),
            ("12 to 18", both(at(12), at(18))),
            ("0:12-0:18", both(at(12), at(18))),
            ("0:12 \u{2013} 0:18", both(at(12), at(18))),
            ("from 12 2 18", both(at(12), at(18))),
            ("from one to two minutes", both(at(60), at(120))),
            ("from one twenty to thirty five", both(at(80), at(95))),
            ("from 1:20 to 10", both(at(80), at(10))),
            ("from here to the end", both(Moment::Here, end)),
            (
                "from here to the second marker",
                both(Moment::Here, Moment::Mark(2)),
            ),
            ("from marker 1 to 2", both(Moment::Mark(1), Moment::Mark(2))),
            (
                "between the two markers",
                both(Moment::Mark(1), Moment::Mark(2)),
            ),
            ("everything after one minute twenty", both(at(80), end)),
            ("from here on", both(Moment::Here, end)),
            ("the rest", both(Moment::Here, end)),
            ("everything before 0:12", both(start, at(12))),
            ("everything up to here", both(start, Moment::Here)),
            (
                "the first five seconds",
                both(start, Moment::AfterStart(Millis(5_000))),
            ),
            (
                "the last minute",
                both(Moment::BeforeEnd(Millis(60_000)), end),
            ),
            (
                "the next ten seconds",
                both(Moment::Here, Moment::By(10_000)),
            ),
            ("five seconds after 0:20", both(at(20), at(25))),
            (
                "the ten seconds before here",
                both(Moment::By(-10_000), Moment::Here),
            ),
            ("at 0:12 for five seconds", both(at(12), at(17))),
            ("for five seconds from 0:12", both(at(12), at(17))),
            ("for five seconds", both(Moment::Here, Moment::By(5_000))),
            ("this part", Stretch::Chosen),
            ("the whole video", Stretch::Everything),
        ] {
            assert_eq!(read(text, |p| stretch(p, 2)), Some(expected), "{text}");
        }
        for text in [
            "",
            "from here",
            "0:12",
            "to 0:18",
            "from the door to the window",
            "the ten seconds after the first marker",
        ] {
            assert_eq!(read(text, |p| stretch(p, 2)), None, "{text}");
        }
    }

    #[test]
    fn what_is_written_around_a_time_stays() {
        let text = "Save \u{201c}scene 1:20\u{201d}, then (0:12), 16:9 and 1:20pm";
        let all = with_clocks(text, words(text));
        let clocks: Vec<_> = all
            .iter()
            .filter(|it| it.plain.starts_with(CLOCK))
            .collect();
        let places: Vec<_> = clocks.iter().map(|it| &text[it.place.clone()]).collect();
        assert_eq!(places, ["0:12"]);
        assert_eq!(clocks[0].mark, Mark::Comma);
        for odd in [
            "",
            ":",
            "::",
            "1:",
            ":20",
            "1:20:",
            "\u{2013}",
            "9999:59",
            "h",
            "1h1h",
            "\u{231a}5",
        ] {
            let _ = with_clocks(odd, words(odd));
        }
    }
}
