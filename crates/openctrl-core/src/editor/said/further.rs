//! What somebody can say to the editor besides its orders: who gets the finished picture, that numbers are wanted, and a place alone.

use super::phrase::{Phrase, Sentence};
use super::reading::without_politeness;
use super::words::{Mark, Word};
use super::{Seen, about, amount, slides, understand};
use crate::editor::{At, Order, Said, Which};
use crate::indian::{album, orders, pictures, slides as in_indian, taking};
use crate::touch::{self, Touch};

/// "Hide the mail address and send it to Mara".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sends<'a> {
    /// What is for the picture, and comes first. Often empty.
    pub before: &'a str,
    /// The part that sends, and all that follows.
    pub words: &'a str,
    /// Without a name, the picture only goes into the app that was used before, as with the button.
    pub to_somebody: bool,
    /// Nobody gets it, and it goes into a presentation: "put it on slide 2".
    pub for_slides: bool,
}

/// What points to the whole picture. The first ones can also mean something else, so they stand right behind the verb.
pub(super) const IT: &str = "it|this|that|this one|that one";
const PICTURE: Named = Named {
    english: "the picture|this picture|that picture|my picture|the finished picture|the image|this image|that image|\
    the photo|this photo|that photo|the screenshot|this screenshot|that screenshot|my screenshot",
    indian: &[
        "photo",
        "picture",
        "pic",
        "image",
        "screenshot",
        "tasveer",
        "फोटो",
        "फ़ोटो",
        "तस्वीर",
        "पिक्चर",
        "படம்",
        "படத்தை",
        "padam",
        "padatha",
        "போட்டோ",
        "ஃபோட்டோ",
    ],
    begins: in_indian::PICTURE,
    is_only_one: false,
};
const VIDEO: Named = Named {
    english: "the video|this video|that video|my video|the recording|this recording|that recording|my recording|the clip|this clip|\
    that clip|my clip|the film|this film|that film|my film",
    indian: in_indian::VIDEO,
    begins: in_indian::VIDEO,
    is_only_one: true,
};

/// How people call what they want to send.
pub(super) struct Named {
    pub english: &'static str,
    /// The whole words in Hindi and Tamil.
    indian: &'static [&'static str],
    /// How they begin there, because in Tamil they grow at their end.
    pub begins: &'static [&'static str],
    /// Whether that word alone is the one in front. There are pictures of many things, so "फोटो लगाओ" can be about another one.
    pub is_only_one: bool,
}

/// Whether somebody is to get the picture that stands in the editor. Ask [`understand`] first: "send it to the back" is an order.
pub fn sends(text: &str) -> Option<Sends<'_>> {
    sends_one(text, &PICTURE)
}

/// The same for a video.
pub fn sends_video(text: &str) -> Option<Sends<'_>> {
    sends_one(text, &VIDEO)
}

fn sends_one<'a>(text: &'a str, of: &Named) -> Option<Sends<'a>> {
    let seen = Seen::default();
    let sentence = Sentence::new(text, &seen);
    let words = &sentence.words;
    let begins = |at: &usize| {
        let Some(before) = at.checked_sub(1).map(|before| &words[before]) else {
            return true;
        };
        before.mark != Mark::Nothing || is_and(before)
    };
    (0..words.len()).filter(begins).find_map(|at| {
        let clause = without_politeness(sentence.all(sentence.now()).from(at));
        let sent = goes(clause, at == 0, of.english)
            .or_else(|| goes_in_indian(text, &words[at..], of.indian));
        let for_slides = sent.is_none() && slides::get_it(text, &words[at..], of);
        let to_somebody = sent.or(for_slides.then_some(true))?;
        let ends = |word: &&Word| !is_and(word);
        let before = words[..at].iter().rev().find(ends);
        let before_it = before.map_or("", |last| text[..last.place.end].trim());
        let is_about_another = match for_slides {
            true => about::takes_a_new_one(before_it),
            false => about::is_for_something_else(before_it),
        };
        if is_about_another {
            return None;
        }
        let begin = match before {
            Some(_) => words[clause.at].place.start,
            None => 0,
        };
        Some(Sends {
            before: before_it,
            words: text[begin..].trim(),
            to_somebody,
            for_slides,
        })
    })
}

pub(super) fn is_and(word: &Word) -> bool {
    !word.is_quoted() && pictures::is_and(&word.plain)
}

/// Whether somebody is named, if it is about the picture at all. `whole` is what people call that.
fn goes(mut p: Phrase, is_first: bool, whole: &str) -> Option<bool> {
    let sends = p.eat("send");
    if !sends && !p.eat("forward|share|mail|email|e mail|post|text|message") {
        return None;
    }
    if p.is_empty() {
        // "Save, Cancel and Send" are three buttons.
        return (sends && is_first).then_some(false);
    }
    if p.eat(whole) || p.eat(IT) {
        return goes_where(p, sends);
    }
    let is_over = |p: Phrase| p.is_empty();
    // "Send Mara this", with a name of some words.
    let is_last = |length: usize| {
        let mut p = p.from(p.at + length);
        p.eat(IT) && is_over(p)
    };
    let has_it = (p.at..p.end).any(|at| p.from(at).begins(whole));
    let names = sends && (p.begins("to") || has_it || (1..4).any(is_last));
    (names && !is_a_place(p)).then_some(true)
}

fn goes_where(mut p: Phrase, sends: bool) -> Option<bool> {
    if is_a_place(p) {
        return None;
    }
    p.skip("now|please|off|away");
    if p.is_empty() {
        return sends.then_some(false);
    }
    p.begins("to|with|by|over|via|through|as|on|in|directly|straight|back|across")
        .then_some(true)
}

/// "To the back" is an order for a mark, and a printer is nobody.
fn is_a_place(p: Phrase) -> bool {
    p.begins(
        "to the back|to the front|to back|to front|to the background|to the foreground|to the top|to the bottom|to the left|\
         to the right|to the middle|to the corner|to the printer|to the trash|to the bin|to the clipboard|to the library",
    )
}

/// There the verb stands at the end: "isko Mara ko bhejo".
fn goes_in_indian(text: &str, words: &[Word], whole: &[&str]) -> Option<bool> {
    const OTHERS: &[&str] = &[
        "mail",
        "email",
        "message",
        "msg",
        "file",
        "link",
        "मेल",
        "ईमेल",
        "मैसेज",
        "मेसेज",
        "फाइल",
        "फ़ाइल",
        "மெயில்",
        "மெயிலை",
        "மெசேஜ்",
        "செய்தி",
        "ஃபைல்",
        "பைல்",
    ];
    let last = words.last()?;
    let sends = |from: &Word| {
        let said = &text[from.place.start..last.place.end];
        // English stays as it is, and was read before.
        let is_english = said.to_lowercase().contains("send it");
        let said = orders::in_english(said);
        !is_english && said.contains("send it") && !said.contains("dont send")
    };
    if !sends(words.first()?) {
        return None;
    }
    let is_it = |word: &Word| pictures::is_it(&word.plain);
    let is_of = |all: &[&str], word: &Word| all.contains(&word.plain.as_str());
    let plain: Vec<_> = words.iter().map(|word| word.plain.as_str()).collect();
    let are_others = words.iter().any(|word| is_of(OTHERS, word)) || album::are_others(&plain);
    if are_others && !words.iter().any(is_it) {
        return None;
    }
    // All before the words that send.
    let verb = words.iter().rposition(sends)?;
    let said = &text[words[0].place.start..words[verb].place.start];
    if about::is_for_something_else(said) || says_more_first(&words[..verb], whole) {
        return None;
    }
    let is_named = |word: &Word| !is_it(word) && !is_of(whole, word);
    Some(words[..verb].iter().any(is_named))
}

/// "कीमत छुपाओ और मारा को भेजो", "விலையை மறைச்சு மாராவுக்கு அனுப்பு": something has to be done before, and the picture must not
/// go out without that.
fn says_more_first(words: &[Word], whole: &[&str]) -> bool {
    /// How a Hindi verb ends in an order, and after that what means "having done" in both.
    const ORDERS: &[&str] = &["ओ", "ो", "इए", "िए", "iye", "ao"];
    const DONE: &[&str] = &[
        "कर",
        "करके",
        "kar",
        "karke",
        "பண்ணி",
        "செய்து",
        "செஞ்சு",
        "உருவாக்கி",
        "எழுதி",
        "மறைத்து",
        "மறைச்சு",
        "வெட்டி",
        "போட்டு",
        "சேர்த்து",
        "மாத்தி",
        "மாற்றி",
    ];
    /// They end in the same way.
    const NONE: &[&str] = &["நாளை", "வரை"];
    let ends = |word: &Word, all: &[&str]| all.iter().any(|end| word.plain.ends_with(end));
    let is_to =
        |word: Option<&Word>| word.is_some_and(|it| ["को", "ko"].contains(&it.plain.as_str()));
    let is_it = |word: &Word| pictures::is_it(&word.plain) || whole.contains(&word.plain.as_str());
    words.iter().enumerate().any(|(at, word)| {
        let next = words.get(at + 1);
        if is_it(word) || is_to(Some(word)) || is_to(next) || ends(word, &["को"]) {
            return false;
        }
        let is_last = word.mark != Mark::Nothing || next.is_some_and(is_and);
        let gives_an_order =
            is_last && (ends(word, ORDERS) || ["दो", "do"].contains(&word.plain.as_str()));
        // In Tamil, this is what something is done with. Only the picture itself can be sent.
        let has_an_object = word.plain.ends_with('ை') && !NONE.contains(&word.plain.as_str());
        gives_an_order || ends(word, DONE) || has_an_object
    })
}

/// Everything that can be seen in the picture gets a number, because its name is not clear or nobody can say it.
pub fn shows_numbers(text: &str) -> bool {
    const NUMBERS: &[&str] = &[
        "number",
        "numbers",
        "नंबर",
        "नम्बर",
        "नंबर्स",
        "எண்",
        "எண்கள்",
        "எண்களை",
        "நம்பர்",
        "நம்பர்ஸ்",
    ];
    const SHOW: &[&str] = &[
        "dikhao",
        "dikhaiye",
        "dikhana",
        "दिखाओ",
        "दिखाइए",
        "दिखाना",
        "காட்டு",
        "காட்டுங்க",
        "காமி",
        "kaattu",
        "kattu",
        "kaattunga",
        "kaami",
    ];
    if touch::read(text) == Some(Touch::ShowNumbers) {
        return true;
    }
    let words = super::words::words(text);
    let words: Vec<&str> = words.iter().map(|word| word.plain.as_str()).collect();
    matches!(words[..], [what, show] if NUMBERS.contains(&what) && SHOW.contains(&show))
}

/// Which of the numbers on the picture is meant, if nothing else is said: "2", "the second one", "the last". It can be one that is
/// not there.
pub fn answered_number(text: &str, seen: &Seen) -> Option<usize> {
    const SMALL: &str = "the|take|choose|pick|select|use|click|press|tap|on|i mean|i meant|i want|its|it is|number|please";
    const ONE: &[&str] = &["एक", "ek", "ஒன்று", "ஒண்ணு", "onnu", "ondru"];
    /// Behind a number in Hindi.
    const THAT_ONE: &[&str] = &["वाला", "वाली", "wala", "wali", "vala", "vali"];
    if seen.numbers == 0 {
        return None;
    }
    // "The last one" is the last number, and not the last mark.
    let asked = Seen {
        marks: seen.numbers,
        ..seen.clone()
    };
    if let Said::Orders(orders) = understand(text, &asked)
        && let [Order::Choose(Which::Numbers(numbers))] = &orders[..]
        && let [number] = numbers[..]
    {
        return Some(number);
    }
    let sentence = Sentence::new(text, &asked);
    let mut p = without_politeness(sentence.all(sentence.now()));
    while p.eat(SMALL) {}
    let words: Vec<&str> = p.rest().iter().map(|word| word.plain.as_str()).collect();
    let word = match words[..] {
        [word] | ["नंबर" | "नम्बर" | "நம்பர்" | "எண்", word] => {
            word
        }
        [word, one] if one == "one" || THAT_ONE.contains(&one) => word,
        _ => return None,
    };
    let in_english = pictures::noun(word).unwrap_or(word);
    let nth = Sentence::new(in_english, &asked);
    match word {
        "last" => Some(seen.numbers),
        word if ONE.contains(&word) => Some(1),
        _ => amount::nth(&mut nth.all(nth.now()))
            .or_else(|| taking::number(word).and_then(|number| usize::try_from(number).ok())),
    }
}

/// "On Book" or "in the top left corner" and nothing else, as the answer to where something should go.
pub fn place(text: &str, seen: &Seen) -> Option<At> {
    let sentence = Sentence::new(text, seen);
    let begins = sentence.all(sentence.now()).begins(
        "on|at|in|to|over|next to|beside|near|above|below|under|between|around|left of|right of|to the left of|\
         to the right of|here|there",
    );
    if !begins {
        return None;
    }
    // Whatever can stand behind this is a place.
    match understand(&format!("put an arrow {text}"), seen) {
        Said::Orders(orders) => match <[Order; 1]>::try_from(orders) {
            Ok([Order::Put { settings, at, .. }]) if settings.is_empty() => Some(at),
            _ => None,
        },
        _ => None,
    }
}
