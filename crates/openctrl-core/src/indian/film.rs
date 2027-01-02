//! What people say in Hindi and Tamil to record the screen and to cut the video: the most common sentences, in their own letters and
//! in Latin ones, as the same sentences in English. The verb stands at the end there, and "from" and "to" behind the time.

mod choosing;
mod verbs;
mod words;

use super::{AT_THE_END, DO, does, is_turned_by_na, without_endings, without_marks};
use crate::film::During;
pub(crate) use choosing::while_choosing;
use verbs::{
    AGAIN, BEGIN, HAVING_ENDED, OPENS, RECORD, RECORDING, VERBS, WAYS, WHILE_RECORDING, ZOOM,
};
use words::{NUMBERS, WORDS, Words};

/// People and services write the dot under a letter in several ways, or leave it out.
fn plain(word: &str) -> String {
    let word = without_marks(word).to_lowercase();
    let letters = word.chars().filter(|c| *c != '\u{93c}');
    let letters = letters.map(|c| match c {
        '\u{958}'..='\u{95a}' => ['क', 'ख', 'ग'][c as usize - 0x958],
        '\u{95b}' => 'ज',
        '\u{95c}' => 'ड',
        '\u{95d}' => 'ढ',
        '\u{95e}' => 'फ',
        '\u{901}' => '\u{902}',
        c => c,
    });
    letters.collect()
}

fn is(of: &[&str], word: &str) -> bool {
    of.iter().any(|it| plain(it) == word)
}

fn known(of: Words, word: &str) -> Option<&'static str> {
    of.iter()
        .find(|(_, words)| is(words, word))
        .map(|(english, _)| *english)
}

/// What is meant while it records, in words without signs.
pub(crate) fn during(words: &[String]) -> Option<During> {
    let mut words: Vec<String> = words.iter().map(|it| plain(it)).collect();
    if is_turned_by_na(&words) {
        return None;
    }
    while words.len() > 1
        && words
            .last()
            .is_some_and(|it| does(it) || is(DO, it) || is(AT_THE_END, it))
    {
        words.pop();
    }
    words.retain(|it| it != "को" && it != "ko");
    let all = words.join(" ");
    let is_it = |known: &&str| {
        let known: Vec<String> = known.split(' ').map(plain).collect();
        known.join(" ") == all
    };
    let found = WHILE_RECORDING
        .iter()
        .find(|(_, known)| known.iter().any(is_it));
    found.map(|(what, _)| *what)
}

/// "ரெக்கார்டிங்கை நிறுத்தி சேமி", "रिकॉर्डिंग बंद करके सेव करो": one word says that the first thing is done before the second. What comes
/// before it is given back as an order.
pub(crate) fn having_ended(text: &str) -> Option<(String, &str)> {
    let mut words = text.split_whitespace();
    let word = words.find(|word| HAVING_ENDED.iter().any(|(all, _)| is(all, &plain(word))))?;
    let at = text.find(word)?;
    let (_, order) = HAVING_ENDED.iter().find(|(all, _)| is(all, &plain(word)))?;
    let then = text[at + word.len()..].trim_start();
    Some((format!("{}{order}", &text[..at]), then))
}

/// Also with an ending: "ரெக்கார்டிங்கை".
pub(crate) fn names_the_recording(words: &[String]) -> bool {
    let is_it = |word: &String| {
        let word = plain(word);
        let mut known = RECORD.iter().chain(RECORDING);
        known.any(|it| word.starts_with(&plain(it)))
    };
    words.iter().any(is_it)
}

/// The words of a sentence, each in one spelling.
fn words(text: &str) -> Vec<String> {
    let text = without_endings(&text.replace('-', " "));
    let all: Vec<String> = text
        .split_whitespace()
        .map(plain)
        .filter(|it| !it.is_empty())
        .collect();
    let all = all.into_iter().flat_map(|word| {
        // "From" is the end of a word in Tamil: "நொடியிலிருந்து".
        let before = word.strip_suffix("லிருந்து").filter(|it| !it.is_empty());
        match before {
            Some(before) => {
                let before = before.trim_end_matches(['ி', 'ய']);
                let before = if before.starts_with("நொட") {
                    "நொடி"
                } else {
                    before
                };
                vec![before.to_string(), "லிருந்து".into()]
            }
            None => vec![word],
        }
    });
    all.collect()
}

/// The same words in English. A name that is not known here stays as it is, and then nobody understands the sentence.
fn in_order(words: &[String]) -> Vec<String> {
    let english = |(at, word): (usize, &String)| {
        let next = words.get(at + 1).and_then(|it| known(WORDS, it));
        // "एक" is "a", but it is a number in "एक मिनट".
        let counts = matches!(next, Some("seconds" | "minutes"));
        let number = known(NUMBERS, word);
        let name = known(WORDS, word);
        let found = if counts {
            number.or(name)
        } else {
            name.or(number)
        };
        found.unwrap_or(word).to_string()
    };
    let all = words.iter().enumerate().map(english);
    let mut named: Vec<String> = Vec::new();
    for word in all.filter(|it| !it.is_empty()) {
        if word == "sound" && named.last().is_some_and(|it| it == "my") {
            named.pop();
            named.push("voice".into());
        } else {
            named.push(word);
        }
    }
    named
}

/// In Tamil "with" is the end of the word: "குரலோடு" becomes "குரலோடு உடன்". Only for what can be recorded, because the same ending also
/// says whose something is.
fn with_apart(words: &[String]) -> Vec<String> {
    const WITH: [&str; 5] = ["ோட", "ோடு", "ுடன்", "odu", "oda"];
    let apart = words.iter().flat_map(|word| {
        let is_source = matches!(known(WORDS, word), Some("sound" | "camera"));
        let ends_so = is_source && WITH.iter().any(|end| word.ends_with(end));
        [Some(word.clone()), ends_so.then(|| "உடன்".into())]
    });
    apart.flatten().collect()
}

/// "Record this window with my voice" for "इस window को मेरी आवाज़ के साथ record करो".
pub(crate) fn start_in_english(text: &str) -> Option<String> {
    let all = words(text);
    (!is_turned_by_na(&all)).then_some(())?;
    let is_verb = |it: &String| !does(it) && !is(AT_THE_END, it);
    let end = all.iter().rposition(is_verb)?;
    let does_it = end + 1 < all.len();
    let before = match &all[..=end] {
        // "Recording शुरू करो", and "ரெக்கார்டிங் ஆரம்பி".
        [before @ .., recording, begin] if is(RECORDING, recording) && is(BEGIN, begin) => before,
        [before @ .., record] if is(RECORD, record) && (does_it || record != "record") => before,
        _ => return None,
    };
    let names = in_order(&with_apart(before));
    let (wait, mut names) = match &as_words(&names)[..] {
        [count, unit @ ("seconds" | "minutes"), rest @ ..] => {
            let is_after = |it: &&&str| matches!(**it, "after" | "from");
            let behind = rest.iter().take_while(is_after).count();
            (format!(" in {count} {unit}"), rest[behind..].to_vec())
        }
        names => (String::new(), names.to_vec()),
    };
    if names.contains(&"only") {
        names.retain(|it| *it != "only");
        let is_sound = names.iter().all(is_source);
        return is_sound.then(|| format!("record only {}{wait}", names.join(" ")));
    }
    let with = with_sources(&mut names)?;
    let thing = match names.is_empty() {
        true => "start recording".into(),
        false => format!("record {}", names.join(" ")),
    };
    Some(format!("{thing}{with}{wait}"))
}

fn is_source(name: &&str) -> bool {
    [
        "voice", "sound", "computer", "camera", "pointer", "and", "my",
    ]
    .contains(name)
}

/// Takes "मेरी आवाज़ के साथ" and "बिना camera के" out of the names, as " with voice" and " without camera".
fn with_sources(names: &mut Vec<&str>) -> Option<String> {
    let mut all = String::new();
    while let Some(at) = names.iter().position(|it| ["with", "without"].contains(it)) {
        let word = names.remove(at);
        let before = names[..at]
            .iter()
            .rev()
            .take_while(|it| is_source(it))
            .count();
        let sources = match before {
            0 => {
                let behind = names[at..].iter().take_while(|it| is_source(it)).count();
                at..at + behind
            }
            before => at - before..at,
        };
        if sources.is_empty() {
            return None;
        }
        let sources: Vec<&str> = names.drain(sources).collect();
        all.push_str(&format!(" {word} {}", sources.join(" ")));
    }
    Some(all)
}

/// An order for cutting, in English. Nothing if anything in it is not known here.
pub(crate) fn in_english(text: &str) -> Option<String> {
    let all = words(text);
    (!is_turned_by_na(&all)).then_some(())?;
    let end = all
        .iter()
        .rposition(|it| !(does(it) && known(VERBS, it).is_none()) && !is(AT_THE_END, it))?;
    let all = &all[..=end];
    if let [zoom, way] = all
        && is(ZOOM, zoom)
    {
        return known(WAYS, way).map(|way| format!("zoom {way}"));
    }
    let (last, before) = all.split_last()?;
    let is_bringing = all.iter().any(|it| is(AGAIN, it)) && known(VERBS, last) == Some("bring");
    if is_bringing {
        let is_verb = |it: &&String| known(VERBS, it) != Some("bring") && !is(AGAIN, it);
        let rest: Vec<String> = all.iter().filter(is_verb).cloned().collect();
        return bring_back(&as_words(&in_order(&rest)));
    }
    let verb = known(VERBS, last);
    let names = in_order(match verb {
        Some(_) => before,
        None => all,
    });
    let names = as_words(&names);
    match verb {
        // "5 second peeche" and "camera chhota" need no verb.
        None | Some("go") => go(&names, verb.is_some()).or_else(|| look(&names)),
        Some("cut") => cut(&names),
        Some("hide") => hide(before),
        Some(verb @ ("louder" | "quieter" | "off" | "on")) => {
            track(&names, verb).or_else(|| thing(&names, verb))
        }
        Some(verb @ ("smaller" | "bigger")) => {
            (names == ["camera"]).then(|| format!("the camera {verb}"))
        }
        Some("put" | "make") => look(&names).or_else(|| save(&names, true)),
        Some("save") => save(&names, false),
        Some(verb @ ("play" | "pause" | "copy")) => is_it(&names).then(|| verb.to_string()),
        Some("undo") => is_it(&names).then(|| "undo".into()),
        _ => None,
    }
}

/// Whether the video that openctrl has just spoken of is to be opened or cut: "इसे एडिट करो", "வீடியோவை வெட்டு".
pub(crate) fn is_to_open(text: &str) -> bool {
    let all = words(text);
    let is_verb = |it: &String| !does(it) && !is(AT_THE_END, it);
    let Some((verb, before)) = all
        .iter()
        .rposition(is_verb)
        .and_then(|end| all[..=end].split_last())
    else {
        return false;
    };
    let is_it =
        |it: &String| is(RECORDING, it) || matches!(known(WORDS, it), Some("this" | "video" | ""));
    is(OPENS, verb) && !before.is_empty() && before.iter().all(is_it)
}

/// "इसे", "இதை" or "वीडियो" is one of the words.
pub(crate) fn names_it(text: &str) -> bool {
    let is_it = |it: &String| matches!(known(WORDS, it), Some("this" | "video"));
    words(text).iter().any(is_it)
}

fn as_words(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

fn is_it(names: &[&str]) -> bool {
    matches!(names, [] | ["this"] | ["video"] | ["this", "video"])
}

/// "12 seconds", "0:12", "here". Everything else is no time.
fn time(names: &[&str]) -> Option<String> {
    let is_number = |it: &str| it.starts_with(|c: char| c.is_ascii_digit());
    let is_time = match names {
        ["here" | "start" | "end"] => true,
        ["half a", "minutes" | "seconds"] => true,
        [] => false,
        names => {
            names
                .iter()
                .all(|it| is_number(it) || matches!(*it, "seconds" | "minutes"))
                && is_number(names[0])
        }
    };
    let words = names.iter().map(|it| match *it {
        "start" => "the start",
        "end" => "the end",
        it => it,
    });
    is_time.then(|| words.collect::<Vec<_>>().join(" "))
}

/// From where to where.
fn part(names: &[&str]) -> Option<String> {
    let names = names.strip_suffix(&["all"]).unwrap_or(names);
    if let Some(to) = names.strip_suffix(&["to"]) {
        if let Some(from) = to.iter().position(|it| *it == "from") {
            return Some(format!(
                "from {} to {}",
                time(&to[..from])?,
                time(&to[from + 1..])?
            ));
        }
        return Some(format!("everything up to {}", time(to)?));
    }
    match names {
        [before @ .., "from", "before"] | [before @ .., "before"] => {
            Some(format!("everything before {}", time(before)?))
        }
        [before @ .., "from", "after"] | [before @ .., "after"] => {
            Some(format!("everything after {}", time(before)?))
        }
        ["last", length @ ..] => Some(format!("the last {}", time(length)?)),
        // The same word says "before" and "the first" in Hindi.
        ["first" | "before", length @ ..] => Some(format!("the first {}", time(length)?)),
        ["this"] | ["this", "area"] | [] => Some("this part".into()),
        _ => None,
    }
}

fn cut(names: &[&str]) -> Option<String> {
    match names {
        ["start" | "first"] => Some("cut off the start".into()),
        ["end" | "last"] => Some("cut off the end".into()),
        ["my", "commands"] | ["commands"] => Some("cut out my commands".into()),
        ["camera"] => Some("without the camera".into()),
        ["pointer"] => Some("without the pointer".into()),
        names => track(names, "off").or_else(|| Some(format!("cut out {}", part(names)?))),
    }
}

fn bring_back(names: &[&str]) -> Option<String> {
    Some(match names {
        [] | ["this"] => "bring it back".into(),
        ["all"] => "bring everything back".into(),
        ["my", "commands"] | ["commands"] => "bring my commands back".into(),
        ["start"] => "bring the start back".into(),
        ["end"] => "bring the end back".into(),
        ["camera"] => "bring the camera back".into(),
        ["pointer"] => "bring the pointer back".into(),
        ["number", which] => format!("bring back number {which}"),
        names => format!("bring back {}", part(names)?),
    })
}

/// Of one sound. "आवाज़ बंद करो" alone is for the loudspeaker.
fn track(names: &[&str], verb: &str) -> Option<String> {
    let track = match names {
        ["voice"] => "my voice",
        ["computer"] | ["computer", "sound"] => "the computer",
        ["video", "sound"] => "the sound of the video",
        _ => return None,
    };
    Some(match verb {
        "off" => format!("mute {track}"),
        "on" => format!("unmute {track}"),
        verb => format!("{track} {verb}"),
    })
}

fn thing(names: &[&str], verb: &str) -> Option<String> {
    let thing = match names {
        ["camera"] => "camera",
        ["pointer"] => "pointer",
        _ => return None,
    };
    match verb {
        "off" => Some(format!("without the {thing}")),
        "on" => Some(format!("with the {thing}")),
        _ => None,
    }
}

/// "Camera chhota", "camera neeche baayen", "meri awaaz tez".
fn look(names: &[&str]) -> Option<String> {
    let (last, before) = names.split_last()?;
    if let way @ ("louder" | "quieter") = *last {
        return track(before, way);
    }
    let looks = names.strip_prefix(&["camera"])?;
    Some(match looks {
        ["small"] => "the camera smaller".into(),
        ["big"] => "the camera bigger".into(),
        ["round"] => "the camera round".into(),
        looks => format!("the camera in the {} corner", corner(looks)?),
    })
}

fn corner(names: &[&str]) -> Option<String> {
    let names = names.strip_suffix(&["corner"]).unwrap_or(names);
    match names {
        [side @ ("left" | "right"), edge @ ("top" | "bottom")]
        | [edge @ ("top" | "bottom"), side @ ("left" | "right")] => Some(format!("{edge} {side}")),
        _ => None,
    }
}

/// "0:30 par jao", "5 second peeche", "ek frame aage".
fn go(names: &[&str], has_verb: bool) -> Option<String> {
    if let ["a", "picture", way] = names {
        let way = match *way {
            "back" => "back",
            "forward" | "before" => "further",
            _ => return None,
        };
        return Some(format!("one picture {way}"));
    }
    // "Before" and "to the front" are one word in Tamil.
    if let [length @ .., way @ ("back" | "forward" | "before")] = names {
        let way = if *way == "back" { "back" } else { "forward" };
        return match length {
            [] => Some(way.into()),
            length => Some(format!("{way} {}", time(length)?)),
        };
    }
    if let [way @ ("back" | "forward"), length @ ..] = names {
        return Some(format!("{way} {}", time(length)?));
    }
    has_verb.then(|| Some(format!("go to {}", time(names)?)))?
}

/// "Isko GIF banao", "GIF mein save karo", "save karo".
fn save(names: &[&str], needs_a_format: bool) -> Option<String> {
    let names = names.strip_prefix(&["this"]).unwrap_or(names);
    let names = names.strip_prefix(&["video"]).unwrap_or(names);
    match names {
        ["gif"] | ["a", "gif"] => Some("save it as a gif".into()),
        ["picture"] | ["here", "picture"] | ["a", "picture"] => {
            Some("this moment as a picture".into())
        }
        [] if !needs_a_format => Some("save it".into()),
        _ => None,
    }
}

/// What is hidden keeps its name as it was said. A time before it says when.
fn hide(words: &[String]) -> Option<String> {
    let names = in_order(words);
    let names = as_words(&names);
    let (during, names) = match names.iter().position(|it| *it == "to") {
        Some(at) => (format!(" {}", part(&names[..=at])?), &names[at + 1..]),
        None => (String::new(), &names[..]),
    };
    if let Some(corner) = corner(names) {
        return Some(format!("hide the {corner} corner{during}"));
    }
    let plain: Vec<&str> = words.iter().map(String::as_str).collect();
    let name = match super::pictures::is_private(&plain) {
        true => "everything private".into(),
        false
            if names.is_empty()
                || names
                    .iter()
                    .any(|it| matches!(*it, "this" | "from" | "after" | "before")) =>
        {
            return None;
        }
        false => format!("the {}", names.join(" ")),
    };
    Some(format!("hide {name}{during}"))
}
