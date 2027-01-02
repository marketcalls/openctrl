//! An answer that says that a presentation is open, although openctrl could not open it. Nobody can list these words for every
//! language, so what openctrl does not understand is asked for once more, and the AI hears why.

use super::super::words::sentences;
use super::Run;
use crate::indian;
use crate::spoken::plain_words;

impl Run<'_, '_> {
    /// Takes out of the last answer what is not true as long as no presentation is open. Whether the AI has to say it once more.
    pub(in crate::task) fn claims_too_much(
        &mut self,
        said: &mut Vec<String>,
        done: &mut Option<String>,
    ) -> bool {
        let memory = &mut self.memory;
        if !memory.shelf.has_none_open() {
            return false;
        }
        let mut is_unclear = false;
        let mut is_left = |text: &mut String| {
            let left = without_claims(text);
            is_unclear |= left.is_unclear;
            *text = left.text;
            !text.is_empty()
        };
        said.retain_mut(&mut is_left);
        *done = done
            .take()
            .and_then(|mut text| is_left(&mut text).then_some(text));
        memory.said.retain_mut(|text| {
            *text = without_claims(text).text;
            !text.is_empty()
        });
        let is_asked = is_unclear && !std::mem::replace(&mut memory.shelf.was_asked_again, true);
        if is_asked {
            self.note(NOT_OPEN.into());
        }
        is_asked
    }

    /// Takes the second half of "make it and send it to Mara" for what it is, once. Whether the AI has to go on.
    pub(in crate::task) fn forgets_to_send(&mut self) -> bool {
        let memory = &mut self.memory;
        let told = &memory.told;
        let is_left = memory.shelf.has_written() && !told.sent && told.wants_it_sent();
        let is_told = is_left && !std::mem::replace(&mut memory.shelf.was_told_to_send, true);
        if is_told {
            self.note(NOT_SENT.into());
        }
        is_told
    }
}

/// What is left of an answer.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::task) struct Left {
    pub(in crate::task) text: String,
    /// It is in a language that openctrl does not understand well enough.
    pub(in crate::task) is_unclear: bool,
}

/// Without the sentences that say that it is open.
pub(in crate::task) fn without_claims(answer: &str) -> Left {
    let all = sentences(answer);
    let kept: Vec<_> = all.into_iter().filter(|it| !says_it_is_open(it)).collect();
    let text = kept.concat().trim().to_owned();
    let is_unclear = text.chars().any(|it| it.is_alphabetic() && !it.is_ascii());
    Left { text, is_unclear }
}

/// Not if it says that it could not be opened.
fn says_it_is_open(sentence: &str) -> bool {
    const OPEN: [&str; 2] = ["open", "opened"];
    const SEEN: [&str; 7] = [
        "see",
        "look",
        "find",
        "showing",
        "shown",
        "displayed",
        "there",
    ];
    const PLACES: [&str; 2] = ["screen", "front"];
    const NOT: [&str; 9] = [
        "not", "no", "couldnt", "cannot", "cant", "wasnt", "isnt", "without", "unable",
    ];
    let words = plain_words(sentence);
    let has = |all: &[&str]| words.iter().any(|it| all.contains(&it.as_str()));
    let is_claim = has(&OPEN) || has(&SEEN) && has(&PLACES);
    let is_denied = has(&NOT) || indian::slides::denies_something(&words);
    is_claim && !is_denied || indian::slides::says_it_is_open(&words)
}

const NOT_OPEN: &str = "The person did not see this answer, because openctrl cannot tell whether it says that the presentation is open, \
    and it is not. openctrl tells them itself where it is. Say only what else they have to know, such as what you left out. If there is \
    nothing, answer with done and nothing else.";
const NOT_SENT: &str = "They also wanted it sent, and openctrl has sent nothing in this task. Do that now, with the file that was saved. If \
    it cannot be sent, say that in one sentence.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_openctrl_knows_as_a_claim_goes() {
        for claim in [
            "The presentation is open.",
            "I opened it in your app.",
            "You can see it on the screen now.",
            "It is on your screen, have a look.",
            "प्रेजेंटेशन खुली है।",
            "प्रेजेंटेशन खुल गई है।",
            "मैंने प्रेजेंटेशन खोल दी है।",
            "presentation khul gayi hai",
            "பிரசன்டேஷன் திறந்திருக்கு.",
            "பிரசன்டேஷனை திறந்துட்டேன்.",
            "presentation open aagiduchu",
        ] {
            assert_eq!(without_claims(claim).text, "", "{claim}");
        }
    }

    #[test]
    fn everything_else_stays() {
        for (answer, left, is_unclear) in [
            (
                "It is open. Slide 3 has no number.",
                "Slide 3 has no number.",
                false,
            ),
            ("It could not be opened.", "It could not be opened.", false),
            ("प्रेजेंटेशन खुल नहीं पाई।", "प्रेजेंटेशन खुल नहीं पाई।", true),
            ("பிரசன்டேஷனை திறக்க முடியல.", "பிரசன்டேஷனை திறக்க முடியல.", true),
            ("ప్రెజెంటేషన్ తెరిచి ఉంది.", "ప్రెజెంటేషన్ తెరిచి ఉంది.", true),
            ("Done.", "Done.", false),
        ] {
            let left = Left {
                text: left.into(),
                is_unclear,
            };
            assert_eq!(without_claims(answer), left);
        }
    }
}
