//! Numbers, and how much of something: "8", "one and a half", "a little wider", "much less room".

use super::phrase::Phrase;
use super::words::Mark;
use crate::answer::{one_number, only_number};
use crate::editor::Amount;

/// What people call more and less of one thing.
pub(super) struct Measure {
    /// "Width", with a number behind it, or with "more" before it.
    pub noun: &'static str,
    /// "Wider".
    pub more: &'static str,
    /// "Wide", with a number before it, or alone.
    pub much: &'static str,
    /// "Narrower".
    pub less: &'static str,
    /// "Narrow".
    pub little: &'static str,
}

/// Nobody has a picture or a width as large as this. A number that was heard wrong can be.
const LARGEST: f32 = 100_000.0;
const MORE: &str = "more|further|farther";
const UNITS: &str = "points|point|pixels|pixel|percent|per cent|degrees";

/// How many steps "a little" and "much" are.
pub(super) fn steps(p: &mut Phrase) -> Option<f32> {
    let known = p.one_of(&[
        (
            "a little bit|a little|a bit|a tiny bit|a tiny little bit|a tad|a touch|slightly|somewhat|bit|little bit|little",
            0.5,
        ),
        (
            "much much|much|a lot|lots|way|far|a good deal|a great deal|considerably|a whole lot",
            2.0,
        ),
        ("one step|a step|some|even|still", 1.0),
    ]);
    known.or_else(|| {
        p.read(|p| {
            let steps = number(p)?;
            (p.eat("steps|step") && steps > 0.0).then_some(steps)
        })
    })
}

/// As digits or spoken, also with a part of one: "1.5", "one point five", "two and a half".
pub(super) fn number(p: &mut Phrase) -> Option<f32> {
    p.read(|p| {
        let is_less = p.eat("minus|negative");
        if !is_less {
            p.skip("plus");
        }
        let whole = written(p).or_else(|| spoken(p))?;
        let all = whole + part(p);
        (all.is_finite() && all.abs() <= LARGEST).then_some(if is_less { -all } else { all })
    })
}

fn written(p: &mut Phrase) -> Option<f32> {
    let plain = p.plain();
    let is_one = plain.starts_with(|c: char| c.is_ascii_digit() || "-+.".contains(c));
    let found = plain.parse().ok().filter(|_| is_one)?;
    p.at += 1;
    Some(found)
}

fn spoken(p: &mut Phrase) -> Option<f32> {
    const LONGEST: usize = 9;
    let rest = p.rest();
    let is_known = |word: &str| {
        one_number(word).is_some() || ["hundred", "thousand", "and", "a"].contains(&word)
    };
    let mut length = 0;
    for word in rest.iter().take(LONGEST) {
        // Digits of other languages are numbers, too.
        if !is_known(&word.plain) && !word.plain.chars().all(char::is_numeric) {
            break;
        }
        length += 1;
        if word.mark != Mark::Nothing {
            break;
        }
    }
    let plain: Vec<_> = rest[..length]
        .iter()
        .map(|word| word.plain.as_str())
        .collect();
    let (length, found) = (1..=length)
        .rev()
        .find_map(|length| Some((length, with_thousands(&plain[..length])?)))?;
    p.at += length;
    Some(found as f32)
}

/// "One thousand two hundred" and "twelve hundred".
fn with_thousands(words: &[&str]) -> Option<u32> {
    let below = |words: &[&str]| match words {
        ["a"] => Some(1),
        ["a", "hundred"] => Some(100),
        [many, "hundred"] => one_number(many)?.checked_mul(100),
        words => only_number(words),
    };
    let Some(at) = words.iter().position(|word| *word == "thousand") else {
        return (words != ["a"]).then(|| below(words)).flatten();
    };
    let rest = match &words[at + 1..] {
        ["and", rest @ ..] => rest,
        rest => rest,
    };
    let rest = if rest.is_empty() { 0 } else { below(rest)? };
    below(&words[..at])?.checked_mul(1000)?.checked_add(rest)
}

/// What is behind the point, or "and a half".
fn part(p: &mut Phrase) -> f32 {
    if p.eat("and a half|and half") {
        return 0.5;
    }
    let digits = p.read(|p| {
        let mut part = String::from("0.");
        if !p.eat("point") {
            return None;
        }
        while let Some(digit) = one_number(p.plain()).filter(|it| *it < 10) {
            part.push_str(&digit.to_string());
            p.at += 1;
        }
        part.parse().ok()
    });
    digits.filter(|it| *it > 0.0).unwrap_or(0.0)
}

/// A whole number from 1, such as that of a mark or how many pixels.
pub(super) fn count(p: &mut Phrase) -> Option<u32> {
    p.read(|p| {
        let found = number(p)?;
        (found >= 1.0 && found.fract() == 0.0).then_some(found as u32)
    })
}

/// "Two times", "twice", "double" and "half", as so many times of what it is.
pub(super) fn times(p: &mut Phrase) -> Option<f32> {
    let known = [
        ("twice|double|two times", 2.0),
        ("three times|triple|thrice", 3.0),
        ("half", 0.5),
        ("a quarter|one quarter", 0.25),
        ("a third|one third", 1.0 / 3.0),
    ];
    p.one_of(&known).or_else(|| {
        p.read(|p| {
            let found = number(p)?;
            (p.eat("times") && found > 0.0).then_some(found)
        })
    })
}

/// With "percent" behind it.
pub(super) fn percent(p: &mut Phrase) -> Option<f32> {
    p.read(|p| {
        let found = number(p)?;
        p.eat("percent|per cent").then_some(found)
    })
}

/// How much of this is meant. "Wider", "a little less room", "width 8", "8 points wide" and "very wide" all say it.
pub(super) fn measured(p: &mut Phrase, it: &Measure) -> Option<Amount> {
    p.read(|p| exactly(p, it))
        .map(Amount::To)
        .or_else(|| p.read(|p| compared(p, it)).map(Amount::Steps))
}

fn exactly(p: &mut Phrase, it: &Measure) -> Option<f32> {
    if p.eat(it.noun) {
        p.skip("to|of|at|is|by");
        let found = number(p)?;
        p.skip(UNITS);
        return Some(found);
    }
    let found = match p.eat("half") {
        // "Half transparent" is so in the middle between nothing and all.
        true if it.noun.contains("see through") => 50.0,
        true => return None,
        false => number(p)?,
    };
    p.skip(UNITS);
    p.skip("of");
    (p.eat(it.much) || p.eat(it.noun)).then_some(found)
}

fn compared(p: &mut Phrase, it: &Measure) -> Option<f32> {
    if let Some(steps) = p.read(|p| {
        let steps = if p.eat("very|extremely|super|so") {
            2.0
        } else {
            1.0
        };
        let way = p.one_of(&[(it.much, 1.0), (it.little, -1.0)])?;
        Some(steps * way)
    }) {
        return Some(steps);
    }
    if let Some(way) = p.read(|p| {
        let way = match times(p)? {
            more if more > 1.0 => more,
            less => -1.0 / less,
        };
        (p.eat("as") && p.eat(it.much)).then_some(way)
    }) {
        return Some(way);
    }
    let many = steps(p);
    // "A bit see-through".
    if let Some(many) = many
        && let Some(way) = p.one_of(&[(it.much, 1.0), (it.little, -1.0)])
    {
        return Some(many * way);
    }
    let way = p.one_of(&[(it.more, 1.0), (it.less, -1.0)]).or_else(|| {
        p.read(|p| {
            let way = match () {
                () if p.eat(MORE) || p.eat("higher|stronger") => 1.0,
                () if p.eat("less|lower|weaker") => -1.0,
                () => return None,
            };
            (p.eat(it.noun) || p.eat(it.much)).then_some(way)
        })
    })?;
    // "Wider by a lot" and "a bit wider" say the same.
    let many = many.or_else(|| {
        p.read(|p| {
            p.skip("by");
            steps(p)
        })
    });
    Some(many.unwrap_or(1.0) * way)
}

/// First, second and so on.
pub(super) fn nth(p: &mut Phrase) -> Option<usize> {
    const NAMES: [&str; 12] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth", "eleventh", "twelfth",
    ];
    let plain = p.plain();
    let named = NAMES.iter().position(|name| *name == plain);
    let written = || {
        let endings = ["st", "nd", "rd", "th"].iter();
        let mut digits = endings.filter_map(|ending| plain.strip_suffix(ending));
        digits.next()?.parse().ok().filter(|it| *it > 0)
    };
    let found = named.map(|place| place + 1).or_else(written)?;
    p.at += 1;
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::super::phrase::Sentence;
    use super::*;
    use crate::editor::Seen;

    fn read<T>(text: &str, read: impl Fn(&mut Phrase) -> Option<T>) -> Option<T> {
        let seen = Seen::default();
        let sentence = Sentence::new(text, &seen);
        let mut p = sentence.all(sentence.now());
        let it = read(&mut p)?;
        p.is_empty().then_some(it)
    }

    #[test]
    fn numbers_as_people_say_them() {
        for (text, expected) in [
            ("8", 8.0),
            ("1.5", 1.5),
            ("-10", -10.0),
            ("minus ten", -10.0),
            ("plus 20", 20.0),
            ("twenty five", 25.0),
            ("one point five", 1.5),
            ("two and a half", 2.5),
            ("a hundred", 100.0),
            ("eight hundred", 800.0),
            ("twelve hundred", 1200.0),
            ("one hundred and twenty", 120.0),
            ("nineteen hundred", 1900.0),
            ("one thousand two hundred", 1200.0),
            ("1,920", 1920.0),
            ("\u{96e}", 8.0),
        ] {
            assert_eq!(read(text, number), Some(expected), "{text}");
        }
        for text in [
            "",
            "a",
            "and",
            "to",
            "for",
            "half",
            "nan",
            "99999999999",
            "1e30",
        ] {
            assert_eq!(read(text, number), None, "{text}");
        }
    }

    #[test]
    fn how_much_it_is() {
        let width = Measure {
            noun: "width",
            more: "wider",
            much: "wide",
            less: "narrower",
            little: "narrow",
        };
        for (text, expected) in [
            ("width 8", Amount::To(8.0)),
            ("width to 8 points", Amount::To(8.0)),
            ("8 pixels wide", Amount::To(8.0)),
            ("wider", Amount::Steps(1.0)),
            ("a little wider", Amount::Steps(0.5)),
            ("wider by a lot", Amount::Steps(2.0)),
            ("much narrower", Amount::Steps(-2.0)),
            ("three steps wider", Amount::Steps(3.0)),
            ("more width", Amount::Steps(1.0)),
            ("a bit less width", Amount::Steps(-0.5)),
            ("wide", Amount::Steps(1.0)),
            ("very narrow", Amount::Steps(-2.0)),
            ("twice as wide", Amount::Steps(2.0)),
            ("half as wide", Amount::Steps(-2.0)),
        ] {
            let found = read(text, |p| measured(p, &width));
            assert_eq!(found, Some(expected), "{text}");
        }
        for text in ["", "a little", "width", "8", "8 points", "half wide"] {
            assert_eq!(read(text, |p| measured(p, &width)), None, "{text}");
        }
    }

    #[test]
    fn the_second_and_the_2nd_are_the_same() {
        for (text, expected) in [("second", 2), ("2nd", 2), ("tenth", 10), ("21st", 21)] {
            assert_eq!(read(text, nth), Some(expected), "{text}");
        }
        assert_eq!(read("0th", nth), None);
        assert_eq!(read("north", nth), None);
    }
}
