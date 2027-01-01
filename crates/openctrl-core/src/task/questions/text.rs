//! What an AI decides itself about a text: where it goes, how it is to be, and with which app it is written. What is to stand in a
//! letter is not among them, because it would have to make that up.

use super::slides::asks_about_slides;
use super::{AUXILIARIES, ENDS, MADE_UP, PASTES, PRONOUNS, TEXTS, has, is_in, says};
use crate::indian::asks;
use crate::safety::Wanted;

/// "What do you want", "what should it be"
const WISHES: &str = "should shall want wants like prefer would need choose pick select";
const PUTS: &str = "write type put save store add";
const PLACES: &str = "document page file note app editor folder window section pdf";
/// Which one of several is meant, and not how it is to be.
const FINDS: &str = "open find mean meant read send print delete close share called attach";
/// What a text can be like
const LOOK: &str = "style tone length genre format formatted mood voice theme topic title heading language words pages chapters \
                    paragraphs character characters setting ending perspective sound english hindi tamil \
                    telugu kannada malayalam bengali marathi gujarati punjabi urdu";

pub(super) fn is_up_to_the_ai(words: &[&str], wanted: Wanted) -> bool {
    let is_made_up = has(words, MADE_UP) || asks::is_about_a_story(words);
    let is_about_the_text = || {
        asks_for_its_look(words)
            || asks::is_about_its_looks(words)
            || asks_where_to(words)
            || asks_for_a_file_name(words)
            || asks::asks_for_a_file_name(words)
            || says(words, &["what", "else"])
            || asks::asks_what_else(words)
    };
    places_a_text(words)
        || asks::asks_for_a_place(words)
        || asks_for_an_app(words)
        || is_made_up && !has(words, FINDS)
        || wanted != Wanted::Nothing && is_about_the_text()
        || wanted == Wanted::Story && asks_how_it_goes_on(words)
        || wanted == Wanted::Slides && asks_about_slides(words)
}

/// What happens in a story, who is in it and for whom it is. Nobody but the AI has to know that.
fn asks_how_it_goes_on(words: &[&str]) -> bool {
    const GOES_ON: &str = "about next end happen happens name long";
    let is_about_it = has(words, GOES_ON) || has(words, LOOK);
    let should_be = words.first() == Some(&"should") && has(words, "be");
    let is_it = says(words, &["take", "place"]) || says(words, &["is", "it", "for"]);
    (is_about_it || should_be || is_it) && !has(words, FINDS) && !has(words, "your")
}

/// "Where should I paste it", "which document should I write it into", "should I put it into this note or a new one"
pub(super) fn places_a_text(words: &[&str]) -> bool {
    let puts_it = |at: usize| {
        let object = words.get(at + 1).copied().unwrap_or_default();
        let is_a_text = || words.get(at + 2).is_some_and(|it| is_in(TEXTS, it));
        (is_in(PUTS, words[at]) || words[at] == "want")
            && (is_in(PRONOUNS, object) || is_in("the my your", object) && is_a_text())
    };
    let is_into = || has(words, PLACES) && has(words, "in into on under at") && !has(words, "to");
    (has(words, PASTES) || asks::puts_a_text(words)) && !asks_what_goes_there(words)
        || has(words, PUTS) && (has(words, "where") || which(words, PLACES).is_some())
        || (0..words.len()).any(puts_it) && is_into()
}

/// "What amount should I insert", but not "which part of it should I paste"
fn asks_what_goes_there(words: &[&str]) -> bool {
    let asks_what =
        has(words, "what which") && which(words, PLACES).or(which(words, ENDS)).is_none();
    asks_what && !has(words, PRONOUNS) && !has(words, TEXTS)
}

/// The place behind "which document" and "which open document", if what is asked for is on this list.
pub(super) fn which(words: &[&str], list: &str) -> Option<usize> {
    let asks = words.iter().position(|it| is_in("which what", it))?;
    let near = words[asks + 1..].iter().take(2);
    let mut named = near.take_while(|it| !is_in(AUXILIARIES, it));
    let at = named.position(|it| is_in(list, it))?;
    Some(asks + 2 + at)
}

/// "Which app should I use", but neither "which app should I delete" nor "which browser profile"
fn asks_for_an_app(words: &[&str]) -> bool {
    const APPS: &str = "app apps program browser editor";
    const WORKS: &str = "use write type create make put work edit draw";
    const LETS_GO: &str = "delete uninstall remove close quit mean meant update install";
    let works = || has(words, WORKS) || says(words, &["it", "in"]);
    let is_which = which(words, APPS).is_some_and(|behind| {
        let next = words.get(behind);
        next.is_none_or(|it| is_in(AUXILIARIES, it))
    });
    is_which && works() && !has(words, LETS_GO)
}

/// "How long should it be", "which style do you want", "what title should it have". "How long have you worked there" and "what is
/// your job title" are facts that a letter needs.
fn asks_for_its_look(words: &[&str]) -> bool {
    const FACTS: &str = "has had was were did does been";
    /// "How many words"
    const BARE: usize = 3;
    let is_its = |it: &str| is_in(PRONOUNS, it) || is_in(TEXTS, it) || is_in(MADE_UP, it);
    let is_bare = words.len() <= BARE;
    let is_long = has(words, "long") && (is_bare || words.iter().any(|it| is_its(it)));
    let is_to_be = says(words, &["to", "be"]);
    let is_yours = words.windows(2).any(|it| it[0] == "your" && !is_its(it[1]));
    let have = ["you", "they", "we"];
    let is_past = has(words, FACTS) && !is_to_be
        || (have.iter()).any(|it| says(words, &["have", it]) || says(words, &[it, "have"]));
    // "Save the changes?" of an app is no such question.
    let is_changed = has(words, "version change changes") && has(words, WISHES);
    (is_long || is_changed || has(words, LOOK))
        && (is_bare || is_to_be || has(words, WISHES))
        && !is_past
        && !is_yours
}

/// "Where should it go", "where do you want the story", "which document", but not "where should I send it" and "which file do you
/// mean"
fn asks_where_to(words: &[&str]) -> bool {
    const WRITTEN_ON: &str = "document window page note section";
    const SENDS: &str = "send sent mail deliver post ship meet take held happen";
    let is_it = has(words, PRONOUNS) || has(words, TEXTS) || has(words, MADE_UP);
    let is_where = has(words, "where") && is_it && has(words, WISHES) && !has(words, SENDS);
    is_where || which(words, WRITTEN_ON).is_some() && !has(words, FINDS)
}

/// "What should the file name be", "what should I call the document", "what name should I give it". Not "which name should I put in
/// the letter".
fn asks_for_a_file_name(words: &[&str]) -> bool {
    const FILES: &str = "file document doc note page folder it this";
    /// "Call the new document"
    const NEAR: usize = 3;
    let names_it = |at: usize| {
        let near = &words[at + 1..words.len().min(at + 1 + NEAR)];
        match words[at] {
            "name" | "call" => near.iter().any(|it| is_in(FILES, it)) && !has(near, "should shall"),
            file if is_in(FILES, file) => {
                has(near, "called named titled") || near.first() == Some(&"name")
            }
            _ => false,
        }
    };
    let gives_it = has(words, "save store") || says(words, &["give", "it"]);
    let saves_under_it = gives_it && has(words, "name");
    has(words, WISHES) && (saves_under_it || (0..words.len()).any(names_it))
}

/// "How does it look", "does this sound good", "is the story good enough"
pub(super) fn asks_for_an_opinion(words: &[&str]) -> bool {
    const SEEMS: &str = "look looks sound sounds read reads seem seems feel";
    const GOOD: &str = "how good right great fine okay ok better";
    let is_it = has(words, PRONOUNS) || has(words, TEXTS) || has(words, MADE_UP);
    let seems = has(words, SEEMS) && has(words, GOOD) && is_it;
    seems || says(words, &["good", "enough"]) || asks::asks_for_an_opinion(words)
}
