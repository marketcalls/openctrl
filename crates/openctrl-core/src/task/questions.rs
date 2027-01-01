//! Which question of the AI reaches a person who wants none. Not its first word decides that, but what it asks for: something that
//! stands nowhere and that nobody but the person knows. Whatever is not recognized as such stays with the AI. It hears that, and how
//! it can ask if it really cannot go on.

use super::words::{is_question, sentences};
use crate::indian::asks;
use crate::spoken::plain_words;

/// Not "why", because nothing needs the answer to that.
const ASKS: &str = "what whats which who whos whom whose when whens where wheres how hows";
/// A question word behind one of these begins what is asked for: "do you know which", "to whom", "and when".
const LEADS: &str = "and or but so then ok okay to for in at on from with by of about into until since under know remember ask \
                     asking me tell wonder wondering see need exactly just sorry sure unsure clear unclear decide hi hello";
/// The one that gives a text its place.
const PASTES: &str = "paste pasted pasting insert inserted inserting append appended";
/// What can be done with a text before it is there.
const CHANGES: &str =
    "preview revise rewrite rephrase reword shorten lengthen expand extend overwrite polish";
const DOES: &str = "put write type add send delete remove erase open close save move copy create make change replace edit show \
                    read see keep use take book buy order pay submit post share forward reply answer archive start stop switch \
                    turn rename print export upload download install call schedule cancel translate go continue proceed do \
                    finish try begin leave let skip wait confirm approve accept";
/// They say nothing about what it is done with.
const SMALL: &str = "it them this that these those now first again here there anyway later instead as is for me please too \
                     directly right away straight the a an and then on back both all everything yourself myself what so to of in \
                     into with my your its at yes more";
const PRONOUNS: &str = "it them this that";
const TEXTS: &str = "text texts story document draft page note file letter mail message version whole part chapter paragraph title \
                     content words change changes";
const ENDS: &str = "end beginning start top bottom below above behind new current";
/// A text that is made up. Nobody has to know how it goes on.
const MADE_UP: &str = "story stories tale poem novel essay fable joke lyrics plot hero heroine protagonist chapter chapters";
/// Which one of several is meant, and not how it is to be.
const FINDS: &str = "open find mean meant read send print delete close share called";
const LOOK: &str = "style tone length long genre format formatted mood voice theme topic title heading language words pages \
                    chapters paragraphs character characters setting ending perspective sound";
const LOOKS: &str = "short shorter long longer medium brief detailed simple simpler formal casual friendly funny funnier serious \
                     neutral professional creative poetic dramatic humorous happy sad normal standard very bit little much";
const YES: &str = "yes ok okay sure confirm allow please it now";
const NO: &str = "no not cancel stop skip later never nevermind wait keep dont abort back";
const LEAVE: &str = "permission confirmation confirm approval consent okay ok yes ahead if whether";

fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|it| it == word)
}

fn has(words: &[&str], list: &str) -> bool {
    words.iter().any(|word| is_in(list, word))
}

fn says(words: &[&str], phrase: &[&str]) -> bool {
    words.windows(phrase.len()).any(|it| it == phrase)
}

/// Whether only the person can answer it. `for_a_text` if they ordered a text: then how it is to be is left to the AI.
pub(super) fn needs_the_person(question: &str, choices: &[String], for_a_text: bool) -> bool {
    let all = sentences(question);
    let asked = all.iter().any(|it| is_question(it));
    let asked = all.iter().filter(|it| !asked || is_question(it));
    let parts = asked.flat_map(|it| it.split([',', ';', ':', '(', ')', '\u{2013}', '\u{2014}']));
    let parts: Vec<_> = parts.map(plain_words).collect();
    let mut parts = parts
        .iter()
        .map(|it| it.iter().map(String::as_str).collect::<Vec<_>>());
    let may_it = parts.clone().any(|it| leads(&it).is_some());
    let kinds: Vec<_> = choices.iter().map(|it| kind(it, for_a_text)).collect();
    let count = |kind| kinds.iter().filter(|it| **it == kind).count();
    let things = count(Choice::Thing) + if may_it { 0 } else { count(Choice::Saving) };
    if things > 1 {
        return !parts.any(|it| is_up_to_the_ai(&it, for_a_text));
    }
    let is_only_about_the_way = things == 0 && count(Choice::Way) > 0;
    !is_only_about_the_way
        && parts.any(|it| {
            asks_for_a_fact(&it, for_a_text) && !is_up_to_the_ai(&it, for_a_text) && !goes_on(&it)
        })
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

fn kind(choice: &str, for_a_text: bool) -> Choice {
    let words = plain_words(choice);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    if matches!(words[..], ["save"] | ["dont", "save"]) {
        return Choice::Saving;
    }
    let behind_yes = words.iter().position(|word| !is_in(YES, word));
    match behind_yes.map(|at| &words[at..]) {
        None => Choice::YesOrNo,
        Some(rest) if is_in(NO, rest[0]) || asks::says_yes_or_no(&words) => Choice::YesOrNo,
        Some(rest) if is_a_way(rest, for_a_text) => Choice::Way,
        Some(_) => Choice::Thing,
    }
}

/// "Paste it", "show it first", "at the end", "make it longer"
fn is_a_way(words: &[&str], for_a_text: bool) -> bool {
    let [verb, rest @ ..] = words else {
        return true;
    };
    let all = |words: &[&str], lists: &[&str]| {
        let is_known = |word: &&str| lists.iter().any(|list| is_in(list, word));
        words.iter().all(is_known)
    };
    let is_about_it = rest.first().is_some_and(|next| is_in(PRONOUNS, next));
    let does = is_in(DOES, verb) || is_about_it;
    is_in(PASTES, verb)
        || is_in(CHANGES, verb)
        || does && all(rest, &[SMALL, TEXTS, ENDS, LOOKS])
        || has(words, ENDS) && all(words, &[SMALL, TEXTS, ENDS])
        || for_a_text && all(words, &[SMALL, LOOKS])
        || asks::is_a_way(words)
}

fn asks_for_a_fact(words: &[&str], for_a_text: bool) -> bool {
    const POLITE: &str = "please kindly also just still only";
    let words: Vec<_> = words
        .iter()
        .copied()
        .filter(|word| !is_in(POLITE, word))
        .collect();
    asks_with_a_word(&words)
        || wants_to_hear(&words)
        || is_one_of_two(&words, for_a_text)
        || asks::asks_for_something(&words)
        || asks::wants_to_hear(&words)
        || asks::is_one_of_two(&words)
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
    let asks = |at: usize| {
        let next = words.get(at + 1).copied().unwrap_or_default();
        match words[at] {
            "how" => is_in(AMOUNTS, next) || has(&words[at..], WAYS),
            "what" => !matches!(next, "if" | "about"),
            word => is_in(ASKS, word),
        }
    };
    (0..words.len()).any(|at| asks(at) && begins(at))
}

/// "Can you tell me the size", "may I have the number", "I need the code from your phone" and "please sign in"
fn wants_to_hear(words: &[&str]) -> bool {
    const TELLS: &str =
        "tell give say show send spell enter type name describe explain choose pick provide share";
    const SECRETS: &str = "password passcode pin otp captcha fingerprint login username";
    const SIGNS_IN: [[&str; 2]; 7] = [
        ["sign", "in"],
        ["signed", "in"],
        ["log", "in"],
        ["logged", "in"],
        ["verification", "code"],
        ["security", "code"],
        ["the", "code"],
    ];
    let is_theirs = || {
        leads(words).is_none() && (has(words, SECRETS) || SIGNS_IN.iter().any(|it| says(words, it)))
    };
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
        _ => is_theirs(),
    }
}

/// "Tea or coffee", but neither "now or later" nor "go on or stop"
fn is_one_of_two(words: &[&str], for_a_text: bool) -> bool {
    let Some(at) = words.iter().rposition(|word| *word == "or") else {
        return false;
    };
    let other = &words[at + 1..];
    let other = leads(other).unwrap_or(other);
    kind(&other.join(" "), for_a_text) == Choice::Thing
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

/// Where a text goes and how it is to be, and with which app something is done.
fn is_up_to_the_ai(words: &[&str], for_a_text: bool) -> bool {
    const PUTS: &str = "write type put save store";
    const PLACES: &str = "document page file note app editor folder window section";
    let has = |list: &str| has(words, list);
    let asks_which = has("which what");
    let asks_where = has("where") || asks_which && has(PLACES);
    let is_made_up = has(MADE_UP) || asks::is_about_a_story(words);
    let is_look = has(LOOK) || asks::is_about_its_looks(words);
    has(PASTES)
        || asks::puts_a_text(words)
        || has(PUTS) && asks_where
        || asks_which && has("app apps program browser editor")
        || is_made_up && !has(FINDS)
        || for_a_text && is_look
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

/// Whether an answer only offers to do what the person has ordered with these words. `is_missing` if they ordered a text and it is
/// nowhere yet.
pub(super) fn offers(answer: &str, request: &str, is_missing: bool) -> bool {
    /// What stands between the first and the last ones is the text itself, and people in it ask each other things.
    const NEAR: usize = 2;
    let all = sentences(answer);
    let last = all.len().saturating_sub(NEAR);
    let mut ends = all
        .iter()
        .enumerate()
        .filter(|(at, _)| *at < NEAR || *at >= last);
    ends.any(|(_, it)| is_an_offer(it, request, is_missing))
}

fn is_an_offer(sentence: &str, request: &str, is_missing: bool) -> bool {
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
        let is_offer = leads(&words).is_some_and(|rest| !has(rest, "anything"))
            || asks::wants_a_yes(&words)
            || is_bare
            || puts_it;
        return is_offer && !needs_the_person(sentence, &[], false);
    }
    let request = plain_words(request);
    let was_ordered = words
        .iter()
        .any(|word| is_in(DOES, word) && request.iter().any(|it| it == word));
    puts_it || (is_missing || was_ordered) && waits_for_a_word(&words)
}

/// "Let me know if you want me to …", "say yes and I will …", "if you like, I can …"
fn waits_for_a_word(words: &[&str]) -> bool {
    let is_i = ["i can", "i will", "ill", "i could", "id"]
        .map(|it| it.split(' ').collect::<Vec<_>>())
        .iter()
        .any(|it| says(words, it));
    let is_told = says(words, &["let", "me", "know"])
        || says(words, &["tell", "me"])
        || has(&words[..words.len().min(2)], "say");
    let is_about_me = says(words, &["me", "to"]) || says(words, &["i", "should"]);
    is_told && (is_about_me || is_i) || says(words, &["if", "you"]) && is_i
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
            if needs_the_person(question, &choices(of), false) {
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
            if needs_the_person(question, &choices(of), true) {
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
                needs_the_person(question, &choices(of), false),
                "{question}"
            );
        }
        // And this is missing in a letter.
        for question in ["Who is the letter for?", "Which Sam should I write to?"] {
            assert!(needs_the_person(question, &[], true), "{question}");
        }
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
            if !needs_the_person(question, &choices(of), false) {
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
            if !offers(answer, ORDERED, true) {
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
            if offers(answer, ORDERED, true) {
                wrong.push(answer);
            }
        }
        assert_eq!(wrong, [""; 0], "did not end the task");
        // Whoever only asked something gets the answer at once, and whoever ordered something does not.
        let can = "It is the third one. If you want, I can delete it.";
        assert!(!offers(can, "which one is the oldest", false));
        assert!(offers(can, "delete the oldest one", false));
        assert!(offers("It is the third one. Shall I delete it?", "", false));
    }
}
