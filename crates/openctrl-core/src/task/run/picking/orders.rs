//! Which orders a decision model is asked about at all. It can only press, and it knows nothing but the order and the names.

use super::*;
use crate::command::polite_before;
use crate::indian::asks::asks_for_something;
use crate::safety::wants_to_switch;
use crate::spoken::plain_words;
use crate::task::thought::is_hard;

impl Run<'_, '_> {
    /// Whether presses could be all that the person wants. A text, a picture, an answer, something to switch on or off and whatever takes
    /// thought is for the AI, and so is what only makes sense with what was said before or with what goes along with the words.
    pub(super) fn looks_like_clicks(&self) -> bool {
        // Words that lean on what was said before, also in Hindi and Tamil.
        const LEANS: &str = "again same instead other another undo no not it them too also previous earlier continue \
            wahi phir dobara वही वो उसे इसे फिर दोबारा भी அது அதை அதே இதை மறுபடியும் மீண்டும்";
        let memory = &self.memory;
        let (told, request) = (&memory.told, memory.request());
        let leans = || {
            let words = plain_words(request);
            words
                .iter()
                .any(|it| LEANS.split(' ').any(|word| word == it))
        };
        told.words.is_some()
            && !memory.goes_along
            && told.gave.is_empty()
            && told.takes_back.is_none()
            && told.canvas().is_none()
            && !memory.wants_a_text()
            && !wants_to_switch(told)
            && !words::asks(request)
            && !wants_an_answer(told)
            && !is_hard(request)
            && (memory.earlier.is_empty() || !leans())
    }
}

/// Somebody who wants to know something, to hear a text or to have it in other words. A service that writes down what people say leaves
/// out the question mark now and then, and a question that is taken for an order costs a wrong press.
fn wants_an_answer(told: &Told) -> bool {
    let said = [&told.words, &told.english].into_iter().flatten();
    said.into_iter().any(|text| {
        let words = plain_words(text);
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        begins_like_a_question(&words) || asks_for_something(&words) || tells(&words)
    })
}

fn begins_like_a_question(words: &[&str]) -> bool {
    const BEGINS: &str = "how what whats which who whos whose when whens where wheres why is isnt are arent was were does doesnt did didnt \
                          has hasnt should read count";
    /// "Do I have" and "have they", but not "do what it says" and "have a look at it".
    const AFTER: &str = "i we you they he she it the my";
    match &words[polite_before(words)..] {
        ["do" | "have" | "can" | "could", next, ..] => AFTER.split(' ').any(|it| it == *next),
        [first, ..] => BEGINS.split_whitespace().any(|it| it == *first),
        [] => false,
    }
}

/// Also in Hindi and Tamil. In the other languages the translation says it, or the word that they ask with.
fn tells(words: &[&str]) -> bool {
    const TELLS: &str = "tell summarize summarise translate explain describe aloud \
        batao bataiye bata sunao suna padho padhkar anuvad matlab \
        बताओ बताइए बता सुनाओ सुनाइए सुना पढ़ो पढ़कर पढ़ो पढ़कर अनुवाद मतलब सारांश \
        sollu sollunga padi padichu vaasi \
        சொல்லு சொல்லுங்க சொல்லுங்கள் சொல் படி படிச்சு படித்து வாசி மொழிபெயர் மொழிபெயர்க்கவும் சுருக்கமா சுருக்கம்";
    let mut words = words.iter();
    words.any(|word| TELLS.split_whitespace().any(|it| it == *word))
}
