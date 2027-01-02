//! What a sentence is about that is no order. What has to be thought about goes to an AI, and what has nothing to do with the
//! picture to the rest of openctrl.

use super::further::{IT, is_and};
use super::phrase::{Phrase, Sentence};
use super::reading::{Joint, MOST_WORDS, joint, without_politeness};
use super::words::{Mark, Word};
use super::{Seen, sends, slides};
use crate::command::takes_from_screen;
use crate::indian::{asks, pictures, writing};
use crate::spoken::{begin_of, plain_words};

/// Only somebody who works on a picture says these, whatever they are about.
const SURE_VERBS: &str = "draw|hide|highlight|erase|crop|blur|paint|underline|magnify|simplify|mirror|annotate|decorate|circle|\
    pixelate|black out|slant|curl|retouch|recolor|recolour|outline|cover|cross out|strike through|strike out|tilt|straighten|\
    caption|stamp|sharpen|brighten|darken|lighten|write|type|undo|redo|zoom";
/// The same, as long as nothing of another window is named: "mark the mail as read".
const LIKELY_VERBS: &str = "put|mark|fill|flip|rotate|explain|label|emphasize|emphasise|point|point out|point to|point at|cut|\
    remove|delete|number|connect|change|replace|increase|decrease|reduce|lower|raise|move|stretch|shrink|enlarge|duplicate|\
    resize|scale|trim|align|line up|group|frame";
/// These are for a picture only together with something in it.
const OTHER_VERBS: &str = "make|set|add|use|take|give|show|copy|choose|select|save|turn|keep|get|bring|place|let|clean|tidy|\
    improve|arrange|create|print|insert|describe|fix|lock|pick|try|swap|find a better|i want|i need|could|there should";
/// What the editor has, and how people speak about it.
const PICTURE_WORDS: &str = "picture|image|screenshot|photo|arrow|arrows|box|boxes|circle|circles|line|lines|bubble|bubbles|\
    marker|symbol|shape|shapes|text|steps|step|magnifier|lens|eraser|pen|shadow|border|frame|edge|edges|caption|filter|\
    spotlight|watermark|background|canvas|color|colour|colors|colours|red|blue|green|yellow|amber|white|black|gray|grey|orange|\
    pink|purple|it|this|them|these|one|ones|look|looks|big|small|bigger|smaller|thick|thin|thicker|thinner|darker|brighter|\
    lighter|everything|mark|marks|corner|corners|label|style|friendlier|nicer|clearer|prettier|letters|font|dark|bright|\
    contrast|brightness|opacity|sharpness|saturation|original|logo|head|heads|ends|tip|inside|outside|bold|italic";
/// Somebody else is asked for this, or something else is.
const ELSEWHERE: &str = "open|play|pause|call|phone|ring|send|mail|email|message|text sam|search|look up|find|start|launch|\
    go to|visit|scroll|click|press|tap|double click|right click|tell|ask|remind|switch to|read|reply|answer|book|buy|order|pay|\
    take a picture|take a screenshot|take a photo|take another picture|take a new picture|take a new screenshot|record|stop|\
    cancel|wait|listen|show me|what|whats|who|whos|whom|when|where|why|how|is|are|am|do|does|did|was|were|will|should|may|\
    which|whose|thanks|thank you|good|hello|hi|yes|no|never mind|mute|unmute|louder|quieter|share|upload|download|install|quit|\
    exit|schedule|calculate|im|i am|i have|log|sign|check my|check the|check for|help|help me|next song|previous song|\
    set an alarm|set a timer|set the volume|turn the volume|turn up|turn down|have you|has|can i|could i|new tab|next tab|\
    go back|next page|lock the|shut down|restart|make a call|make a note|write to|dictate|translate";
/// Things that lie in other windows.
const OTHER_THINGS: &str = "password|wallpaper|file|files|folder|folders|document|documents|mail|mails|email|emails|message|\
    messages|tab|tabs|browser|app|apps|program|desktop|calendar|meeting|appointment|song|music|playlist|alarm|timer|volume|\
    weather|news|shopping|contact|contacts|trash|archive|inbox|spam|downloads|printer|website|wifi|bluetooth|reminder|\
    invitation|flight|ticket|sheet|chat|screen|computer";
/// The same, unless something of the editor is named with it. A button in a picture can have such a name, so these count only here.
const AROUND_US: &str = "headphones|earphones|headset|speaker|speakers|microphone|keyboard|mouse|phone|battery|network|\
    language";

/// What lies on the screen beside the editor.
const WINDOWS: &str =
    "window|windows|app|apps|browser|desktop|program|tab|tabs|taskbar|dock|folder|file|files";

/// What somebody else sees or pays for, and what is gone afterwards.
const HAS_CONSEQUENCES: &str = "send|mail|email|message|text|forward|reply|answer|call|share|post|publish|upload|pay|buy|order|\
    book|submit|sign|close|quit|exit|end|shut|restart|log out";
const DELETES: &str = "delete|remove|erase|clear|empty|discard|throw|trash|uninstall|overwrite";

/// Whether an AI that only knows the picture can do something with it.
pub(super) fn is_about_the_picture(sentence: &Sentence) -> bool {
    any_part(sentence, speaks_of_it)
}

/// Whether a part of it sends, pays or closes something, wherever that is.
pub fn has_consequences(text: &str) -> bool {
    begins_somewhere(text, HAS_CONSEQUENCES) || sends(text).is_some()
}

/// Whether nothing but a picture can be meant, whatever window is in front. "Hide my name" can be about a page as well.
pub fn is_only_for_a_picture(text: &str) -> bool {
    let begins = |text: &str| {
        let seen = Seen::default();
        let sentence = Sentence::new(text, &seen);
        without_politeness(sentence.all(sentence.now())).begins("blur|pixelate")
    };
    begins(text) || super::indian::in_english(text).is_some_and(|text| begins(&text))
}

/// "Write a long story about a boat and let it end when the picture on the wall is gone": all that follows is a part of the story.
pub(super) fn is_a_story(sentence: &Sentence) -> bool {
    let mut p = without_politeness(sentence.all(sentence.now()));
    p.eat("write|type|draft|compose|make up") && {
        p.skip("me|us|my|our|the|a|an|some");
        is_a_long_text(p)
    }
}

/// An order for another app. What comes of it has nothing to do with the picture, unless the words say so.
const OTHER_ORDERS: &str = "open|play|call|search|look up|find|start|launch|go to|visit|click|press|tell|ask|remind|switch to|read|\
    reply|answer|book|buy|order|pay|take a picture|take a screenshot|take a photo|take another picture|take a new picture|\
    take a new screenshot|record|download|install|schedule|calculate|dictate";

/// Whether something else is ordered first: "make a presentation about boats". Then "send it" is about that, and the picture that is
/// open must not go to anybody. "Okay great" orders nothing.
pub(super) fn is_for_something_else(text: &str) -> bool {
    let seen = Seen::default();
    let is_it = |mut part: Phrase| {
        part.skip("then|and|also|just");
        let writes = part.begins("write|type") && {
            let what = part.from(part.at + 1);
            is_written_elsewhere(what) || tells_somebody(what)
        };
        writes || part.begins(OTHER_ORDERS) && !part.contains(IT)
    };
    slides::are_ordered(text)
        || any_part(&Sentence::new(text, &seen), is_it)
        || is_a_story_in_indian(text)
        || takes_a_new_one(text)
}

/// Whether something new is taken from the screen in one of its parts, in any language: "screenshot लो और मारा को भेजो".
pub(super) fn takes_a_new_one(text: &str) -> bool {
    let seen = Seen::default();
    let sentence = Sentence::new(text, &seen);
    let mut parts = slides::parts(&sentence.words);
    parts.any(|part| slides::said(text, part).is_some_and(takes_from_screen))
}

/// Whether it begins with that: "take a picture of this window and put it on slide 2". Then all of it is about the new one, and neither
/// the picture nor the video that is open has anything to do with it.
pub(crate) fn begins_with_a_new_one(text: &str) -> bool {
    let text = begin_of(text, MOST_WORDS);
    let seen = Seen::default();
    let sentence = Sentence::new(text, &seen);
    let words = &sentence.words;
    // "Wait five seconds and take a picture" has an "and" in itself, so every beginning counts.
    let is_cut = |at: &usize| {
        let next = words.get(at + 1);
        words[*at].mark != Mark::Nothing || next.is_none_or(is_and)
    };
    let mut ends = (0..words.len()).filter(is_cut);
    ends.any(|at| slides::said(text, &words[..=at]).is_some_and(takes_from_screen))
}

/// "एक चिट्ठी लिखो", "மீராவுக்கு ... எழுது", "मेरी डायरी में एक कविता लिखो": it belongs into a document, a mail or a chat. "कहानी पर arrow लगाओ"
/// writes nothing, and whoever sets the words in quotes wants just these on the picture.
pub(super) fn is_written_elsewhere_in_indian(text: &str, sentence: &Sentence) -> bool {
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_elsewhere = || {
        is_a_story_in_indian(text)
            || writing::names_a_letter(&words)
            || asks::names_a_document(&words)
            || pictures::is_for_somebody(&words)
    };
    let is_quoted = sentence.words.iter().any(Word::is_quoted);
    !is_quoted && writing::orders_a_text(text) && is_elsewhere()
}

fn is_a_story_in_indian(text: &str) -> bool {
    const LOANWORDS: &[&str] = &[
        "story",
        "स्टोरी",
        "ஸ்டோரி",
        "essay",
        "एस्से",
        "கட்டுரை",
        "article",
        "आर्टिकल",
        "report",
        "रिपोर्ट",
        "ரிப்போர்ட்",
    ];
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let has_loanword = || words.iter().any(|word| LOANWORDS.contains(word));
    asks::is_about_a_story(&words) || writing::orders_a_text(text) && has_loanword()
}

/// Whether nothing is lost if an AI is wrong about what this sentence is for.
pub fn is_harmless(text: &str) -> bool {
    !has_consequences(text) && !begins_somewhere(text, DELETES)
}

fn begins_somewhere(text: &str, verbs: &str) -> bool {
    let seen = Seen::default();
    any_part(&Sentence::new(text, &seen), |mut part| {
        part.skip("then|and|also|just");
        part.begins(verbs)
    })
}

/// Each part for itself, because "open the browser" stays what it is behind "and".
fn any_part(sentence: &Sentence, is_it: impl Fn(Phrase) -> bool) -> bool {
    let all = sentence.all(sentence.now());
    let mut begin = 0;
    (1..=all.end).any(|end| {
        let is_cut =
            end == all.end || ![Joint::Nothing, Joint::Verb].contains(&joint(all.from(end)));
        is_cut && {
            let part = all.from(std::mem::replace(&mut begin, end)).until(end);
            is_it(without_politeness(part))
        }
    })
}

fn speaks_of_it(mut p: Phrase) -> bool {
    /// "A bit too thin" says no verb at all.
    const SHORT: usize = 4;
    p.skip("dont|do not|never|but|maybe|well|so");
    let names_it = p.contains("picture|image");
    let moves_windows = p.begins("hide|move|make|close|resize|bring|stretch|enlarge|shrink");
    if moves_windows && p.contains(WINDOWS) && !names_it || tells_somebody(p.from(p.at + 1)) {
        return false;
    }
    if p.begins("write|type") && is_written_elsewhere(p.from(p.at + 1)) {
        return false;
    }
    if p.begins(SURE_VERBS) {
        return true;
    }
    if p.contains(OTHER_THINGS) && !names_it {
        return false;
    }
    let plain: Vec<_> = p.rest().iter().map(|word| word.plain.as_str()).collect();
    if pictures::speaks_of_one(&plain) {
        return true;
    }
    let has_picture = p.contains(PICTURE_WORDS);
    if p.contains(AROUND_US) && !has_picture {
        return false;
    }
    !p.begins(ELSEWHERE)
        && (p.begins(LIKELY_VERBS)
            || p.begins(OTHER_VERBS) && has_picture
            // "The arrow is too long" and "a friendlier color".
            || has_picture && p.begins("the|this|it|a|an|more|less|all|every|too|that|and|now|with|in")
            || has_picture && p.rest().len() <= SHORT
            // Where something is to go, or the same once more.
            || p.now.is_chosen && p.begins("closer|further|farther|next to|beside|above|below|same|the same|do the same|rounder"))
}

/// Whether the name speaks of something that is surely not in the picture.
pub(super) fn is_outside(name: &str) -> bool {
    let words = plain_words(name);
    words
        .iter()
        .any(|word| OTHER_THINGS.split('|').any(|known| known == word))
}

/// "The browser" and "this window" are no names of something in the picture.
pub(super) fn is_a_window(name: &str) -> bool {
    let name = name.to_lowercase();
    WINDOWS.split('|').any(|known| known == name)
}

/// "Send it to Sam" in the middle of a list is no name. One word alone can be one: "Save, Cancel and Send".
pub(super) fn begins_with_a_verb(p: Phrase) -> bool {
    let next = p.from(p.at + 1);
    let has_more = !next.is_over() && joint(next) == Joint::Nothing;
    has_more
        && !p.begins_large()
        && (p.begins(SURE_VERBS)
            || p.begins(LIKELY_VERBS)
            || p.begins(OTHER_VERBS)
            || p.begins(ELSEWHERE))
}

/// "My boss I am sick", "a program that sorts my photos". Behind "write", these are no words for the picture.
pub(super) fn is_written_elsewhere(mut p: Phrase) -> bool {
    const PEOPLE: &str = "boss|manager|team|class|group|mother|mom|mum|father|dad|parents|wife|husband|brother|sister|friend|\
        friends|landlord|teacher|doctor|colleague|colleagues|customer|client|family|neighbor|neighbour";
    /// "Write to the left of it" says where, and "write to do" what, and not to whom.
    const NOBODY: &str =
        "the|a|an|its|it|this|that|these|those|number|both|each|every|all|one|do|be|go|buy|see";
    const WORKS: &str = "draft|program|script|code|function|class|test|prompt|game|app|website|book|essay|blog|post|\
        reply|message|mail|email|letter|chat|song|poem|story";
    let to_whom = p.eat("to");
    if to_whom && !p.is_over() && !p.begins(NOBODY) {
        return true;
    }
    p.skip("me|us");
    // "A small game" says one word more.
    let has_one_more = p.begins("a|an");
    p.eat("my|our|the|a|an|some")
        && (p.begins(PEOPLE)
            || p.begins(WORKS)
            || has_one_more && (p.from(p.at + 1).begins(WORKS) || is_a_long_text(p)))
}

/// "Very long and funny story". Nobody writes one into a picture, so more words can stand before it.
fn is_a_long_text(p: Phrase) -> bool {
    const TEXTS: &str =
        "story|stories|poem|essay|letter|article|report|speech|novel|chapter|email|mail";
    const ENDS: &str = "on|in|at|to|over|under|beside|with|of|for|from|about|that|which";
    (p.at..p.end.min(p.at + 6))
        .map(|at| p.from(at))
        .take_while(|p| !p.begins(ENDS))
        .any(|p| p.begins(TEXTS))
}

/// "Write Sam a message", "write a mail to Sam", "write Sam that I am late".
pub(crate) fn tells_somebody(p: Phrase) -> bool {
    let rest = p.rest();
    let mut pairs = rest.windows(2);
    pairs.any(|two| {
        let [one, what] = two else { return false };
        ["a", "an", "another", "the"].contains(&one.plain.as_str())
            && ["message", "mail", "email", "letter", "reply", "chat"]
                .contains(&what.plain.as_str())
    }) || p.begins_large() && rest.get(1).is_some_and(|word| word.plain == "that")
}
