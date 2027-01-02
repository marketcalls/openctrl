//! Everyday orders in Indian languages, in their own letters, in Latin ones and mixed: "आवाज़ ज़रा कम कर दो", "konjam keezha scroll pannu",
//! "video ko full screen karo".
//!
//! Each word gets one plain word of our own from `words.rs`, and [`ORDERS`] says which rows of those are an order. The verb comes
//! last there, as in all of these languages. One word that is not in the lists, and the AI gets the sentence: a "not", a name, or
//! anything else that nobody thought of.

pub(crate) mod words;

#[cfg(test)]
mod tests;

use super::orders::NOT;
use super::{
    AT_THE_END, CLOSE, CLOSED, DO, DOING, ENGLISH_CLOSE, ENGLISH_OPEN, ENOUGH, GO, LEADS, OPEN,
    POLITE, SCREENSHOT, STOP, TAKE, THIS, asks_whether, ends_with_please, is, without_do,
    without_endings, without_marks,
};
use crate::action::{Dial, Direction, Position};
use crate::command::Meaning;
use crate::everyday::{Said, Why, dial, fits, found, keys, plays, scroll, usual, window};
use crate::local::{Local, Playing};
use crate::privacy::digit;
use crate::touch::Wanted;
use std::collections::HashMap;
use std::slice;
use std::sync::LazyLock;
use words::{AT, DEEDS, MANNERS, NOTHING, OF, REASONS, Row, THINGS};

/// `a|b` is one of the two, and `[a|b]` can be missing. The words are those of `words.rs`.
const ORDERS: &[Said] = &[
    (
        dial(Dial::Louder),
        &[
            "[this] [song|video] [of] sound raise",
            "[this] [song|video] [of] sound more|loud do|put",
            "raise sound",
            "more|loud do sound",
        ],
    ),
    (
        dial(Dial::Quieter),
        &[
            "[this] [song|video] [of] sound lower",
            "[this] [song|video] [of] sound less|soft do|put",
            "lower sound",
            "less|soft do sound",
        ],
    ),
    (
        dial(Dial::SoundOff),
        &[
            "[song|video] [of] sound [full] mute do",
            "[song|video] [of] sound [full] closed|close|off do",
            "mute do [sound]",
        ],
    ),
    (
        dial(Dial::SoundOn),
        &[
            "[song|video] [of] sound [return] unmute|on do",
            "mute off|closed do",
            "unmute do [sound]",
        ],
    ),
    (
        dial(Dial::Volume(100)),
        &["sound full do|put|keep|raise", "full sound do|put|keep"],
    ),
    (
        dial(Dial::Brighter),
        &[
            "[screen] [of] brightness raise",
            "[screen] [of] brightness more do|put",
            "screen [of] light raise",
            "screen [of] light more do|put",
            "raise brightness",
        ],
    ),
    (
        dial(Dial::Darker),
        &[
            "[screen] [of] brightness lower",
            "[screen] [of] brightness less|soft do|put",
            "screen [of] light lower",
            "screen [of] light less|soft do|put",
            "lower brightness",
            "less do brightness",
        ],
    ),
    (
        dial(Dial::Brightness(100)),
        &[
            "[screen] [of] brightness full do|put|keep|raise",
            "full brightness do|put|keep",
        ],
    ),
    (
        dial(Dial::DarkMode),
        &["[return] dark mode [at] [on] [return] do|put|go|come|use"],
    ),
    (
        dial(Dial::LightMode),
        &[
            "[return] light mode [at] [on] [return] do|put|go|come|use",
            "dark mode off|closed do",
        ],
    ),
    (
        dial(Dial::NextTrack),
        &["next song [at] [play] [do|put|go]", "next song show"],
    ),
    (
        dial(Dial::PreviousTrack),
        &["previous song [at] [play] [do|put|go]"],
    ),
    (
        plays(Playing::Stops),
        &[
            "[this] song stop|pause",
            "[this] song closed|close|off do",
            "song close|enough",
            "stop|pause song",
            "closed do song",
            "[this] video stop|pause",
            "stop|pause video",
        ],
    ),
    (
        plays(Playing::GoesOn),
        &[
            "[this] song|video continue [put|keep]",
            "[this] song|video on keep",
            "continue [keep] song|video",
        ],
    ),
    (
        keys(Wanted::ZoomIn),
        &[
            "[this] [page] zoom in [do]",
            "[this] page [at] zoom [more] do",
            "zoom [more] do",
            "[this] page big do|show",
            "[this] page enlarge",
        ],
    ),
    (
        keys(Wanted::ZoomOut),
        &[
            "[this] [page] zoom out [do]",
            "[page] zoom less do",
            "[page] zoom lower",
            "[this] page small do|show",
            "[this] page shrink",
        ],
    ),
    (
        keys(Wanted::NormalSize),
        &[
            "[this] page|zoom [return] normal [size] [at] do|put|come|go",
            "[this] page|zoom [of] size normal do|put",
        ],
    ),
    (
        scroll(Direction::Down),
        &[
            "[this] [page] [little] down|below scroll [do]",
            "[this] [page] [little] scroll down [do]",
            "little [page] down|below go",
            "little [page] down do",
            "page down do",
        ],
    ),
    (
        scroll(Direction::Up),
        &[
            "[this] [page] [little] up scroll [do]",
            "[this] [page] [little] scroll up [do]",
            "little [page] up go|do",
            "page up do",
        ],
    ),
    (
        keys(Wanted::Top),
        &[
            "[page] [of|at] most up go|do|scroll [do]",
            "most up [of] page [at] go",
        ],
    ),
    (
        keys(Wanted::Bottom),
        &["[page] [of|at] most down go|do|scroll [do]"],
    ),
    (keys(Wanted::Back), &["back|return go"]),
    (keys(Wanted::PreviousPage), &["previous page [at] go|do"]),
    (
        keys(Wanted::Reload),
        &["[this] page [return] reload [do]", "reload do"],
    ),
    (keys(Wanted::CloseThis), &["this close"]),
    (
        keys(Wanted::CloseWindow),
        &["[this] window close", "[this] window closed do"],
    ),
    (
        keys(Wanted::CloseTab),
        &[
            "[this] tab close",
            "[this] tab closed do",
            "this page close",
            "this page closed do",
        ],
    ),
    (keys(Wanted::NewTab), &["new tab open", "new tab do"]),
    (
        keys(Wanted::ReopenTab),
        &[
            "[that] [last] [closed] tab again|return open|take|come",
            "[that] [last] closed tab open",
            "again [that] closed tab open",
        ],
    ),
    (keys(Wanted::NextTab), &["next tab [at] go|do|open|show"]),
    (
        keys(Wanted::PreviousTab),
        &["previous tab [at] go|do|open|show"],
    ),
    (
        window(Position::Minimized),
        &[
            "[this] window minimize [do]",
            "this minimize do",
            "minimize do window",
        ],
    ),
    (
        window(Position::Full),
        &[
            "[this] window maximize [do]",
            "this maximize do",
            "maximize do window",
        ],
    ),
    (
        window(Position::FullScreen),
        &["[this] window full screen [at|on] do|put"],
    ),
    (
        keys(Wanted::FullScreenVideo),
        &[
            "[this] video full screen [at|on] [do|put|show|play]",
            "full screen [at] video [do|show|play]",
            "[this] video full|big show",
        ],
    ),
    (
        keys(Wanted::Print),
        &[
            "this [page] [of] print [do|take|put]",
            "page [of] print do|take|put",
            "print take",
        ],
    ),
    (
        dial(Dial::OpenScreenshot),
        &[
            "last [taken] screenshot show|open",
            "taken screenshot show|open",
        ],
    ),
];

type To = fn(u8) -> Dial;

/// With a number, which stands here as "#".
const WITH_NUMBER: &[(To, &[&str])] = &[
    (
        Dial::Volume,
        &[
            "sound # [percent] [at] do|put|keep",
            "sound # [percent] at raise|lower",
            "sound # [percent] at less|more do",
        ],
    ),
    (
        Dial::Brightness,
        &[
            "[screen] [of] brightness # [percent] [at] do|put|keep",
            "[screen] [of] brightness # [percent] at raise|lower",
            "[screen] [of] brightness # [percent] at less|more do",
        ],
    ),
];

/// Why somebody wants it, before the order or behind it.
const WHY: &[(Why, &[&str])] = &[
    (
        Why::TooQuiet,
        &[
            "[song|video] [of] sound notenough|unheard [is]",
            "[song|video] [of] sound [very] less|soft is",
            "unheard",
        ],
    ),
    (
        Why::TooLoud,
        &["[song|video] [of] sound [very] loud|more is", "call coming"],
    ),
    (Why::TooSmall, &["[page] [of] text [very] small is"]),
    (Why::TooBig, &["[page] [of] text [very] big is"]),
    (
        Why::TooDark,
        &["screen [very] dark|less is", "brightness [very] less is"],
    ),
    (
        Why::TooBright,
        &[
            "brightness [very] more is",
            "screen [of] light [very] more is",
        ],
    ),
    (Why::ByMistake, &["mistaken", "tab mistaken"]),
];

/// The reason names the thing, so the order does not have to: "sound kekkala, konjam yethu".
const WITH_REASON: &[(Why, Said)] = &[
    (
        Why::TooQuiet,
        (dial(Dial::Louder), &["raise", "more|loud do"]),
    ),
    (
        Why::TooLoud,
        (dial(Dial::Quieter), &["lower", "less|soft do"]),
    ),
    (Why::TooLoud, (plays(Playing::Stops), &["pause"])),
    (
        Why::TooSmall,
        (
            keys(Wanted::ZoomIn),
            &[
                "[this] [text] big do|show",
                "[this] [text] enlarge",
                "[this] zoom [in] do",
            ],
        ),
    ),
    (
        Why::TooBig,
        (
            keys(Wanted::ZoomOut),
            &[
                "[this] [text] small do|show",
                "[this] [text] shrink",
                "zoom out do",
            ],
        ),
    ),
    (Why::TooDark, (dial(Dial::Brighter), &["raise", "more do"])),
    (Why::TooBright, (dial(Dial::Darker), &["lower", "less do"])),
];

/// Of other lists. What stands in the tables already is that: "जाओ" is "go" here, and there also what people add to a "do".
const SHARED: [(&str, &[&str]); 14] = [
    ("go", GO),
    ("do", DO),
    ("do", DOING),
    ("open", OPEN),
    ("open", ENGLISH_OPEN),
    ("close", CLOSE),
    ("close", ENGLISH_CLOSE),
    ("closed", CLOSED),
    ("take", TAKE),
    ("screenshot", SCREENSHOT),
    ("this", THIS),
    ("enough", ENOUGH),
    ("stop", STOP),
    ("", POLITE),
];

/// What a form says, and whether it is an Indian one. Forms can have several words.
type Forms = HashMap<String, (&'static str, bool)>;

static FORMS: LazyLock<Forms> = LazyLock::new(|| {
    let mut forms = Forms::new();
    let mut add = |said: &'static str, all: &[&str], is_indian: bool| {
        for form in each(all) {
            forms.entry(form).or_insert((said, is_indian));
        }
    };
    for (said, english, indian) in rows() {
        add(said, &[english], false);
        add(said, indian, true);
    }
    add("at", AT, true);
    add("of", OF, true);
    add("", NOTHING, true);
    for (said, all) in SHARED {
        add(said, all, true);
    }
    add("", LEADS, true);
    forms
});

/// Each form, in the way in which [`normal`] writes it.
fn each(all: &[&str]) -> impl Iterator<Item = String> {
    let forms = all.iter().flat_map(|line| line.split('|'));
    let forms = forms.filter(|form| !form.is_empty());
    forms.map(|form| form.split(' ').map(normal).collect::<Vec<_>>().join(" "))
}

fn rows() -> impl Iterator<Item = &'static Row> {
    [THINGS, DEEDS, MANNERS, REASONS].into_iter().flatten()
}

/// "सुनाई नहीं दे रहा है" is the longest one.
const MOST_IN_A_FORM: usize = 5;

/// Nothing if a word is not known, or if only English ones are.
pub(crate) fn read(text: &str) -> Option<Meaning> {
    if is_about_the_person(&split(text)) {
        return None;
    }
    let said = plainly(text);
    let all = said.as_deref().unwrap_or_default();
    let all: Vec<_> = all.iter().map(String::as_str).collect();
    order(&all)
        .or_else(|| with_number(&all))
        .or_else(|| with_reason(&all))
        .or_else(|| with_english_order(text))
}

/// "Zoom in a bit करो" and "next tab pannu", but not "zoom in na karo".
fn with_english_order(text: &str) -> Option<Meaning> {
    let order = without_do(text)?;
    let last = order.split_whitespace().next_back()?;
    (!is(AT_THE_END, &normal(last))).then(|| usual(&order))?
}

/// "Mujhe mute karo", as "mute me" in English: the others are not to hear them, and the loudspeaker has nothing to do with it. "Mujhe
/// mute karna hai" only says who wants it.
pub(super) fn is_about_the_person(words: &[impl AsRef<str>]) -> bool {
    let words: Vec<_> = words.iter().map(|word| normal(word.as_ref())).collect();
    let [me, what, verb, ..] = &words[..] else {
        return false;
    };
    let said = |word: &String| FORMS.get(word).map(|(said, _)| *said);
    let wants_to = ["करना", "karna"].contains(&verb.as_str());
    ["मुझे", "mujhe"].contains(&me.as_str())
        && matches!(said(what), Some("mute" | "unmute"))
        && !wants_to
}

/// "Mute பண்ணு" and "mic on karo", and whether it goes on. In a call that is the own microphone, and never the sound of the others.
pub(crate) fn turns_microphone(text: &str) -> Option<bool> {
    let said = plainly(text)?;
    let words: Vec<_> = said.iter().map(String::as_str).collect();
    let is = |patterns: &[&str]| patterns.iter().any(|it| fits(it, &words));
    if is(&["mute do", "[my] mic mute|off|closed|close do"]) {
        return Some(false);
    }
    is(&["unmute do", "[my] mic unmute|on do"]).then_some(true)
}

/// Whether one of the words says one of these, whatever the others are. `things` are words of `words.rs`.
pub(crate) fn names_one_of(text: &str, things: &[&str]) -> bool {
    let words = split(text);
    let mut all = (0..words.len()).filter_map(|at| first_of(&words[at..]));
    all.any(|(said, ..)| things.contains(&said.as_str()))
}

/// What plays on this computer. In a film without a call, a video that is "closed" is one that stops.
pub(crate) fn stops_what_plays(text: &str) -> bool {
    let Some(said) = plainly(text) else {
        return false;
    };
    let words: Vec<_> = said.iter().map(String::as_str).collect();
    order(&words) == Some(plays(Playing::Stops)) || fits("[this] video closed|close|off do", &words)
}

/// Whether the last verb is "show", whatever they want to see. In all of these languages it stands at the end.
pub(super) fn shows(text: &str) -> bool {
    let words = split(text);
    let said = |word: &String| FORMS.get(word).copied();
    let verb = words
        .iter()
        .rposition(|word| !matches!(said(word), Some(("do" | "", _))));
    verb.is_some_and(|at| {
        let is_indian = words[at..].iter().filter_map(said).any(|(_, it)| it);
        let is_refused = words.iter().any(|word| is(NOT, word));
        at > 0 && said(&words[at]).is_some_and(|(it, _)| it == "show") && is_indian && !is_refused
    })
}

/// What is not needed for the meaning goes, one after the other: "a little", and then "again".
fn order(words: &[&str]) -> Option<Meaning> {
    let mut words = words.to_vec();
    ["", "little", "again"].into_iter().find_map(|what| {
        words.retain(|word| *word != what);
        found(ORDERS, &words)
    })
}

/// "Sound 30 percent ku podu". Less by 30 and down to 30 are not the same, so without an "at" the AI gets the first one.
fn with_number(words: &[&str]) -> Option<Meaning> {
    let mut words = words.to_vec();
    words.retain(|word| *word != "little");
    let number = words.iter_mut().find(|word| is_number(word))?;
    let percent = number.parse().ok().filter(|percent| *percent <= 100)?;
    *number = "#";
    let is_it = |patterns: &[&str]| patterns.iter().any(|it| fits(it, &words));
    let (to, _) = WITH_NUMBER.iter().find(|(_, said)| is_it(said))?;
    Some(Meaning::Do(Local::Adjust(to(percent))))
}

fn is_number(word: &str) -> bool {
    !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit())
}

fn with_reason(words: &[&str]) -> Option<Meaning> {
    (1..words.len()).find_map(|at| {
        let (first, last) = words.split_at(at);
        because(first, last).or_else(|| because(last, first))
    })
}

fn because(words: &[&str], reason: &[&str]) -> Option<Meaning> {
    let is_it = |patterns: &[&str]| patterns.iter().any(|it| fits(it, reason));
    let (why, _) = WHY.iter().find(|(_, said)| is_it(said))?;
    let of_reason = || {
        let mut words = words.to_vec();
        words.retain(|word| *word != "little");
        let mut all = WITH_REASON.iter().filter(|(of, _)| of == why);
        all.find_map(|(_, said)| found(slice::from_ref(said), &words))
    };
    let meaning = order(words).or_else(of_reason)?;
    why.goes_with(&meaning).then_some(meaning)
}

/// What each word says. Nothing if one of them is not known, or if all of them are English.
fn plainly(text: &str) -> Option<Vec<String>> {
    let words = split(text);
    let (mut rest, mut said) = (&words[..], Vec::<String>::new());
    let mut has_indian = false;
    while !rest.is_empty() {
        let (one, is_indian, length) = first_of(rest)?;
        rest = &rest[length..];
        has_indian |= is_indian;
        // "कर दो" is one "do", and behind another verb it says nothing more: "बढ़ा दो".
        let has_verb = said.last().is_some_and(|it| VERBS.contains(&it.as_str()));
        if !one.is_empty() && !(one == "do" && has_verb) {
            said.push(one);
        }
    }
    has_indian.then_some(said)
}

/// What the next word says, or the next few together, whether that is Indian, and how many they are. The longest form counts.
fn first_of(words: &[String]) -> Option<(String, bool, usize)> {
    if is_number(&words[0]) {
        return Some((words[0].clone(), false, 1));
    }
    let known = (1..=MOST_IN_A_FORM).rev().find_map(|length| {
        let (said, is_indian) = FORMS.get(&words.get(..length)?.join(" ")).copied()?;
        Some((said.to_owned(), is_indian, length))
    });
    known.or_else(|| Some((with_ending(&words[0])?.to_owned(), true, 1)))
}

/// Without signs and hidden differences, and without the "please" at the end. Nothing of a question.
pub(crate) fn split(text: &str) -> Vec<String> {
    let text = without_endings(&text.replace('-', " "));
    let words = text.split_whitespace().map(normal);
    let mut words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    if asks_whether(&words) {
        return Vec::new();
    }
    while ends_with_please(&words) {
        words.pop();
    }
    words
}

/// Many write a word in two ways, and a letter can be stored in two ways. The dot below a letter, signs that nobody sees and the
/// two forms of a letter at the end of a word are the same here.
pub(crate) fn normal(word: &str) -> String {
    let mut plain = String::with_capacity(word.len());
    for c in without_marks(word).to_lowercase().chars() {
        plain.push_str(match c {
            // The dot below in five scripts, and what joins letters or keeps them apart.
            '\u{93c}' | '\u{9bc}' | '\u{a3c}' | '\u{abc}' | '\u{cbc}' => "",
            '\u{200b}'..='\u{200d}' => "",
            // Letters that are stored together with their dot.
            '\u{958}' => "क",
            '\u{959}' => "ख",
            '\u{95a}' => "ग",
            '\u{95b}' => "ज",
            '\u{95c}' => "ड",
            '\u{95d}' => "ढ",
            '\u{95e}' => "फ",
            '\u{9dc}' => "ড",
            '\u{9dd}' => "ঢ",
            '\u{9df}' => "য",
            '\u{a59}' => "ਖ",
            '\u{a5b}' => "ਜ",
            '\u{a5e}' => "ਫ",
            '\u{a36}' => "ਸ",
            '\u{901}' => "\u{902}",
            // Malayalam letters at the end of a word.
            '\u{d7a}' => "ണ്",
            '\u{d7b}' => "ന്",
            '\u{d7c}' => "ര്",
            '\u{d7d}' => "ല്",
            '\u{d7e}' => "ള്",
            _ => {
                plain.push(digit(c).unwrap_or(c));
                continue;
            }
        });
    }
    plain
}

/// Of a word for a thing with an ending that makes it the object: "பாட்டை", "సౌండ్ను", "গানটা", "videova".
fn with_ending(word: &str) -> Option<&'static str> {
    let is_thing = |said: &&str| THINGS.iter().any(|(thing, ..)| thing == said);
    ENDINGS.iter().find_map(|(ending, instead)| {
        let form = format!("{}{instead}", word.strip_suffix(ending)?);
        FORMS.get(&form).map(|(said, _)| *said).filter(is_thing)
    })
}

/// Verbs that need no "do".
const VERBS: [&str; 18] = [
    "do", "enlarge", "shrink", "raise", "lower", "put", "keep", "play", "show", "take", "go",
    "come", "use", "open", "close", "stop", "pause", "continue",
];

/// What makes a word the object, and what stands there without it.
const ENDINGS: [(&str, &str); 25] = [
    // Tamil, also as it is spoken: "சவுண்ட" and "எழுத்த".
    ("த்தை", "ம்"),
    ("த்த", "ம்"),
    ("க்கை", "க்"),
    ("க்க", "க்"),
    ("வை", ""),
    ("வ", ""),
    ("யை", ""),
    ("ை", "ு"),
    ("ை", "்"),
    ("ல", ""),
    ("க்கு", ""),
    ("", "்"),
    ("", "ு"),
    // Telugu and Kannada.
    ("ాన్ని", "ం"),
    ("ను", ""),
    ("ని", ""),
    ("ವನ್ನು", ""),
    ("ಯನ್ನು", ""),
    ("ನ್ನು", "್"),
    // Bengali, Marathi and Gujarati.
    ("টাকে", ""),
    ("টা", ""),
    ("ला", ""),
    ("ને", ""),
    // In Latin letters.
    ("va", ""),
    ("ah", ""),
];
