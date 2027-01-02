//! Which orders a decision model is asked about at all. It can only press, and it knows nothing but the order and the names.

use super::*;
use crate::safety::wants_to_switch;
use crate::spoken::plain_words;
use crate::task::thought::is_hard;

impl Run<'_, '_> {
    /// Whether presses could be all that the person wants. A text, a picture, an answer, something to switch on or off and whatever takes
    /// thought is for the AI, and so is what only makes sense with what was said before.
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
            && told.gave.is_empty()
            && told.takes_back.is_none()
            && told.canvas().is_none()
            && !memory.wants_a_text()
            && !wants_to_switch(told)
            && !words::asks(request)
            && !is_hard(request)
            && (memory.earlier.is_empty() || !leans())
    }
}
