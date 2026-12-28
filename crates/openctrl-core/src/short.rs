//! Short words that are certain without any AI: "stop", "go on", "thanks". They count only if nothing else is said with them.

use crate::indian;
use crate::spoken::plain_words;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    Stop,
    /// Do nothing until the person says more.
    Wait,
    /// With what ended in the middle.
    GoOn,
    Yes,
    /// That was wrong, and they did not say what would be right.
    No,
    /// Asks for nothing, such as "thanks" and "hmm".
    Kind,
    /// Openctrl itself should leave.
    Leave,
    /// Nothing that was said before counts any more.
    Afresh,
}

const STOP: [&str; 5] = ["stop", "cancel", "abort", "halt", "enough"];
/// They change nothing about a stop.
const AROUND_STOP: [&str; 34] = [
    "it",
    "that",
    "this",
    "now",
    "please",
    "no",
    "ok",
    "okay",
    "yes",
    "everything",
    "all",
    "wait",
    "hey",
    "oh",
    "just",
    "right",
    "there",
    "here",
    "can",
    "could",
    "would",
    "you",
    "at",
    "once",
    "immediately",
    "quickly",
    "the",
    "task",
    "working",
    "thats",
    "i",
    "said",
    "sorry",
    "so",
];
/// They change nothing about anything.
const FILLERS: [&str; 23] = [
    "please", "um", "uh", "hm", "hmm", "mm", "oh", "ah", "hey", "well", "so", "ok", "okay",
    "alright", "now", "just", "then", "and", "very", "really", "thanks", "openctrl", "right",
];

const PHRASES: &[(Short, &[&str])] = &[
    (
        Short::Stop,
        &[
            "no no no",
            "dont",
            "no dont",
            "dont do that",
            "dont do it",
            "dont do this",
            "never mind",
            "nevermind",
            "leave it",
            "that is enough",
        ],
    ),
    (
        Short::Wait,
        &[
            "wait",
            "pause",
            "hold on",
            "hang on",
            "hold it",
            "one moment",
            "a moment",
            "one second",
            "one minute",
            "wait a moment",
            "wait a second",
            "wait a minute",
            "wait a bit",
            "give me a moment",
            "give me a second",
            "give me a minute",
            "not yet",
        ],
    ),
    (
        Short::GoOn,
        &[
            "go on",
            "keep going",
            "continue",
            "carry on",
            "resume",
            "go ahead",
            "proceed",
            "keep working",
            "you can go on",
            "you can continue",
            "go on with it",
            "go on with that",
            "continue with it",
            "continue with that",
            "continue the task",
            "resume the task",
            "finish it",
            "finish the task",
            "do it",
            "yes do it",
            "yes do that",
            "yes go on",
            "yes go ahead",
            "yes continue",
            "yes keep going",
            "yes try again",
            "try again",
            "try it again",
            "try that again",
            "try once more",
            "try it once more",
            "one more time",
            "retry",
        ],
    ),
    (
        Short::Yes,
        &[
            "yes",
            "yes yes",
            "yeah",
            "yep",
            "yup",
            "sure",
            "of course",
            "ok",
            "okay",
            "ok ok",
            "okay okay",
            "alright",
            "okay please",
        ],
    ),
    (
        Short::No,
        &[
            "no",
            "no no",
            "nope",
            "nah",
            "not that",
            "not this",
            "not that one",
            "not this one",
            "not like that",
            "wrong",
            "thats wrong",
            "that is wrong",
            "this is wrong",
            "that was wrong",
            "not right",
            "thats not right",
            "that is not right",
            "thats not it",
            "incorrect",
        ],
    ),
    (
        Short::Kind,
        &[
            "thanks",
            "thanks a lot",
            "no thanks",
            "great",
            "good",
            "nice",
            "cool",
            "perfect",
            "wonderful",
            "excellent",
            "awesome",
            "good job",
            "great job",
            "nice job",
            "good work",
            "well done",
            "thats good",
            "thats great",
            "thats right",
            "i see",
            "got it",
            "all good",
        ],
    ),
    (
        Short::Leave,
        &[
            "bye",
            "bye bye",
            "goodbye",
            "good bye",
            "good night",
            "thats all",
            "that is all",
            "that was all",
            "thats it",
            "that is it",
            "nothing else",
            "nothing more",
            "im done",
            "i am done",
            "were done",
            "we are done",
            "go away",
            "stop listening",
            "dont listen",
            "close openctrl",
            "hide openctrl",
            "close the bar",
            "hide the bar",
        ],
    ),
    (
        Short::Afresh,
        &[
            "forget that",
            "forget it",
            "forget everything",
            "forget all that",
            "forget what i said",
            "forget the conversation",
            "start over",
            "start afresh",
            "start fresh",
            "start again from scratch",
            "new conversation",
            "new chat",
            "start a new conversation",
            "start a new chat",
            "clear the conversation",
        ],
    ),
];

pub fn short(text: &str) -> Option<Short> {
    let words = plain_words(text).join(" ");
    let words = words.replace("thank you so much", "thanks");
    let words = words.replace("thank you", "thanks");
    let words: Vec<_> = words.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let rest = words.iter().filter(|word| !FILLERS.contains(word));
    let rest: Vec<_> = rest.copied().collect();
    let known = |words: &[&str]| {
        let all = words.join(" ");
        let mut phrases = PHRASES.iter().chain(indian::SHORT);
        let found = phrases.find(|(_, phrases)| phrases.contains(&all.as_str()));
        found.map(|(short, _)| *short)
    };
    let only_kind = || rest.is_empty().then_some(Short::Kind);
    known(&words)
        .or_else(|| known(&rest))
        .or_else(|| stops(&words).then_some(Short::Stop))
        .or_else(only_kind)
}

fn stops(words: &[&str]) -> bool {
    let is_any = |of: &[&[&str]]| {
        let is = |word: &&&str| of.iter().any(|of| of.contains(word));
        words.iter().filter(is).count()
    };
    let stops = is_any(&[&STOP, indian::STOP]);
    let closed = is_any(&[indian::CLOSED]);
    let does = is_any(&[indian::DO]);
    let around = is_any(&[&AROUND_STOP, indian::POLITE, indian::AROUND_STOP]);
    (stops > 0 || closed > 0 && does > 0) && stops + closed + does + around >= words.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_are(short_word: Option<Short>, all: &[&str]) {
        for words in all {
            assert_eq!(short(words), short_word, "{words}");
        }
    }

    #[test]
    fn a_stop_is_heard_however_someone_calls_it_out() {
        all_are(
            Some(Short::Stop),
            &[
                "Stop.",
                "stop",
                "Stop stop!",
                "stop it",
                "Stop that.",
                "stop now",
                "Please stop.",
                "No, stop!",
                "Okay, stop it please.",
                "Cancel.",
                "cancel that",
                "Wait, stop!",
                "Hey stop",
                "Oh, just stop.",
                "Can you stop?",
                "Could you stop that, please?",
                "Stop right now.",
                "stop right there",
                "Stop immediately!",
                "stop at once",
                "Stop the task.",
                "cancel the task",
                "cancel everything",
                "stop working",
                "I said stop!",
                "Abort.",
                "halt",
                "Enough.",
                "That's enough.",
                "That is enough",
                "No, no, no!",
                "No, don't!",
                "Don't do that.",
                "don’t do it",
                "Never mind.",
                "Leave it.",
            ],
        );
    }

    #[test]
    fn a_word_that_only_sounds_like_a_stop_is_none() {
        for words in [
            "",
            "please",
            "it",
            "Stop the music.",
            "Stop at the second page.",
            "Do not stop.",
            "Don't stop.",
            "Never stop.",
            "Cancel my subscription.",
            "Cancel the order.",
            "Is that enough?",
            "Open the bus stop.",
            "Non-stop.",
            "Don't do that again, click the other one",
            "Never mind the first one, take the second",
            "Leave it open",
        ] {
            assert_ne!(short(words), Some(Short::Stop), "{words}");
        }
    }

    /// Nobody can wait for a translation while something goes wrong.
    #[test]
    fn a_stop_is_heard_in_indian_languages_too() {
        all_are(
            Some(Short::Stop),
            &[
                "रुको।",
                "रुक जाओ",
                "कृपया रुकिए।",
                "बंद करो।",
                "stop करो",
                "நிறுத்து.",
                "நிறுத்துங்க",
                "stop பண்ணு.",
                "ఆపు.",
                "ఆపండి",
                "ನಿಲ್ಲಿಸು.",
                "ನಿಲ್ಲಿಸಿ",
                "നിർത്തൂ.",
                "നിര്‍ത്തൂ",
                "থামো।",
                "বন্ধ করো",
                "थांबा.",
                "રોકો",
                "ਰੁਕੋ।",
                "ବନ୍ଦ କର।",
                "رکو۔",
                "بند کرو",
                "बस",
                "बस करो",
                "अरे रुको",
                "नहीं रुको",
                "रुक जाइए",
                "ज़रा रुको",
                "कैंसिल करो",
                "stop kar do",
                "band kar do",
                "cancel kar do",
                "ruk jao",
                "bas",
                "போதும்",
                "வேண்டாம்",
                "நிறுத்துடா",
                "நிறுத்திடு",
                "உடனே நிறுத்து",
                "கேன்சல் பண்ணு",
                "podhum",
                "stop pannu da",
            ],
        );
        for words in [
            "Chrome बंद करो।",
            "गाना बंद करो",
            "करो",
            "மியூசிக்கை நிறுத்து.",
            "பண்ணு",
            "TV বন্ধ করো",
            // "Closed" in Hindi, and something else in English.
            "band",
            "बस स्टॉप दिखाओ",
        ] {
            assert_ne!(short(words), Some(Short::Stop), "{words}");
        }
    }

    #[test]
    fn what_ended_in_the_middle_goes_on_when_someone_says_so() {
        all_are(
            Some(Short::GoOn),
            &[
                "Keep going.",
                "Go on.",
                "Continue",
                "Please continue.",
                "Okay, go on then.",
                "yes, go on",
                "Yes, continue please.",
                "carry on",
                "Resume.",
                "go ahead",
                "Try again.",
                "Please try it again.",
                "try once more",
                "one more time",
                "Retry",
                "continue the task",
                "Go on with it.",
                "You can continue now.",
                "जारी रखो",
                "फिर से कोशिश करो",
                "phir se karo",
                "தொடரு",
                "மறுபடியும் பண்ணு",
            ],
        );
        all_are(
            None,
            &[
                "Continue with the second page",
                "go on example.com",
                "Try again with another name",
                "Resume the music",
            ],
        );
    }

    #[test]
    fn a_yes_a_no_and_a_moment_are_told_apart() {
        all_are(
            Some(Short::Yes),
            &[
                "Yes.",
                "yeah",
                "Yes, please.",
                "Okay.",
                "ok ok",
                "Sure!",
                "हाँ",
                "ठीक है",
                "ஆமாம்",
                "சரி",
            ],
        );
        all_are(
            Some(Short::No),
            &[
                "No.",
                "Nope",
                "no no",
                "Oh no.",
                "Not that one.",
                "That's wrong.",
                "That is not right",
                "नहीं",
                "இல்லை",
            ],
        );
        all_are(
            Some(Short::Wait),
            &[
                "Wait.",
                "Pause",
                "Hold on.",
                "Wait a second please",
                "One moment.",
                "Give me a minute",
                "एक मिनट",
                "ஒரு நிமிஷம்",
            ],
        );
        all_are(
            None,
            &[
                "Yes, the blue one",
                "No, the other one",
                "Wait for the page",
                "Pause the music",
                "no reply from Sam?",
            ],
        );
    }

    #[test]
    fn kind_words_ask_for_nothing_and_a_goodbye_ends_it() {
        all_are(
            Some(Short::Kind),
            &[
                "Thanks.",
                "Thank you!",
                "Okay, thank you so much.",
                "Thanks a lot",
                "No, thanks.",
                "No, thank you.",
                "Hmm.",
                "um",
                "Great!",
                "Very good.",
                "Well done.",
                "धन्यवाद",
                "நன்றி",
            ],
        );
        all_are(
            Some(Short::Leave),
            &[
                "Bye.",
                "Goodbye!",
                "Okay, bye bye.",
                "That's all.",
                "Thanks, that's all.",
                "That is it, thank you",
                "I'm done.",
                "Go away.",
                "Stop listening.",
                "Close openctrl",
                "அவ்வளவு தான்",
            ],
        );
        all_are(
            None,
            &[
                "",
                "Thank Sam for the cake",
                "Write thank you",
                "good morning Sam",
            ],
        );
    }

    #[test]
    fn who_wants_to_begin_anew_says_so_plainly() {
        all_are(
            Some(Short::Afresh),
            &[
                "Forget that.",
                "Please forget everything.",
                "Forget what I said.",
                "Start over.",
                "Okay, start again from scratch",
                "New conversation",
                "Start a new conversation, please.",
                "Clear the conversation.",
            ],
        );
        all_are(
            None,
            &[
                "forget",
                "Forget that meeting",
                "Start over the video",
                "new chat with Sam",
            ],
        );
    }
}
