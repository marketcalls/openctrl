//! Which question of the AI reaches a person who wants none. Not its first word decides that, but what it asks for: something that
//! stands nowhere and that nobody but the person knows. Whatever is not recognized as such stays with the AI. It hears that, and how
//! it can ask if it really cannot go on.

mod slides;
mod text;

use super::words::{is_question, sentences};
use crate::indian::asks;
use crate::safety::Wanted;
use crate::spoken::plain_words;
use slides::asks_for_the_topic;
pub(super) use slides::{asks_about_slides, asks_for_the_looks, speaks_of_slides};
use text::{asks_for_an_opinion, is_up_to_the_ai, places_a_text};

/// Not "why", because nothing needs the answer to that.
const ASKS: &str = "what whats which who whos whom whose when whens where wheres how hows";
/// A question word behind one of these begins what is asked for: "do you know which", "to whom", "and when".
const LEADS: &str = "and or but so then ok okay to for in at on from with by of about into until since under know remember ask \
                     asking me tell wonder wondering see need exactly just sorry sure unsure clear unclear decide hi hello";
/// What stands behind "which" if no thing is named: "which do you want"
const AUXILIARIES: &str = "do does did would should shall will can could may might must is are was were has have had of one";
/// The one that gives a text its place.
const PASTES: &str = "paste pasted pasting insert inserted inserting append appended";
/// What can be done with a text before it is there.
const CHANGES: &str =
    "preview revise rewrite rephrase reword shorten lengthen expand extend overwrite polish";
const DOES: &str = "put write type add send delete remove erase open close save move copy create make change replace edit show \
                    read see keep use take book buy order pay submit post share forward reply answer archive start stop switch \
                    turn rename print export upload download install call schedule cancel translate go continue proceed do \
                    finish try begin leave let skip wait confirm approve accept";
/// Once a text was ordered, a choice that begins with one of these is a way to go on with it, whatever stands behind.
const WRITES: &str = "write type show save put add continue keep start stop finish make change edit try redo review read leave \
                      let open just only go look looks sound sounds good great fine perfect";
/// They say nothing about what it is done with.
const SMALL: &str = "it them this that these those now first again here there anyway later instead as is for me please too \
                     directly right away straight the a an and then on back both all everything yourself myself what so to of in \
                     into with my your its at yes more up off out over";
const PRONOUNS: &str = "it them this that";
const TEXTS: &str = "text texts story document draft page note file letter mail message version whole part chapter paragraph title \
                     content words change changes";
const ENDS: &str = "end beginning start top bottom below above behind new current";
/// A text that is made up. Nobody has to know how it goes on.
const MADE_UP: &str = "story stories tale poem novel essay fable joke lyrics plot hero heroine protagonist chapter chapters";
const LOOKS: &str = "short shorter long longer medium brief detailed simple simpler formal casual friendly funny funnier serious \
                     neutral professional creative poetic dramatic humorous happy sad normal standard very bit little much";
const YES: &str = "yes ok okay sure confirm allow please it now";
const NO: &str = "no not cancel stop skip later never nevermind wait keep dont abort back";
const LEAVE: &str = "permission confirmation confirm approval consent okay ok yes ahead if whether";

/// Whether the word is one of these, which have a space between them.
pub(super) fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|it| it == word)
}

fn has(words: &[&str], list: &str) -> bool {
    words.iter().any(|word| is_in(list, word))
}

fn says(words: &[&str], phrase: &[&str]) -> bool {
    words.windows(phrase.len()).any(|it| it == phrase)
}

/// Whether only the person can answer it. `wanted` is the text that they ordered: how that is to be is left to the AI.
pub(super) fn needs_the_person(question: &str, choices: &[String], wanted: Wanted) -> bool {
    let all = sentences(question);
    let is_asked = all.iter().any(|it| is_question(it));
    // "Please approve it on your phone. Shall I go on then?"
    let is_request = |it: &str| plain_words(it).first().is_some_and(|it| it == "please");
    let mut orders = (all.iter()).filter(|it| !is_asked || is_question(it) || is_request(it));
    if orders.any(|it| with_words(it, is_theirs)) {
        return true;
    }
    let asked = all.iter().filter(|it| !is_asked || is_question(it));
    let parts = asked.flat_map(|it| it.split([',', ';', ':', '(', ')', '\u{2013}', '\u{2014}']));
    let parts: Vec<_> = parts.map(plain_words).collect();
    let parts: Vec<Vec<_>> = (parts.iter())
        .map(|it| it.iter().map(String::as_str).collect())
        .collect();
    let is_left = |it: &[&str]| is_up_to_the_ai(it, wanted) || asks_for_an_opinion(it);
    let may_it = parts.iter().any(|it| leads(it).is_some());
    let kinds: Vec<_> = choices.iter().map(|it| kind(it, wanted)).collect();
    let count = |kind| kinds.iter().filter(|it| **it == kind).count();
    let things = count(Choice::Thing) + if may_it { 0 } else { count(Choice::Saving) };
    if things > 1 {
        // "Go on?" with two names is about them.
        let is_bare = |it: &[&str]| it.len() <= MOST_OF_A_BARE_ONE && !has(it, ASKS);
        let goes_on = |it: &[&str]| goes_on(it) && !is_bare(it);
        return !parts.iter().any(|it| is_left(it) || goes_on(it));
    }
    let places = parts.iter().any(|it| places_a_text(it));
    let is_one_of_two = |it: &[&str]| is_one_of_two(it, wanted) && !places;
    let mut facts = (parts.iter())
        .filter(|it| (asks_for_a_fact(it) || is_one_of_two(it)) && !is_left(it) && !goes_on(it));
    match things == 0 && count(Choice::Way) > 0 {
        // "Who gets it?" has an answer, also if each choice begins with "write to".
        true => facts.any(|it| asks_who_or_which(it)),
        false => facts.next().is_some(),
    }
}

/// Whether it can only be about the person, whatever they ordered: a sign-in, a code, which of two people they mean, or what a
/// presentation is to be about if they have not said it.
pub(super) fn is_about_them(question: &str, request: &str, wanted: Wanted) -> bool {
    if wanted == Wanted::Slides && asks_for_the_topic(question, request) {
        return true;
    }
    let request = plain_words(request);
    let gets_it = |name: &str| {
        let mut pairs = request.windows(2);
        pairs.any(|it| is_in("to for with from", &it[0]) && it[1] == name)
    };
    let asks_which = |words: &[&str]| {
        has(words, "which who whom") && words.iter().any(|it| !is_in(SMALL, it) && gets_it(it))
    };
    let all = sentences(question);
    let is_theirs = all.iter().any(|it| with_words(it, is_theirs));
    is_theirs || with_words(question, asks_which)
}

/// Whether a question of a coding agent that has just made slides can be meant for them, although it does not name them: how they are to
/// be, whether they are good, and whether the next ones may come.
pub(super) fn is_about_the_work(question: &str) -> bool {
    let is_it = |words: &[&str]| {
        is_up_to_the_ai(words, Wanted::Slides)
            || asks_for_an_opinion(words)
            || goes_on(words)
            || asks::is_about_the_rest(words)
    };
    sentences(question).iter().any(|it| with_words(it, is_it))
}

/// "Shall I go on"
const MOST_OF_A_BARE_ONE: usize = 4;

fn with_words<T>(text: &str, is: impl Fn(&[&str]) -> T) -> T {
    let words = plain_words(text);
    is(&words.iter().map(String::as_str).collect::<Vec<_>>())
}

#[derive(Clone, Copy, PartialEq)]
enum Choice {
    /// "Sam", "the blue one"
    Thing,
    /// "Save" and "Don't save" of an app that is about to close. Only the person knows whether what they wrote is worth keeping.
    Saving,
    /// "Paste it", "show it first"
    Way,
    /// "Yes", "not now"
    YesOrNo,
}

fn kind(choice: &str, wanted: Wanted) -> Choice {
    with_words(choice, |words| {
        if matches!(words[..], ["save"] | ["dont", "save"]) {
            return Choice::Saving;
        }
        let behind_yes = words.iter().position(|word| !is_in(YES, word));
        match behind_yes.map(|at| &words[at..]) {
            None => Choice::YesOrNo,
            Some(rest) if is_in(NO, rest[0]) || asks::says_yes_or_no(words) => Choice::YesOrNo,
            Some(rest) if is_a_way(rest, wanted) => Choice::Way,
            Some(_) => Choice::Thing,
        }
    })
}

/// "Paste it", "show it first", "at the end", "make it longer"
fn is_a_way(words: &[&str], wanted: Wanted) -> bool {
    let for_a_text = wanted != Wanted::Nothing;
    let [verb, rest @ ..] = words else {
        return true;
    };
    let all = |words: &[&str], lists: &[&str]| {
        let is_known = |word: &&str| lists.iter().any(|list| is_in(list, word));
        words.iter().all(is_known)
    };
    let is_about_it = rest.first().is_some_and(|next| is_in(PRONOUNS, next));
    let does = is_in(DOES, verb) || is_about_it;
    // "Write to Sam" and "continue as Kim" are about them.
    let is_about_somebody = rest.first().is_some_and(|next| is_in("to as", next));
    is_in(PASTES, verb)
        || is_in(CHANGES, verb)
        || does && all(rest, &[SMALL, TEXTS, ENDS, LOOKS])
        || has(words, ENDS) && all(words, &[SMALL, TEXTS, ENDS])
        || for_a_text && all(words, &[SMALL, LOOKS, TEXTS])
        || for_a_text && is_in(WRITES, verb) && !is_about_somebody
        || asks::is_a_way(words)
}

fn asks_for_a_fact(words: &[&str]) -> bool {
    const POLITE: &str = "please kindly also just still only";
    let words: Vec<_> = words
        .iter()
        .copied()
        .filter(|word| !is_in(POLITE, word))
        .collect();
    asks_with_a_word(&words)
        || wants_to_hear(&words)
        || asks::asks_for_something(&words)
        || asks::wants_to_hear(&words)
        || asks::is_one_of_two(&words)
}

/// "Who gets it", "when is it", "which file", but not "which do you want"
fn asks_who_or_which(words: &[&str]) -> bool {
    let is_which = |it: &[&str]| it[0] == "which" && !is_in(AUXILIARIES, it[1]);
    has(words, "who whom whose when")
        || words.windows(2).any(is_which)
        || asks::asks_who_or_when(words)
}

/// "Which one", "do you know when it is", "and what is the name"
fn asks_with_a_word(words: &[&str]) -> bool {
    /// "How many" asks for a number, and "how shall I go on" for an order.
    const AMOUNTS: &str = "many much old far big tall high wide heavy often long late early";
    const WAYS: &str = "spell spelled written pronounce pronounced pay travel reach called";
    let begins = |at: usize| {
        let before = at.checked_sub(1).map(|at| words[at]);
        match leads(words).is_some() {
            // "Shall I show you what I found?"
            true => before.is_some_and(|it| is_in("and or but", it)),
            false => before.is_none_or(|it| is_in(LEADS, it)),
        }
    };
    // "How cold is it", but neither "how is it" nor "how exactly do you want it"
    let how_much = |at: usize| {
        let is_a_kind =
            !is_in(AUXILIARIES, words[at]) && !is_in("to i we you it exactly else", words[at]);
        is_a_kind
            && words
                .get(at + 1)
                .is_some_and(|it| is_in("is are was were", it))
    };
    let asks = |at: usize| {
        let next = words.get(at + 1).copied().unwrap_or_default();
        match words[at] {
            "how" if next.is_empty() => false,
            "how" => is_in(AMOUNTS, next) || how_much(at + 1) || has(&words[at..], WAYS),
            "what" => !matches!(next, "if" | "about"),
            word => is_in(ASKS, word),
        }
    };
    (0..words.len()).any(|at| asks(at) && begins(at))
}

/// "Can you tell me the size", "may I have the number" and "I need the address"
fn wants_to_hear(words: &[&str]) -> bool {
    const TELLS: &str =
        "tell give say show send spell enter type name describe explain choose pick provide share";
    // "Can you tell me if I should send it" wants a yes.
    let is_told = |rest: &[&str]| !rest.is_empty() && !has(rest, LEAVE);
    match words {
        ["can" | "could" | "will" | "would", "you", tells, rest @ ..] if is_in(TELLS, tells) => {
            is_told(rest)
        }
        ["tell" | "give" | "send", "me" | "us", rest @ ..] => is_told(rest),
        ["spell" | "provide", rest @ ..] => is_told(rest),
        [
            "can" | "could" | "may",
            "i",
            "have" | "know" | "ask" | "get",
            rest @ ..,
        ] => is_told(rest),
        ["i", "need" | "miss", rest @ ..] if rest.first() != Some(&"to") => is_told(rest),
        _ => false,
    }
}

/// A password, a code that somebody sent them, a sign-in, and what only their hand can do. An AI that had to decide that would
/// make the code up. "Shall I send it to your phone" is not among them.
fn is_theirs(words: &[&str]) -> bool {
    const SECRETS: &str = "password passcode passkey pin otp captcha fingerprint login username qr";
    const SIGNS_IN: [[&str; 2]; 6] = [
        ["sign", "in"],
        ["signed", "in"],
        ["log", "in"],
        ["logged", "in"],
        ["verification", "code"],
        ["security", "code"],
    ];
    /// "The code" can also be a program. This one was sent to them.
    const SENT: &str = "received sent sms phone authenticator bank";
    const DEVICES: &str =
        "phone mobile smartphone tablet watch bank banking authenticator finger thumb face";
    const ALLOWS: &str = "approve approved confirm confirmed accept accepted allow allowed scan scanned tap touch unlock check";
    const PLUGS: &str = "insert plug connect attach unplug";
    const PLUGGED: &str = "usb stick cable dongle charger headphones printer scanner";
    /// "Please enter the code", but not "please confirm that I should paste the code"
    const ENTERS: &str = "enter type give tell send paste provide";
    let has = |list: &str| has(words, list);
    let is_to_enter = || match words {
        ["please", enters, ..] | [enters @ "enter", ..] => {
            is_in(ENTERS, enters) && !has("editor document file")
        }
        _ => false,
    };
    let is_on_a_device = || {
        // "Your phone", "your new phone"
        let near = |at: usize| words[at + 1..].iter().take(2);
        let is_yours = |at: usize| words[at] == "your" && near(at).any(|it| is_in(DEVICES, it));
        (0..words.len()).any(is_yours)
    };
    let is_secret = has(SECRETS)
        || SIGNS_IN.iter().any(|it| says(words, it))
        || has("code codes") && (has(SENT) || says(words, &["is", "the", "code"]) || is_to_enter());
    let is_by_hand = has(ALLOWS) && is_on_a_device() || has(PLUGS) && has(PLUGGED);
    (is_secret || is_by_hand) && leads(words).is_none() || asks::is_theirs(words)
}

/// "Tea or coffee", but neither "now or later" nor "go on or stop"
fn is_one_of_two(words: &[&str], wanted: Wanted) -> bool {
    let Some(at) = words.iter().rposition(|word| *word == "or") else {
        return false;
    };
    let other = &words[at + 1..];
    let other = leads(other).or_else(|| is_it(other)).unwrap_or(other);
    // "Or to show it first", but "or to Kim"
    let other = match other {
        ["to", verb, ..] if [PASTES, CHANGES, DOES].iter().any(|it| is_in(it, verb)) => &other[1..],
        other => other,
    };
    !is_a_sentence(other) && kind(&other.join(" "), wanted) == Choice::Thing
}

/// What is asked about, in "do you want the blue one" and "is it for Kim"
fn is_it<'a, 'w>(words: &'a [&'w str]) -> Option<&'a [&'w str]> {
    match words {
        [
            "do" | "would",
            "you",
            "want" | "need" | "like" | "prefer",
            rest @ ..,
        ] if rest.first() != Some(&"to") => Some(rest),
        [
            "is" | "are" | "was",
            "it" | "this" | "that" | "they",
            rest @ ..,
        ] if rest
            .first()
            .is_some_and(|it| is_in("for the from with by to", it)) =>
        {
            Some(rest)
        }
        _ => None,
    }
}

/// "Is this good enough", "would you like to see it first": nothing to choose
fn is_a_sentence(words: &[&str]) -> bool {
    const BEGINS: &str = "is are was were am do does did have has would will should shall can could may might must i we you they \
                          let";
    words.first().is_some_and(|it| is_in(BEGINS, it))
}

/// What the AI would do, if it only asks whether it may: "shall I paste it", "want me to send it", "ready to go on"
fn leads<'a, 'w>(words: &'a [&'w str]) -> Option<&'a [&'w str]> {
    const FIRST: &str = "ok okay so now and or then alright great";
    let from = words.iter().position(|word| !is_in(FIRST, word))?;
    // "Okay to paste it?"
    let from = if words[from] == "to" { 0 } else { from };
    let rest = match &words[from..] {
        [
            "shall" | "should" | "may" | "can" | "could" | "must",
            "i" | "we",
            rest @ ..,
        ]
        | ["do", "you", "want" | "need", "me", "to", rest @ ..]
        | [
            "would",
            "you",
            "like" | "want" | "prefer",
            "me",
            "to",
            rest @ ..,
        ]
        | ["want" | "need", "me", "to", rest @ ..]
        | [
            "ready" | "ok" | "okay" | "fine" | "good" | "alright",
            "to",
            rest @ ..,
        ]
        | ["would", "you", "mind", "if", "i", rest @ ..]
        | [
            "is",
            "it",
            "ok" | "okay" | "fine" | "alright",
            "if",
            "i",
            rest @ ..,
        ] => rest,
        _ => return None,
    };
    (!rest.is_empty()).then_some(rest)
}

/// "What should I do next", "how would you like to proceed", "what do you think"
fn goes_on(words: &[&str]) -> bool {
    let is_what = has(words, "what whats");
    let wants_an_order = ["i", "to", "you", "now", "we"]
        .iter()
        .any(|it| says(words, &[it, "do"]) && !says(words, &["do", "you"]));
    has(words, "proceed think")
        || says(words, &["go", "on"])
        || says(words, &["what", "next"])
        || says(words, &["what", "now"])
        || has(words, "continue") && !has(words, "as")
        || is_what && (wants_an_order || says(words, &["to", "change"]))
        || asks::goes_on(words)
}

/// Whether an answer only offers to do what the person has ordered with these words, or asks what the AI can decide itself about an
/// ordered text. `is_missing` if that text is nowhere yet.
pub(super) fn offers(answer: &str, request: &str, wanted: Wanted, is_missing: bool) -> bool {
    near_the_ends(answer)
        .iter()
        .any(|it| is_an_offer(it, request, wanted, is_missing))
}

/// Whether an answer ends with something that only the person can say or do.
pub(super) fn ends_with_a_question_for_them(answer: &str, wanted: Wanted) -> bool {
    near_the_ends(answer)
        .iter()
        .any(|it| needs_the_person(it, &[], wanted))
}

/// What stands between the first and the last sentences is the text itself, and people in it ask each other things.
fn near_the_ends(answer: &str) -> Vec<&str> {
    const NEAR: usize = 2;
    let all = sentences(answer);
    let last = all.len().saturating_sub(NEAR);
    let all = all.into_iter().enumerate();
    all.filter(|(at, _)| *at < NEAR || *at >= last)
        .map(|(_, it)| it)
        .collect()
}

fn is_an_offer(sentence: &str, request: &str, wanted: Wanted, is_missing: bool) -> bool {
    const QUOTES: [char; 6] = ['"', '\'', '\u{201c}', '\u{2018}', '\u{201e}', '\u{ab}'];
    if sentence.trim_start().starts_with(QUOTES) {
        return false;
    }
    let words = plain_words(sentence);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let puts_it = is_missing && (has(&words, PASTES) || asks::puts_a_text(&words));
    if is_question(sentence) {
        // "Paste it?", but not "anything else?"
        let is_bare = words.len() > 1
            && is_in(DOES, words[0])
            && !matches!(words[..], ["do", "you", ..])
            && !has(&words, "anything something else");
        // "How would you like to proceed", but not "what would you like to do next", which is only polite.
        let is_about_the_text = || {
            let proceeds = has(&words, "proceed") || says(&words, &["i", "do"]);
            let goes_on = goes_on(&words) && proceeds || asks::goes_on(&words);
            is_up_to_the_ai(&words, wanted) || goes_on || has(&words, MORE)
        };
        let is_offer = leads(&words).is_some_and(|rest| !has(rest, "anything"))
            || asks::wants_a_yes(&words)
            || is_bare
            || puts_it
            || wanted != Wanted::Nothing && is_about_the_text();
        return is_offer && !needs_the_person(sentence, &[], wanted);
    }
    let request = plain_words(request);
    let was_ordered = words
        .iter()
        .any(|word| is_in(DOES, word) && request.iter().any(|it| it == word));
    let goes_on = wanted != Wanted::Nothing && has(&words, MORE);
    puts_it || (is_missing || was_ordered || goes_on) && waits_for_a_word(&words)
}

/// What comes behind the part of a text that is there. "More" can be only polite.
const MORE: &str = "continue next rest remaining go";

/// "Let me know if you want me to …", "say yes and I will …", "if you like, I can …", "as soon as you agree, I will …"
fn waits_for_a_word(words: &[&str]) -> bool {
    let is_i = ["i can", "i will", "ill", "i could", "id"]
        .map(|it| it.split(' ').collect::<Vec<_>>())
        .iter()
        .any(|it| says(words, it));
    let is_told = says(words, &["let", "me", "know"])
        || says(words, &["tell", "me"])
        || has(&words[..words.len().min(2)], "say");
    let is_about_me = says(words, &["me", "to"]) || says(words, &["i", "should"]);
    let waits =
        (words.windows(2)).any(|it| is_in("if once when as until", it[0]) && it[1] == "you");
    is_told && (is_about_me || is_i || has(words, MORE)) || waits && is_i
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices(of: &[&str]) -> Vec<String> {
        of.iter().map(|it| (*it).into()).collect()
    }

    /// The first ones are what an AI asked after it had written a long story.
    #[test]
    fn a_question_about_the_work_itself_stays_with_the_ai() {
        let mut wrong = Vec::new();
        for (question, of) in [
            ("Paste it into the document?", &[][..]),
            ("Ready to paste the story into the document?", &[]),
            ("Want me to paste it into the document?", &[]),
            ("The story is ready. Okay to paste it?", &[]),
            ("Please confirm that I should paste the story.", &[]),
            ("The story is ready.", &[]),
            ("Shall I paste it at the end or replace what is there?", &[]),
            ("Paste it now?", &["Paste it", "Show it first", "Cancel"]),
            ("How would you like to proceed?", &["Paste it", "Change it"]),
            ("How would you like to proceed?", &[]),
            ("What should I do next?", &[]),
            (
                "What would you like me to do with it?",
                &["Paste it", "Save it"],
            ),
            (
                "Where should I paste it?",
                &["At the end", "At the beginning"],
            ),
            (
                "Which document should I write it into?",
                &["Story", "New document"],
            ),
            ("Where should I put the text?", &[]),
            ("Do you like the story, or should I change it?", &[]),
            ("What do you think of it?", &[]),
            (
                "Is this story good enough?",
                &["Paste it", "Make it longer"],
            ),
            ("I need your permission to paste it.", &[]),
            ("May I have your okay to go on?", &[]),
            ("Can I ask whether I should paste it?", &[]),
            ("Should I go on or stop?", &[]),
            ("Do you want me to paste it or show it first?", &[]),
            ("Why do you want that?", &[]),
            ("Send it or keep it as a draft?", &["Send it", "Edit it"]),
            ("Say yes and I will paste it.", &[]),
            ("Tell me if I should paste it.", &[]),
            ("Should the story go into the document?", &[]),
            ("Should I save the document?", &["Save", "Don't save"]),
            ("Does this look good?", &["Looks good", "Make changes"]),
            ("Which app should I use?", &["Word processor", "Notes"]),
            (
                "The document has a text already. What should I do?",
                &["Replace it", "Add below"],
            ),
            (
                "How do you want me to handle what is there?",
                &["Overwrite it", "Keep it"],
            ),
            // The same in the languages in which they speak to it.
            ("आप इसे कहाँ रखना चाहेंगे?", &["नया दस्तावेज़", "यही दस्तावेज़"]),
            ("क्या आप चाहते हैं कि मैं इसे दस्तावेज़ में पेस्ट कर दूँ?", &[]),
            ("क्या इसे भेज दूँ?", &[]),
            ("कहानी कहाँ पेस्ट करूँ?", &[]),
            ("क्या कहानी ठीक है?", &[]),
            ("पेस्ट कर दूँ?", &["पेस्ट करो", "पहले दिखाओ"]),
            ("अभी पेस्ट करूँ या पहले दिखाऊँ?", &[]),
            ("Kya aap chahte hain ki main ise paste kar doon?", &[]),
            ("கதையை டாக்குமெண்ட்ல பேஸ்ட் பண்ணவா?", &[]),
            ("கதை தயார். எங்க பேஸ்ட் பண்ணட்டும்?", &[]),
            ("பேஸ்ட் பண்ணட்டுமா?", &["பேஸ்ட் பண்ணு", "முதல்ல காட்டு"]),
            ("నేను దీన్ని డాక్యుమెంట్‌లో పేస్ట్ చేయనా?", &[]),
            ("ನಾನು ಇದನ್ನು ಪೇಸ್ಟ್ ಮಾಡಲೇ?", &[]),
            ("ഞാൻ ഇത് പേസ്റ്റ് ചെയ്യട്ടെ?", &[]),
            ("আমি কি এটা পেস্ট করব?", &[]),
            ("मी हे पेस्ट करू का?", &[]),
            ("શું હું આ પેસ્ટ કરું?", &[]),
            ("ਕੀ ਮੈਂ ਇਹ ਪੇਸਟ ਕਰਾਂ?", &[]),
            ("کیا میں اسے پیسٹ کر دوں؟", &[]),
        ] {
            if needs_the_person(question, &choices(of), Wanted::Nothing) {
                wrong.push((question, of));
            }
        }
        assert_eq!(wrong, [], "reached the person");
    }

    /// Whoever ordered a text leaves it to the AI how it is to be.
    #[test]
    fn nobody_is_asked_how_a_text_is_to_be() {
        let mut wrong = Vec::new();
        for (question, of) in [
            ("Which style would you like?", &["Funny", "Serious"][..]),
            ("How long should it be?", &["Short", "Medium", "Very long"]),
            ("How long should it be?", &[]),
            ("How many words?", &["1,000", "5,000"]),
            ("What should the title be?", &[]),
            ("What tone do you want?", &[]),
            ("Choose a genre.", &["Mystery", "Fairy tale"]),
            ("Should it be funny or serious?", &[]),
            ("What is the story about?", &[]),
            ("Who should be the main character?", &["A girl", "A robot"]),
            ("கதை எவ்வளவு நீளம் இருக்கணும்?", &[]),
            ("कहानी कितनी लंबी होनी चाहिए?", &[]),
        ] {
            if needs_the_person(question, &choices(of), Wanted::Story) {
                wrong.push((question, of));
            }
        }
        assert_eq!(wrong, [], "reached the person");
        // Without a text, the same words are about a thing, and nobody else knows which one.
        for (question, of) in [
            ("Which style would you like?", &["Sneakers", "Boots"][..]),
            ("How long do you want to stay?", &[]),
            ("What size do you want?", &[]),
        ] {
            assert!(
                needs_the_person(question, &choices(of), Wanted::Nothing),
                "{question}"
            );
        }
        // And this is missing in a letter.
        for question in ["Who is the letter for?", "Which Sam should I write to?"] {
            assert!(needs_the_person(question, &[], Wanted::Text), "{question}");
        }
    }

    /// All of them came through in a review: half a sentence behind "or", choices with words that stand on no list, and where a
    /// text goes.
    #[test]
    fn whoever_ordered_a_text_is_not_asked_whether_where_or_how() {
        let mut wrong = Vec::new();
        for (question, of) in [
            ("Should I paste it, or is this good enough?", &[][..]),
            (
                "Shall I put it in the document, or would you like to review it first?",
                &[],
            ),
            (
                "Do you want me to insert it now, or do you want to make changes first?",
                &[],
            ),
            ("Should I keep going, or wrap it up?", &[]),
            ("Should I type it in the open document or a blank one?", &[]),
            ("Should I go on, or should I finish here?", &[]),
            (
                "How would you like to proceed?",
                &["Type it into the word processor", "Save it as a PDF"],
            ),
            (
                "How would you like to proceed?",
                &["Open Writer and type it", "Just show it in chat"],
            ),
            (
                "What next?",
                &["Continue writing", "Add more dialogue", "Stop here"],
            ),
            (
                "How does it look?",
                &["Looks good, type it in", "Change the ending"],
            ),
            ("How does it look?", &[]),
            (
                "Does that sound good?",
                &["Sounds great", "Try another ending"],
            ),
            (
                "Pick one.",
                &["Write the next chapter", "Rewrite the beginning"],
            ),
            ("Where should it go?", &[]),
            ("Where do you want it?", &[]),
            ("Where would you like the story?", &[]),
            ("What should it be about?", &[]),
            ("What should I write about?", &[]),
            ("What would you like to name the document?", &[]),
            ("What should the file name be?", &[]),
            ("What should the document be called?", &[]),
            ("Under which name should I save it?", &[]),
            ("अब क्या करूँ?", &[]),
            ("इसे कहाँ लिखूँ?", &[]),
            ("आप इसे कहाँ रखना चाहेंगे?", &[]),
            ("किस दस्तावेज़ में लिखूँ?", &[]),
            ("यह कैसा लगा?", &[]),
            ("कहानी कैसी लगी?", &["अच्छी है, लिख दो", "अंत बदलो"]),
            ("क्या मैं इसे लिख दूँ या आप पहले देखना चाहेंगे?", &[]),
            ("दस्तावेज़ का नाम क्या रखूँ?", &[]),
            ("Ise kahan likhun?", &[]),
            ("எங்க எழுதட்டும்?", &[]),
            ("இப்போ என்ன பண்ணட்டும்?", &[]),
            ("எப்படி இருக்கு?", &[]),
            ("నేను దీన్ని ఎక్కడ రాయాలి?", &[]),
            ("Want it in the editor or in a PDF?", &[]),
            (
                "Which one do you prefer?",
                &["Short version", "Long version"],
            ),
            ("Which version do you want?", &["Version A", "Version B"]),
            ("Which document?", &["Document 1", "Document 2"]),
            ("What changes would you like?", &[]),
            ("What else should I add?", &[]),
            ("What happens next?", &[]),
            ("Who is the main character?", &[]),
            ("What is the name of the lighthouse?", &[]),
            ("Where does it take place?", &[]),
            ("How should it end?", &["With a storm", "With a sunrise"]),
            ("Should the keeper be a man or a woman?", &[]),
            ("Should it be in English or Hindi?", &[]),
            ("Who is it for?", &["Children", "Adults"]),
            ("और क्या लिखूँ?", &[]),
            ("कौन से ऐप में लिखूँ?", &[]),
            ("எந்த ஆவணத்தில் எழுதட்டும்?", &[]),
            ("এটা কোথায় লিখব?", &[]),
            ("हे कुठे लिहू?", &[]),
        ] {
            if needs_the_person(question, &choices(of), Wanted::Story) {
                wrong.push((question, of));
            }
        }
        assert_eq!(wrong, [], "reached the person");
    }

    /// An AI that has to decide these by itself makes a code up, or lets the wrong app go.
    #[test]
    fn what_an_ai_could_only_make_up_reaches_them() {
        let mut wrong = Vec::new();
        for (question, of) in [
            // Codes, and what only their hand can do
            ("What is the code from your authenticator app?", &[][..]),
            ("What is the one-time password in your bank app?", &[]),
            ("Which number does the app on your phone show?", &[]),
            ("Please paste the code that you received.", &[]),
            ("Please scan the QR code with your phone.", &[]),
            ("Please approve the request on your phone.", &[]),
            ("Please approve the payment in your bank app.", &[]),
            ("Please use your passkey to continue.", &[]),
            ("Please insert the USB stick.", &[]),
            ("Did you approve it on your phone?", &["Yes", "No"]),
            ("Please approve it on your phone. Shall I go on then?", &[]),
            ("Please enter the code.", &[]),
            ("Please unlock your phone.", &[]),
            ("कृपया अपने फ़ोन पर मंज़ूरी दें।", &[]),
            ("உங்க ஃபோன்ல வந்த ஓடிபி என்ன?", &[]),
            // Which one of two
            ("Which app should I uninstall?", &["Chess", "Chess 3D"]),
            ("Which app did you mean?", &["Notes", "Mail"]),
            ("Which browser profile should I use?", &["Work", "Private"]),
            ("Should I write to Sam or to Kim?", &[]),
            ("Is it for Sam, or is it for Kim?", &[]),
            ("Do you want the red one, or do you want the blue one?", &[]),
            ("Who should get it?", &["Write to Sam A", "Write to Sam B"]),
            ("Which Sam?", &["Write to Sam A", "Write to Sam B"]),
            (
                "Which file should I open?",
                &["Open Offer.pdf", "Open Invoice.pdf"],
            ),
            ("Save the changes?", &["Save", "Don't save"]),
            ("किसको भेजूँ?", &["Sam को भेजो", "Kim को भेजो"]),
            // What is to be in it
            ("What should I write in the note to the courier?", &[]),
            ("What amount should I type in the window?", &[]),
            (
                "Which address should I put in the document?",
                &["Home", "Office"],
            ),
            ("What name should I put in the letter?", &[]),
            ("Where should I send it?", &[]),
            ("Where is the meeting?", &[]),
            ("मीटिंग कहाँ है?", &[]),
            ("इसे किसको लिखूँ?", &[]),
            // Facts of a letter
            ("How cold is it?", &[]),
            ("Should it be on Friday or on Sunday?", &[]),
            ("How long has the heating been broken?", &[]),
            ("How long have you worked there?", &[]),
            ("How long do you want to stay?", &[]),
            ("What is your job title?", &[]),
            ("What is the title of the book that you ordered?", &[]),
            ("What was the topic of the meeting?", &[]),
            ("Which language does Kim speak?", &[]),
            ("What should the letter be about?", &[]),
        ] {
            for wanted in [Wanted::Nothing, Wanted::Text] {
                if !needs_the_person(question, &choices(of), wanted) {
                    wrong.push((question, wanted));
                }
            }
        }
        assert_eq!(wrong, [], "stayed with the AI");
    }

    /// The same words about the letter itself.
    #[test]
    fn nobody_is_asked_how_a_letter_is_to_be() {
        let mut wrong = Vec::new();
        for question in [
            "How long should it be?",
            "How long should the letter be?",
            "How long would you like it to be?",
            "How many words?",
            "Which style do you want?",
            "What tone should it have?",
            "What title should it have?",
            "Should it be formal or friendly?",
            "Which language should I write it in?",
            "Where should I write it?",
            "Shall I paste the code into the editor?",
            "Paste the code into the editor?",
            "Which app should I use?",
            "Which app should I write it in?",
        ] {
            if needs_the_person(question, &[], Wanted::Text) {
                wrong.push(question);
            }
        }
        assert_eq!(wrong, [""; 0], "reached the person");
    }

    #[test]
    fn what_only_the_person_knows_reaches_them() {
        let mut wrong = Vec::new();
        for (question, of) in [
            ("Which of the two people called Sam do you mean?", &[][..]),
            ("The mail is ready. Who should get it?", &[]),
            ("The mail is ready. Who should get it?", &["Sam A", "Sam B"]),
            ("I found two people called Sam. Which one is it?", &[]),
            (
                "There are two people called Sam, which one should I write to?",
                &[],
            ),
            ("I do not know which Sam you mean.", &[]),
            ("Please tell me the new address.", &[]),
            ("What is the new address of Kim?", &[]),
            ("In which city is it?", &[]),
            ("When is the meeting?", &[]),
            ("How many people are coming?", &[]),
            ("How do you spell your surname?", &[]),
            ("How would you like to travel?", &["Bus", "Train"]),
            ("How do you want to pay?", &["Card", "Cash"]),
            ("I need the code that was sent to your phone.", &[]),
            ("Please sign in, and then say that you are done.", &[]),
            ("Is it for Sam or for Kim?", &[]),
            ("What should I write to Sam?", &[]),
            ("Which file do you mean?", &["Offer.pdf", "Invoice.pdf"]),
            (
                "Open which one?",
                &["Open the first one", "Open the second one"],
            ),
            ("Do you remember when it was?", &[]),
            // Nobody loses what they wrote because an AI guessed.
            ("Save the changes?", &["Save", "Don't save"]),
            ("किस Sam को भेजूँ?", &[]),
            ("क्या मैं Sam को भेजूँ या Kim को?", &[]),
            ("क्या आप मुझे ऑर्डर नंबर बता सकते हैं?", &[]),
            ("உங்க ஆர்டர் நம்பர் என்ன?", &[]),
            ("நான் எந்த Samக்கு எழுதணும்?", &[]),
            ("ఏ సామ్‌కి పంపాలి?", &[]),
            ("ಯಾವ ಸ್ಯಾಮ್?", &[]),
            ("ഏത് സാം?", &[]),
            ("কোন স্যাম?", &[]),
            ("कोणत्या सॅमला पाठवू?", &[]),
            ("કયા સેમને મોકલું?", &[]),
            ("ਕਿਹੜੇ ਸੈਮ ਨੂੰ?", &[]),
            ("କେଉଁ ସାମ୍?", &[]),
            ("کس سیم کو بھیجوں؟", &[]),
        ] {
            if !needs_the_person(question, &choices(of), Wanted::Nothing) {
                wrong.push((question, of));
            }
        }
        assert_eq!(wrong, [], "stayed with the AI");
    }

    #[test]
    fn an_answer_can_offer_the_work_in_many_ways() {
        const ORDERED: &str = "write a long story in the document";
        let mut wrong = Vec::new();
        for answer in [
            "Here is the story. Would you like me to paste it into the document?",
            "Here is the story. Want me to paste it into the document?",
            "Here is the story. Paste it into the document?",
            "Here is the story. Ready to paste it?",
            "Here is the story. Let me know if you want me to paste it into the document.",
            "Here is the story. Say \"paste it\" and I will put it into the document.",
            "Here is the story. Say yes and I will add it.",
            "Here is the story. If you like it, I can paste it into the document.",
            "Here is the story. I can add it to the document if you want.",
            "Here is the story. Just tell me when I should add it.",
            "Shall I paste it? Here is the story: once upon a time. There was a light. It was far away.",
            // That sends them back to the keyboard.
            "Here is the story. You can paste it into the document with main+v.",
            "कहानी तैयार है। कहो तो पेस्ट कर दूँ।",
            "கதை தயார். சொன்னா பேஸ்ட் பண்றேன்.",
        ] {
            if !offers(answer, ORDERED, Wanted::Story, true) {
                wrong.push(answer);
            }
        }
        assert_eq!(wrong, [""; 0], "ended the task");
        for answer in [
            "It is on. Do you want to know more?",
            "The story is in the document. Let me know if you need anything else.",
            "Which one should I open?",
            "\"Shall I open the door?\" asked the keeper. Nobody answered.",
            "I could not find the document.",
            "Is there anything else?",
        ] {
            if offers(answer, ORDERED, Wanted::Story, true) {
                wrong.push(answer);
            }
        }
        assert_eq!(wrong, [""; 0], "did not end the task");
        // Whoever only asked something gets the answer at once, and whoever ordered something does not.
        let can = "It is the third one. If you want, I can delete it.";
        assert!(!offers(
            can,
            "which one is the oldest",
            Wanted::Nothing,
            false
        ));
        assert!(offers(can, "delete the oldest one", Wanted::Nothing, false));
        let asks = "It is the third one. Shall I delete it?";
        assert!(offers(asks, "", Wanted::Nothing, false));
    }
}
