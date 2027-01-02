//! Words that nobody can know beforehand: names of things in the picture, and texts that are to be written. Nobody says where they
//! end, so they end where something known begins: "in white", "next to it", or the next order.

use super::about::begins_with_a_verb;
use super::amount::count;
use super::phrase::Phrase;
use super::reading::{Joint, joint, reads_on, without_joint};
use super::words::Mark;

/// Whether everything from here on is known, up to the end of the order.
pub(super) type Ends<'e> = &'e dyn Fn(Phrase) -> bool;

/// A name on a button or a label. What is longer was probably not meant as one.
const LONGEST_NAME: usize = 8;

/// A name with one of these is no name, or somebody has to look where that is: "the button below the form".
const NO_NAME: &str = "it|them|me|him|her|us|and|then|or|but|except|not|dont|never|if|when|until|unless|while|because|instead|\
    which|who|where|how|why|below|beneath|under|underneath|above|between|around|behind|beside|next|near|on|onto|from|left|\
    right|top|bottom|middle|center|centre|corner|same|another|as|than|with|without|so|lets|like|looks|were|was|is|are|\
    everything|anything|something|everywhere|whatever|other|rest|what|whats|all|every|each|any|one|ones|most|least|best|says|\
    saying|first|second|third|last|next|previous|twice|important|interesting|relevant|background|foreground|in a|in an|in the|\
    a little|a bit|very|slightly|strongly|part|parts|thing|things|stuff|my|mine";

/// Up to where the order goes on. Without its article, which stands in no picture.
pub(super) fn name<'a>(p: &mut Phrase<'a>, ends: Ends) -> Option<&'a str> {
    let article = *p;
    p.skip("the|a|an|this|that|these|those");
    // In "a, b and c" it is a name itself.
    let has_mark = p.mark_before() != Mark::Nothing;
    let is_name =
        article.plain() == "a" && has_mark || article.begins_large() && (has_mark || p.is_empty());
    if p.at > article.at && is_name {
        *p = article;
    }
    // "The word top" is surely a name, and stands there without "word".
    let mut behind = *p;
    let is_word = !p.begins_large()
        && behind.eat("word|words")
        && !behind.is_empty()
        && behind.mark_before() == Mark::Nothing;
    if is_word {
        *p = behind;
    }
    let begin = *p;
    if p.word()?.is_quoted() {
        p.at += 1;
        return ends(*p).then(|| begin.until(begin.at + 1).said());
    }
    // "Number 5" is a mark, also where no mark can stand.
    if p.read(|p| p.eat("number|numbers").then(|| count(p)).flatten())
        .is_some()
    {
        return None;
    }
    for length in 1..=LONGEST_NAME {
        let word = p.word()?;
        let is_certain = p.begins_large() || is_word && length == 1;
        let is_known = p.begins(NO_NAME) && !is_certain;
        if is_known || word.is_quoted() || word.plain.is_empty() {
            return None;
        }
        p.at += 1;
        if ends(*p) {
            return Some(begin.until(begin.at + length).said());
        }
        // The words behind it are an order of their own.
        if p.is_empty() || joint(*p) != Joint::Nothing && reads_on(*p) {
            return None;
        }
    }
    None
}

/// The name that somebody gives to a file or to a style. It can hold any word, but no second order.
pub(super) fn title<'a>(p: &mut Phrase<'a>, ends: Ends) -> Option<&'a str> {
    let begin = *p;
    while !p.is_empty() {
        p.at += 1;
        if ends(*p) {
            return Some(begin.until(p.at).said());
        }
        if joint(*p) != Joint::Nothing && reads_on(*p) {
            return None;
        }
    }
    None
}

/// What is to stand on the picture, exactly as it was said. Nothing if the end is in doubt: "write click here and copy it" can be
/// one order or two.
pub(super) fn written<'a>(p: &mut Phrase<'a>, ends: Ends) -> Option<&'a str> {
    let begin = *p;
    if p.word()?.is_quoted() {
        p.at += 1;
        return ends(*p).then(|| begin.until(begin.at + 1).said());
    }
    // "Write in white" lacks the words, but "write thank you" does not.
    if ends(*p) && !p.is_over() {
        return None;
    }
    while !p.is_empty() {
        p.at += 1;
        let text = with_its_sign(begin.until(p.at));
        if p.is_empty() {
            let is_whole = p.end == p.sentence.words.len();
            let ends_there = matches!(joint(*p), Joint::Then | Joint::Comma);
            return (is_whole || ends_there).then_some(text);
        }
        if ends(*p) && !belongs_to_the_text(*p) {
            let is_clear = p.is_over() || !has_a_place(begin.until(p.at));
            return is_clear.then_some(text);
        }
        let is_one_word = p.sentence.words.len() - p.at <= 2;
        let may_be_another = match joint(*p) {
            Joint::Then => true,
            // "Save and close", "stop, look" and "red and blue" are texts.
            Joint::Comma | Joint::And => {
                let mut next = *p;
                next.skip_and();
                !is_one_word && begins_with_a_verb(next)
            }
            Joint::Verb | Joint::Nothing => false,
        };
        // "And then explain the picture" is for somebody else, and no text either.
        let goes_on = joint(*p) == Joint::Then && begins_with_a_verb(without_joint(*p));
        if goes_on || may_be_another && reads_on(*p) {
            return None;
        }
    }
    None
}

/// "Before on the left and After" has two texts in it, and each has its place.
fn has_a_place(p: Phrase) -> bool {
    const PLACES: &str = "next to|on the left|on the right|at the top|at the bottom|in the middle|in the top|in the bottom|\
        below|above|under";
    let is_joint = |at: &usize| matches!(joint(p.from(*at)), Joint::And | Joint::Comma);
    let last = (p.at + 1..p.end).rev().find(is_joint);
    last.is_some_and(|last| (p.at + 1..last).any(|at| p.from(at).begins(PLACES)))
}

/// A question mark belongs to what was said. A full stop comes from whoever wrote it down.
fn with_its_sign<'a>(p: Phrase<'a>) -> &'a str {
    let said = p.said();
    let Some(last) = p.rest().last() else {
        return said;
    };
    let behind = &p.sentence.text[last.place.end..];
    let signs = behind.len() - behind.trim_start_matches(['!', '?']).len();
    let begin = last.place.end - said.len();
    &p.sentence.text[begin..last.place.end + signs]
}

/// "Click on Save", "turn on the light" and "sale on Friday" go on, although "on Save" can also be a place.
fn belongs_to_the_text(p: Phrase) -> bool {
    const GO_ON: [&str; 32] = [
        "am", "were", "im", "its", "youre", "click", "tap", "press", "turn", "switch", "come",
        "go", "hold", "log", "sign", "focus", "depends", "depend", "carry", "keep", "hang", "put",
        "is", "are", "was", "be", "based", "move", "sit", "stay", "right", "drag",
    ];
    const TIMES: &str = "monday|tuesday|wednesday|thursday|friday|saturday|sunday|january|february|march|april|may|june|july|\
        august|september|october|november|december|time|sale|request|demand|average|holiday|hold|call|air|top|weekends|\
        weekdays|the way|my way|the phone|the road|the run";
    const PEOPLE: &str = "me|you|us|him|her|them|my|your|our|his|their";
    let before = p.at.checked_sub(1).map(|at| &p.sentence.words[at].plain);
    let clicks = before.is_some_and(|it| GO_ON.contains(&&**it));
    // "Write do it now": only "please" and what stands behind a sign is said to openctrl.
    if p.is_over() {
        return p.mark_before() == Mark::Nothing && p.plain() != "please";
    }
    // Nobody writes something "to" a place, but to somebody.
    let is_beside = p.begins("to the left of|to the right of|to the left|to the right");
    if clicks && p.begins("here|there") || p.begins("to|for|from|towards") && !is_beside {
        return true;
    }
    let mut behind = p;
    if !behind.eat("on|onto|at|next to|under|below|above|near|beside|over") {
        return false;
    }
    let is_a_time = p.begins("at") && count(&mut { behind }).is_some();
    is_a_time
        || clicks && p.begins("on|onto|at|over")
        || behind.begins(TIMES)
        || behind.begins(PEOPLE)
}
