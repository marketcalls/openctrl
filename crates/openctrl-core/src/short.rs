//! Short words that are certain without any AI: "stop", "go on", "thanks". They count only if nothing else is said with them.

mod work;

use crate::indian;
use crate::spoken::plain_words;
pub use work::ends_the_work;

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
const AROUND_STOP: [&str; 39] = [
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
    "work",
    "working",
    "agent",
    "agents",
    "coding",
    "of",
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

/// Also in the list for `Short::GoOn`, because a task that ended in the middle goes on with them.
const AGAIN: [&str; 8] = [
    "yes try again",
    "try again",
    "try it again",
    "try that again",
    "try once more",
    "try it once more",
    "one more time",
    "retry",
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
            "no dont do that",
            "no dont do it",
            "no dont do this",
            "never mind",
            "nevermind",
            "leave it",
            "that is enough",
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
            "start a new conversation",
            "clear the conversation",
        ],
    ),
];

/// "Continue" after "pause", as people say it to a player. "Go on" is only for a task.
pub fn goes_on_playing(text: &str) -> bool {
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let words = words.strip_suffix(&["please"]).unwrap_or(&words);
    matches!(words, ["continue" | "resume"] | ["keep", "playing"])
}

/// "Yeah, go on" and "sure, go on" are "yes, go on".
fn with_a_plain_yes(text: &str) -> Vec<String> {
    let mut words = plain_words(text);
    let leading = |word: &String| ["yeah", "yep", "yup", "sure"].contains(&word.as_str());
    let count = match words.as_slice() {
        [of, course, _, ..] if of == "of" && course == "course" => {
            words.remove(0);
            1
        }
        all => all.iter().take_while(|word| leading(word)).count(),
    };
    words[..count].fill("yes".into());
    words
}

pub fn short(text: &str) -> Option<Short> {
    let words = with_a_plain_yes(text).join(" ");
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
        .or_else(|| takes_back(&words).then_some(Short::Stop))
        .or_else(|| stops(&words).then_some(Short::Stop))
        .or_else(|| waits(&words).then_some(Short::Wait))
        .or_else(only_kind)
}

/// Whether they only end something because they say "not needed" or "enough": "வேண்டாம்", "बस दो". Whoever is asked for something
/// answers with them.
pub fn is_enough(text: &str) -> bool {
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_enough = |word: &&str| indian::ENOUGH.contains(word);
    let lists: [&[&str]; 3] = [&STOP, indian::STOP, indian::CLOSED];
    let stops = |word: &&str| lists.iter().any(|list| list.contains(word));
    words.iter().any(is_enough) && !words.iter().any(|word| stops(word) && !is_enough(word))
}

/// Whether they name what has to stop, and it is the task or an agent: "stop the task", "stop working", "stop the agent".
pub fn names_the_task(text: &str) -> bool {
    const NAMES: [&str; 5] = ["task", "work", "working", "agent", "agents"];
    let is_name = |word: &String| {
        let word = word.as_str();
        NAMES.contains(&word) || indian::TASK.contains(&word)
    };
    plain_words(text).iter().any(is_name)
}

/// Whether these words ask to do the same once more, and not only to go on.
pub fn says_again(text: &str) -> bool {
    let words = with_a_plain_yes(text);
    let is = |words: &[String]| {
        let all = words.join(" ");
        AGAIN.iter().chain(indian::AGAIN).any(|it| *it == all)
    };
    let mut rest = words.clone();
    rest.retain(|word| !FILLERS.contains(&word.as_str()));
    is(&words) || is(&rest)
}

/// "Actually, don't", "no wait, don't", "no, better not", "sorry, never mind"
fn takes_back(words: &[&str]) -> bool {
    const TURNS: [&str; 9] = [
        "no", "yes", "wait", "actually", "sorry", "stop", "oops", "hold", "on",
    ];
    let is_turn = |word: &&str| TURNS.contains(word) || FILLERS.contains(word);
    let words = words.strip_suffix(&["please"]).unwrap_or(words);
    let ends: [&[&str]; 11] = [
        &["never", "mind"],
        &["nevermind"],
        &["forget", "it"],
        &["forget", "that"],
        &["leave", "it"],
        &["dont"],
        &["better", "not"],
        &["id", "rather", "not"],
        &["i", "would", "rather", "not"],
        &["i", "changed", "my", "mind"],
        &["ive", "changed", "my", "mind"],
    ];
    ends.iter().any(|end| {
        let before = words.strip_suffix(*end);
        before.is_some_and(|before| before.iter().all(is_turn))
    })
}

fn stops(words: &[&str]) -> bool {
    let has = |lists: &[&[&str]]| {
        let is = |word: &&str| lists.iter().any(|list| list.contains(word));
        words.iter().any(is)
    };
    // "इसे बंद करो" is for a window that is to be closed.
    let is_closed = has(&[indian::CLOSED]) && has(&[indian::DO]) && !has(&[indian::WHAT_STOPS]);
    let lists: [&[&str]; 9] = [
        &STOP,
        &AROUND_STOP,
        indian::STOP,
        indian::CLOSED,
        indian::DO,
        indian::POLITE,
        indian::AROUND_STOP,
        indian::WHAT_STOPS,
        indian::TASK,
    ];
    let is_known = |word: &&str| lists.iter().any(|list| list.contains(word));
    (has(&[&STOP, indian::STOP]) || is_closed) && words.iter().all(is_known)
}

/// Whether one of the words asks to wait, and nothing else is said with it: "No, wait", "hold on a second", "one sec".
fn waits(words: &[&str]) -> bool {
    /// They ask for nothing alone.
    const AROUND: [&str; 6] = ["yeah", "nope", "nah", "give", "me", "need"];
    let is_around = |word: &str| {
        let lists: [&[&str]; 10] = [
            &AROUND,
            &AROUND_STOP,
            &FILLERS,
            &STOP,
            indian::STOP,
            indian::AROUND_STOP,
            indian::WHAT_STOPS,
            indian::POLITE,
            indian::LEADS,
            indian::NO,
        ];
        // "Do" is also English, and says to do something.
        let does = indian::DO.contains(&word) && !["do", "दो"].contains(&word);
        does || lists.iter().any(|list| list.contains(&word))
    };
    let mut rest = words;
    let mut asks = false;
    while let [word, ..] = rest {
        let (length, does) = match rest {
            ["hold" | "hang", "on", ..] | ["hold", "up", ..] | ["not", "yet", ..] => (2, true),
            ["wait" | "hold" | "pause", ..] => (1, true),
            ["a", "bit" | "little", ..] => (2, false),
            ["stop", "for", time @ ..] if let Some(length) = moment(time) => (length + 2, true),
            ["for", time @ ..] if let Some(length) = moment(time) => (length + 1, false),
            time if let Some(length) = moment(time) => (length, true),
            [a_little, time, ..] if indian::is_a_while(a_little, time) => (2, true),
            _ if indian::WAIT.contains(word) => (1, true),
            _ if is_around(word) => (1, false),
            _ => return false,
        };
        asks |= does;
        rest = &rest[length..];
    }
    asks
}

/// How many words say "one second" at the beginning. "Second" alone could be the second one of something.
fn moment(words: &[&str]) -> Option<usize> {
    const UNITS: [&str; 5] = ["second", "sec", "moment", "minute", "min"];
    let [one, unit, rest @ ..] = words else {
        return None;
    };
    let is_indian = indian::ONE.contains(one);
    let is_one = is_indian || ["a", "one"].contains(one);
    let is_moment = is_one && (UNITS.contains(unit) || indian::MOMENT.contains(unit));
    // "एक मिनट दो" is "give me a minute".
    let gives = is_indian && rest.first().is_some_and(|word| indian::DO.contains(word));
    is_moment.then_some(if gives { 3 } else { 2 })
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
                "Actually, don't.",
                "No wait, don't!",
                "Oh no, please don't",
                "Sorry, don't.",
                "Actually don't, please.",
                "No, better not.",
                "Better not",
                "No, never mind.",
                "Actually, never mind.",
                "Oh no, never mind!",
                "Wait, nevermind",
                "Sorry, forget it.",
                "No, forget that please",
                "Actually, leave it.",
                "Yes, never mind.",
                "Yeah, stop.",
                "I'd rather not.",
                "I changed my mind.",
                "Actually I changed my mind",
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
    fn a_no_with_a_dont_behind_it_is_a_stop_too() {
        all_are(
            Some(Short::Stop),
            &[
                "No, don't do it.",
                "no, don’t do that",
                "No! Don't do this!",
            ],
        );
        assert_eq!(short("No, don't delete it"), None);
    }

    #[test]
    fn once_more_is_not_the_same_as_going_on() {
        for words in [
            "Yeah no",
            "Of course not",
            "Yeah, the blue one",
            "Sure thing",
        ] {
            assert_eq!(short(words), None, "{words}");
        }
        for words in [
            "Try again.",
            "Yeah, try again",
            "please retry",
            "One more time",
            "फिर से करो",
            "thirumba pannu",
        ] {
            assert!(says_again(words), "{words}");
            assert_eq!(short(words), Some(Short::GoOn), "{words}");
        }
        for words in [
            "Go on.",
            "continue",
            "do it",
            "yes",
            "try again with the other one",
            "जारी रखो",
        ] {
            assert!(!says_again(words), "{words}");
        }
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
            "No, never mind the first one",
            "Forget it",
            "No, leave it open",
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
                "മതി",
                "മതി, നിർത്തൂ",
                "mathi, stop pannu",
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
            "Mathi",
        ] {
            assert_ne!(short(words), Some(Short::Stop), "{words}");
        }
    }

    /// The task and everything else that runs, in the words that people use for it in each language. And an agent that thinks.
    #[test]
    fn a_stop_says_what_has_to_stop() {
        all_are(
            Some(Short::Stop),
            &[
                "Stop all of it.",
                "stop the work",
                "Stop the agent.",
                "stop the coding agent",
                "Please stop all agents",
                "सब कुछ रोको",
                "इसे रोको",
                "इसे रोक दो",
                "उसे रोकिए",
                "रद्द करो",
                "मत करो",
                "ऐसा मत करो",
                "एजेंट को रोको",
                "काम को रोक दो",
                "sab kuch roko",
                "ise roko",
                "mat karo",
                "எல்லாத்தையும் நிறுத்து",
                "அதை நிறுத்து",
                "இதை நிறுத்துங்க",
                "நிறுத்திடுங்க",
                "நிறுத்தவும்",
                "நில்லு",
                "பண்ணாதே",
                "ரத்து செய்",
                "ஏஜென்ட்டை நிறுத்து",
                "adhai niruthu",
                "ellathaiyum niruthidu",
            ],
        );
        for words in [
            // To a window, and not to what runs.
            "इसे बंद करो",
            "सब बंद करो",
            "सब कुछ मिटा दो",
            "रुको मत",
            "मत रोको",
            "நிறுத்தாதே",
            "எல்லாத்தையும் மூடு",
            "Stop the agent from writing",
            "Write to the agent",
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
                "Yeah, go on.",
                "yeah do that",
                "Yep, continue",
                "Sure, go ahead.",
                "Of course, go on",
                "Yup, keep going please",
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

    /// Otherwise the task goes on, with "wait, wait" as a new instruction.
    #[test]
    fn a_wait_is_heard_however_someone_calls_it_out() {
        all_are(
            Some(Short::Wait),
            &[
                "Wait, wait!",
                "wait wait wait",
                "No, wait",
                "No no, wait.",
                "Oh wait, no.",
                "Okay, wait please.",
                "Yes, wait.",
                "I said wait!",
                "Can you wait?",
                "Can you wait a moment, please?",
                "Hold on a second",
                "Hold on, hold on!",
                "Hold it right there.",
                "Hang on a sec",
                "Hang on one minute",
                "Hold.",
                "Pause it.",
                "Pause for a moment",
                "Just a second",
                "Just a minute, please.",
                "One sec",
                "one second, one second",
                "A moment, please.",
                "No, just a moment.",
                "wait just one second",
                "Wait for a moment.",
                "wait a bit",
                "I need a second.",
                "Give me a sec",
                "just give me one minute",
                "Not yet.",
                "No, not yet!",
                "Stop, one second.",
                "Stop for a second.",
            ],
        );
        all_are(
            Some(Short::Wait),
            &[
                "एक सेकंड",
                "एक सेकेंड रुको",
                "रुको, एक मिनट।",
                "अरे एक मिनट",
                "नहीं, एक मिनट!",
                "एक मिनट, एक मिनट",
                "बस एक मिनट",
                "एक मिनट दो",
                "मुझे एक मिनट दीजिए",
                "वेट करो",
                "wait karo",
                "arre ek second",
                "ek sec",
                "ek minute do",
                "ruko ek minute",
                "एक मिनिट थांबा",
                "ஒரு செகண்ட்",
                "ஒரு நிமிஷம் இருங்க",
                "இரு இரு",
                "கொஞ்சம் இரு",
                "கொஞ்சம் பொறு",
                "வெயிட் பண்ணு",
                "wait pannu da",
                "oru second",
                "oru nimisham iru",
                "இல்ல, ஒரு நிமிஷம்",
                "ఒక్క నిమిషం",
                "ఒక నిమిషం ఆగండి",
                "okka nimisham",
                "ಒಂದು ನಿಮಿಷ",
                "ondu nimisha",
                "ഒരു മിനിറ്റ്",
                "ഒരു നിമിഷം",
                "এক মিনিট",
                "এক সেকেন্ড",
                "એક મિનિટ",
                "ਇੱਕ ਮਿੰਟ",
                "ایک منٹ",
                "इंतज़ार करो",
                "इंतजार करो",
                "थोड़ी देर रुको",
                "कुछ देर रुकिए",
                "thodi der ruko",
                "காத்திரு",
                "காத்திருங்க",
                "கொஞ்ச நேரம் நிறுத்து",
                "konja neram iru",
            ],
        );
    }

    /// These say what to do, so the task has to hear them.
    #[test]
    fn a_wish_with_a_wait_in_it_is_no_wait() {
        for words in [
            "No, the second one",
            "The second one.",
            "second",
            "one",
            "No, a second one",
            "no, one",
            "a bit",
            "for a minute",
            "two minutes",
            "Wait for the page",
            "Wait for Sam",
            "Wait two minutes",
            "Wait, do that",
            "Wait, do it now.",
            "Wait, not that one",
            "No wait, open the other one",
            "Pause the music",
            "Pause the video for a second",
            "Hold the shift key",
            "Hold on to the first one",
            "Hold that thought",
            "Set it to one minute",
            "One minute later",
            "a moment ago",
            "not yet sent",
            "एक",
            "एक और",
            "एक मिनट बाद करो",
            "एक मिनट का टाइमर लगाओ",
            "Sam का इंतज़ार करो",
            "थोड़ी देर बाद करो",
            "கொஞ்ச நேரம் கழிச்சு பண்ணு",
            "ஒரு",
            "ஒரு நிமிஷம் கழிச்சு பண்ணு",
            "oru second kazhichu",
        ] {
            assert_ne!(short(words), Some(Short::Wait), "{words}");
        }
        all_are(
            Some(Short::Stop),
            &["Wait, stop!", "stop, wait", "ज़रा रुको", "No, wait, stop it."],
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
                // In the app in front, and openctrl calls nothing of its own a chat.
                "New chat.",
                "start a new chat",
            ],
        );
    }
}
