//! Reads an order that is so plain that every word of it is understood, except the name of the thing.
//!
//! Everything else counts as not understood, and then nothing is held back: a reason ("it is cold in here"), an exception ("but not
//! the last one"), "all of them", "the other one", or a word that points somewhere else, such as "after" and "it".

use super::rooms::{self, Room};
use crate::safety::ordered::is_in;
use crate::spoken::plain_words;

/// With one of these, the order says more than a few words can tell. Also in Hindi and Tamil as people type them.
const SAYS_MORE: &str = "all every everything everywhere everybody everyone both each either other others another others' same else rest \
    remaining except but only not no dont never without unless until till if when while whenever after before because since so or \
    instead than like near next beside besides above below under behind over it its this these those thats one ones them they him \
    her he she i im ive id we were weve am are is was be been youre about as also too again undo \
    sab sabhi saare sare saari dono doosra doosri dusra dusri wahi mat nahi nahin na agar lekin par jo hum phir bhi yeh ye woh wo \
    ellam ellaam ella rendu rendum innoru matha mattha vendam vendaam naan adhu idhu inga anga";

/// What people say around an order, out of kindness. Some of these words would say more in the middle of it: "so" and "not".
const KIND: [&str; 24] = [
    "good morning",
    "good afternoon",
    "good evening",
    "good night",
    "hello",
    "hi",
    "hey",
    "thank you very much",
    "thank you so much",
    "thank you",
    "thanks a lot",
    "thanks so much",
    "many thanks",
    "thanks",
    "please",
    "namaste",
    "shukriya",
    "dhanyavaad",
    "nandri",
    "vanakkam",
    "धन्यवाद",
    "शुक्रिया",
    "नमस्ते",
    "நன்றி",
];

/// Words that change nothing in what is meant.
const SAYS_NOTHING: &str = "please kindly can could would will you hey ok okay just now quickly the a an my our that which there here to at \
    in inside into of from with for on up down by called named \
    ka ki ke ko mein me se wala wali vala vali zara karo kar kardo do dijiye kijiye hai \
    la le il ulla irukkura irukka irukkira irukura ya ai pannu pannunga panna pannidu podu konjam \
    का की के को में से वाला वाली वाले ज़रा जरा करो कर दो दीजिए है ल ல உள்ள இருக்கிற இருக்கும் ஐ பண்ணு பண்ணுங்க போடு போடுங்க";

const VERBS_OF_A_SWITCH: &str = "switch turn put shut power set";
const ON: &str = "on enable activate chalu chaloo jala jalao चालू ऑन जला जलाओ ஆன் ஆன்பண்ணு";
const OFF: &str =
    "off disable deactivate band bandh bujha bujhao anai anaithu बंद ऑफ ऑफ़ बुझा बुझाओ ஆஃப் ஆப் அணை";
const ACTS: &str = "delete remove erase trash discard call ring phone invite follow hatao hata mita हटाओ हटा मिटा डिलीट";

/// What kind of thing it is, and which of several. "The last mail from Sam Lee" is about Sam Lee.
const KINDS: &str = "chat chats conversation mail email message contact entry row file document folder note call notifications \
    notification last latest newest oldest first new old";

/// Something that is about a room and does not stand in it. "The photo of the kitchen" can have any name.
const IS_ABOUT_IT: &str = "photo photos picture pictures image images video videos album clip recording drawing plan map recipe post \
    note notes document file folder mail email message chat group list task event appointment";

/// Opens the place where the thing is, so the order behind it is still the only one.
const OPENS: &str = "open start launch go";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Order {
    /// On or off
    pub turns: Option<bool>,
    /// To delete something, or to reach somebody
    pub acts: bool,
    pub rooms: Vec<Room>,
    /// The words that are left. They stand together, and what kind of thing it is, such as "mail", can stand before them.
    thing: Vec<String>,
    /// "The photo of the kitchen"
    is_about_it: bool,
}

/// Nothing if it says more than one plain thing.
pub(super) fn read(text: &str) -> Option<Order> {
    let mut orders = clauses(text).into_iter().filter(|words| {
        let begins = words.iter().find(|word| !is_in(SAYS_NOTHING, word));
        begins.is_some_and(|word| !is_in(OPENS, word))
    });
    let words = orders.next()?;
    match orders.next() {
        None => clause(&words),
        Some(_) => None,
    }
}

/// Whether a word of it says more than a plain order, or takes something out. In any part of what they said.
pub(super) fn says_more(text: &str) -> bool {
    let mut words = clauses(text).into_iter().flatten();
    words.any(|word| is_in(SAYS_MORE, &word))
}

/// Whether it is about switching something on or off, also if the rest of it is not understood. "On" alone says little: "click on
/// the first one".
pub(super) fn switches(text: &str) -> bool {
    clauses(text).iter().any(|words| {
        let has_verb = words.iter().any(|word| is_in(VERBS_OF_A_SWITCH, word));
        let mut left = words.iter();
        let is_switch = |word: &String| match word.as_str() {
            "on" => false,
            word => is_in(ON, word) || is_in(OFF, word),
        };
        let has_on = left.any(|word| word == "on");
        let ends_with_on = has_on && left.all(|word| is_in(SAYS_NOTHING, word));
        words.iter().any(is_switch) || has_on && (has_verb || ends_with_on)
    })
}

/// At the signs of a sentence and at "and", and without what is only kind.
fn clauses(text: &str) -> Vec<Vec<String>> {
    const ENDS: [char; 8] = ['.', ',', ';', ':', '!', '?', '।', '\n'];
    let mut all = vec![Vec::new()];
    for word in text.split_whitespace() {
        // Not within "report.pdf"
        let plain = plain_words(word);
        if matches!(
            word.to_lowercase().as_str(),
            "and" | "then" | "aur" | "और" | "&"
        ) {
            all.push(Vec::new());
            continue;
        }
        if let Some(last) = all.last_mut() {
            last.extend(plain);
        }
        if word.ends_with(ENDS) {
            all.push(Vec::new());
        }
    }
    all.iter_mut().for_each(only_the_order);
    all.retain(|words| !words.is_empty());
    all
}

/// Takes the kind words away at the beginning and at the end.
fn only_the_order(words: &mut Vec<String>) {
    let kind = KIND.map(plain_words);
    while let Some(it) = kind.iter().find(|it| words.starts_with(it)) {
        words.drain(..it.len());
    }
    while let Some(it) = kind.iter().find(|it| words.ends_with(it)) {
        words.truncate(words.len() - it.len());
    }
}

fn clause(words: &[String]) -> Option<Order> {
    let (rooms, left) = rooms::split(words);
    let mut order = Order {
        rooms,
        is_about_it: words.iter().any(|word| is_in(IS_ABOUT_IT, word)),
        ..Order::default()
    };
    let mut has_ended = false;
    for word in left {
        let turns = match word {
            Some(word) if is_in(ON, word) => Some(true),
            Some(word) if is_in(OFF, word) => Some(false),
            _ => None,
        };
        let acts = word.is_some_and(|word| is_in(ACTS, word));
        match word {
            _ if turns.is_some() => {
                if order.turns.is_some_and(|before| Some(before) != turns) {
                    return None;
                }
                order.turns = turns;
                has_ended |= !order.thing.is_empty();
            }
            _ if acts => {
                order.acts = true;
                has_ended |= !order.thing.is_empty();
            }
            Some(word) if !is_in(SAYS_NOTHING, word) && !is_in(VERBS_OF_A_SWITCH, word) => {
                if has_ended {
                    // "The chat with Sam Lee" is about Sam Lee, but "the light with the timer" is not understood.
                    if !order.name().is_empty() {
                        return None;
                    }
                    order.thing.clear();
                    has_ended = false;
                }
                order.thing.push(word.into());
            }
            _ => has_ended |= !order.thing.is_empty(),
        }
    }
    let is_one = order.turns.is_some() != order.acts;
    is_one.then_some(order)
}

impl Order {
    /// "The camera in the kitchen", but not "the photo of the kitchen"
    pub fn is_for_a_room(&self) -> bool {
        !self.rooms.is_empty() && !self.is_about_it
    }

    /// The name of somebody or something, without what kind of thing it is.
    pub fn name(&self) -> &[String] {
        let words = &self.thing;
        let begins = words.iter().position(|word| !is_in(KINDS, word));
        &words[begins.unwrap_or(words.len())..]
    }
}
