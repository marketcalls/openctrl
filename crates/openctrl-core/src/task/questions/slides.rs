//! What an AI decides itself about a presentation: how many slides, how they look, and what stands on which one. Nobody but the person
//! can know what it is about, if they have not said it.

use super::text::which;
use super::{AUXILIARIES, has, is_in, says, with_words};
use crate::indian::{self, asks};
use crate::spoken::plain_words;

const SLIDES: &str = "slide slides presentation deck";
/// What can be asked for with "which" and "what"
const PARTS: &str = "style theme tone look looks layout layouts template templates design designs color colors colour colours \
                     scheme palette background backgrounds font fonts structure outline order format length level audience kind type \
                     picture pictures image images icon icons animation animations transition transitions section sections point \
                     points detail language number amount";
/// And with "how many"
const COUNTED: &str = "slide slides point points bullet bullets section sections picture pictures image images page pages";
/// "Which presentation do you mean", "to whom should I send it"
const FINDS: &str = "open find mean meant send share delete close email mail";
/// Of something that belongs to them
const WISHED: &str = "preferred favorite favourite taste choice preference";

/// "How many slides", "which colors do you like", "what should be on the first slide", "who is the audience"
pub(in crate::task) fn asks_about_slides(question: &str) -> bool {
    with_words(question, is_about_slides)
}

pub(super) fn is_about_slides(words: &[&str]) -> bool {
    if has(words, FINDS) || has(words, "your") && !has(words, WISHED) {
        return false;
    }
    let counts = |at: usize| {
        says(&words[at..words.len().min(at + 2)], &["how", "many"])
            && words[at + 2..].iter().take(2).any(|it| is_in(COUNTED, it))
    };
    let goes_there = || {
        let asks = words
            .windows(2)
            .any(|it| it[0] == "what" && (is_in(AUXILIARIES, it[1]) || it[1] == "goes"));
        asks && has(words, SLIDES) && has(words, "on onto in into at")
    };
    let is_long = || has(words, "long detailed") && has(words, SLIDES);
    let for_whom = || says(words, &["the", "audience"]) || says(words, &["is", "it", "for"]);
    (0..words.len()).any(counts)
        || which(words, PARTS).is_some()
        || goes_there()
        || has(words, "how") && is_long()
        || for_whom()
        || indian::slides::asks_how_many(words)
        || asks::is_about_its_looks(words)
}

/// "Which style do you want", "what color scheme should I use", "how long should it be". Whatever it is that an agent makes, it can decide
/// that itself. Not "which color": that can be the color of a shirt that it buys.
pub(in crate::task) fn asks_for_the_looks(question: &str) -> bool {
    const LOOKS: &str = "style theme tone layout template design scheme palette font fonts structure outline background audience";
    with_words(question, |words| {
        let is_long = ["it", "this", "the"]
            .iter()
            .any(|it| says(words, &["how", "long", "should", it]));
        let is_it = which(words, LOOKS).is_some() || says(words, &["the", "audience"]) || is_long;
        is_it && !has(words, FINDS) && !has(words, "your")
    })
}

/// For a coding agent, whose person openctrl has not heard.
pub(in crate::task) fn speaks_of_slides(question: &str) -> bool {
    let words = plain_words(question);
    (words.iter()).any(|it| is_in(SLIDES, it) || indian::slides::is_slides(it))
}

/// Whether they are asked what the presentation is to be about, and the request does not say that.
pub(in crate::task) fn asks_for_the_topic(question: &str, request: &str) -> bool {
    const TOPICS: &str = "topic subject topics";
    let words = plain_words(question);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    // "What should it be about", but not "what about ten slides"
    let is_about = || {
        let about = words.iter().position(|it| *it == "about");
        let asks = words.iter().position(|it| is_in("what which", it));
        about.is_some_and(|about| asks.is_some_and(|asks| asks + 1 < about || about + 1 == asks))
    };
    let asks = has(&words, TOPICS) || is_about() || asks::asks_for_a_topic(&words);
    asks && !names_a_topic(request)
}

/// "Please make a presentation with ten slides" says everything but that.
fn names_a_topic(request: &str) -> bool {
    const LITTLE: &str = "a an the one some me us for with of in on please kindly can could you would will i we want need like to \
                          have let lets hey openctrl now today tomorrow quickly quick new nice good great short long simple small \
                          big modern beautiful professional full whole complete about around at least most than more no not and \
                          it that which make create build prepare generate write design do start give get put together ask asking \
                          questions anything dont";
    let words = plain_words(request);
    words.iter().any(|word| {
        let is_known = is_in(LITTLE, word)
            || is_in(SLIDES, word)
            || is_in("ppt pptx slideshow pages page", word)
            || crate::answer::one_number(word).is_some()
            || indian::slides::belongs_to_the_order(word);
        !is_known
    })
}

#[cfg(test)]
mod tests {
    use super::super::needs_the_person;
    use super::*;
    use crate::safety::Wanted;

    #[test]
    fn how_the_slides_are_to_be_stays_with_the_ai() {
        for question in [
            "How many slides should it have?",
            "How many bullet points per slide?",
            "Which style do you want?",
            "What color scheme should I use?",
            "What is your preferred style?",
            "What should be on the first slide?",
            "What goes on the last slide?",
            "How long should the presentation be?",
            "Who is the audience?",
            "Who is it for?",
            "Is this outline fine?",
            "Does it look good?",
            "Should I add speaker notes?",
            "Which language should the slides be in?",
            "कितनी स्लाइड चाहिए?",
            "कौन सी शैली चाहिए?",
            "எத்தனை ஸ்லைடு வேணும்?",
            "எந்த ஸ்டைல் வேணும்?",
            "kitni slides chahiye?",
        ] {
            assert!(
                !needs_the_person(question, &[], Wanted::Slides),
                "{question}"
            );
        }
        let choices = ["Modern", "Classic", "Playful"].map(str::to_owned);
        let style = "Which style do you want?";
        assert!(!needs_the_person(style, &choices, Wanted::Slides));
    }

    #[test]
    fn what_nobody_else_knows_does_not() {
        for question in [
            "What is your name, for the first slide?",
            "Which presentation do you mean?",
            "To whom should I send the slides?",
            "What is the phone number of your club?",
            "Which year was your company founded?",
            "Please enter the code that was sent to your phone.",
        ] {
            assert!(
                needs_the_person(question, &[], Wanted::Slides),
                "{question}"
            );
        }
    }

    #[test]
    fn a_topic_is_asked_for_only_if_none_was_named() {
        for (question, request) in [
            (
                "What should the presentation be about?",
                "make a presentation",
            ),
            (
                "Which topic?",
                "Please make me a presentation with ten slides",
            ),
            ("About what?", "create a new ppt for tomorrow"),
            ("किस विषय पर?", "एक प्रेजेंटेशन बनाओ"),
            ("किस बारे में?", "मुझे एक प्रेज़ेंटेशन बना दो"),
            ("எதைப் பத்தி?", "ஒரு ppt பண்ணு"),
        ] {
            assert!(
                asks_for_the_topic(question, request),
                "{question} {request}"
            );
        }
        for (question, request) in [
            (
                "What should the presentation be about?",
                "make a presentation about water",
            ),
            ("Which topic?", "make a sales presentation"),
            ("How many slides?", "make a presentation"),
            ("What about ten slides?", "make a presentation"),
            ("Which style?", "make a presentation"),
            ("किस विषय पर?", "पानी पर एक प्रेजेंटेशन बनाओ"),
            ("கதை ஓகேவா?", "ஒரு ppt பண்ணு"),
        ] {
            assert!(
                !asks_for_the_topic(question, request),
                "{question} {request}"
            );
        }
    }
}
