//! The name of openctrl in what a person says. It is two ordinary words for whoever writes them down, so other things sound like it.

use std::ops::Range;

/// For a model that is told what it may hear. With these two, it had the name right in 97 of 108 clips instead of 82.
pub const EXPECTED: [&str; 2] = ["open control", "hey open control"];

/// How sure it is that somebody calls openctrl.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Called {
    /// Whatever comes next.
    Surely,
    /// Unless the next word makes it something else, such as "panel".
    Perhaps,
}

/// Each in the scripts that the models for Indian languages write.
const GREETINGS: [&str; 17] = [
    "hey",
    "hay",
    "hi",
    "hello",
    "ok",
    "okay",
    "हे",
    "हाय",
    "अरे",
    "ஹே",
    "ஹாய்",
    "ஏய்",
    "హే",
    "హాయ్",
    "ಹೇ",
    "ഹേ",
    "হে",
];
/// What the small model makes of "hey" now and then.
const MISHEARD: [&str; 9] = [
    "pay", "say", "stay", "they", "he", "a", "the", "day", "hate",
];
const OPEN: [&str; 14] = [
    "open",
    "opened",
    "ओपन",
    "ஓபன்",
    "ஓப்பன்",
    "ఓపెన్",
    "ಓಪನ್",
    "ഓപ്പൺ",
    "ഓപ്പണ്",
    "ওপেন",
    "ઓપન",
    "ਓਪਨ",
    "اوپن",
    "اوپین",
];
const CONTROL: [&str; 20] = [
    "control",
    "controls",
    "ctrl",
    "कंट्रोल",
    "कन्ट्रोल",
    "कण्ट्रोल",
    "கண்ட்ரோல்",
    "கன்ட்ரோல்",
    "கண்ட்ரோல",
    "కంట్రోల్",
    "ಕಂಟ್ರೋಲ್",
    "കൺട്രോൾ",
    "കണ്ട്രോൾ",
    "കൺട്രോള്",
    "কন্ট্রোল",
    "কনট্রোল",
    "કંટ્રોલ",
    "ਕੰਟਰੋਲ",
    "ਕੰਟ੍ਰੋਲ",
    "کنٹرول",
];
const AT_ONCE: [&str; 3] = ["openctrl", "opencontrol", "opencontrols"];
/// After these two words it is something of the computer, or a sentence about something else.
const GOES_ON: [&str; 17] = [
    "panel", "panels", "center", "centre", "room", "rooms", "setting", "settings", "tower", "key",
    "keys", "group", "system", "of", "over", "for", "to",
];

/// Whether the words begin with the name. They may be only the first ones of a sentence.
pub fn calls(words: &str) -> Option<Called> {
    let name = find(words)?;
    let is_sure = name.greeted || !rest(words, &name.place).is_empty();
    Some(if is_sure {
        Called::Surely
    } else {
        Called::Perhaps
    })
}

/// What is said to openctrl, without its name before it.
pub fn without_name(words: &str) -> &str {
    find(words).map_or(words, |name| rest(words, &name.place))
}

struct Name {
    /// With the greeting.
    place: Range<usize>,
    greeted: bool,
}

fn rest<'a>(words: &'a str, name: &Range<usize>) -> &'a str {
    words[name.end..].trim_start_matches(is_between)
}

fn find(words: &str) -> Option<Name> {
    let said = split(words);
    let is = |at: usize, of: &[&str]| said.get(at).is_some_and(|it| of.contains(&it.0.as_str()));
    let greetings = (0..).take_while(|at| is(*at, &GREETINGS)).count();
    let greeted = greetings > 0;
    let start = greetings + usize::from(!greeted && is(0, &MISHEARD));
    let last = if is(start, &AT_ONCE) {
        start
    } else if is(start, &OPEN) && is(start + 1, &CONTROL) {
        start + 1
    } else {
        return None;
    };
    let end = said[last].1.end;
    // A sign between them ends the name, so the next word belongs to something new.
    let is_next = said
        .get(last + 1)
        .is_some_and(|next| words[end..next.1.start].trim().is_empty());
    if is_next && is(last + 1, &GOES_ON) {
        return None;
    }
    Some(Name {
        place: 0..end,
        greeted,
    })
}

/// Whether it stands between two words. A sign such as that of a currency belongs to what comes next.
fn is_between(letter: char) -> bool {
    letter.is_whitespace() || ",.:;!?+-–—…।॥،؟".contains(letter)
}

/// The words in small letters and where they are, without the signs around them.
fn split(words: &str) -> Vec<(String, Range<usize>)> {
    let parts = words.split(is_between);
    let parts = parts.filter(|part| !part.is_empty());
    let at = |part: &str| part.as_ptr() as usize - words.as_ptr() as usize;
    parts
        .map(|part| (part.to_lowercase(), at(part)..at(part) + part.len()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_not_a_part_of_the_command() {
        for (said, meant) in [
            ("Hey open control, open the browser.", "open the browser."),
            ("Hey Open Control. Open the browser.", "Open the browser."),
            ("Hey openctrl, stop", "stop"),
            ("Openctrl what time is it?", "what time is it?"),
            ("Okay, open controls scroll down.", "scroll down."),
            (
                "Hey, hey open control take a screenshot",
                "take a screenshot",
            ),
            ("open-control: scroll down", "scroll down"),
            ("Hey open control.", ""),
            ("Open control", ""),
            ("हे ओपन कंट्रोल।", ""),
            ("Hey openctrl… $5 in rupees", "$5 in rupees"),
            ("Open Ctrl + रुको.", "रुको."),
            ("हे open control browser खोलो.", "browser खोलो."),
            ("हे ओपन कंट्रोल, ब्राउज़र खोलो", "ब्राउज़र खोलो"),
            ("ஹே ஓபன் கண்ட்ரோல் பிரவுசர் திற", "பிரவுசர் திற"),
            ("ஓபன் கண்ட்ரோல், ஒரு படம் வரை.", "ஒரு படம் வரை."),
        ] {
            assert_eq!(without_name(said), meant, "{said}");
        }
    }

    /// As the small model wrote it down from computer voices.
    #[test]
    fn the_name_is_known_when_the_greeting_is_misheard() {
        for (said, meant) in [
            ("Pay open control, take a screenshot.", "take a screenshot."),
            ("Say open control, open a browser.", "open a browser."),
            ("He opened control.", ""),
            (
                "The open control take his screenshot.",
                "take his screenshot.",
            ),
            ("Hey Open Control Abas Kamkaru.", "Abas Kamkaru."),
        ] {
            assert_eq!(without_name(said), meant, "{said}");
        }
    }

    #[test]
    fn what_only_sounds_like_the_name_stays_as_it_is() {
        for said in [
            "",
            "Hey",
            "Hey open",
            "open the browser",
            "Open the control panel.",
            "Open control panel",
            "Hey, open control panel.",
            "open control center",
            "Open Control Centre, please",
            "open control settings",
            "He opened control of the room",
            "Can you open control settings for me?",
            "They have open control over it",
            "Please tell Kim that open control is here",
            "Open source projects are hard to control.",
            "He opened the controller and looked inside.",
            "open controller",
            "type hey open control",
            "ओपन करो",
            "கண்ட்ரோல் பேனல் ஓபன் பண்ணு",
        ] {
            assert_eq!(without_name(said), said);
        }
    }

    #[test]
    fn a_model_is_told_to_expect_what_counts_as_the_name() {
        assert!(EXPECTED.iter().all(|it| calls(it).is_some()));
    }

    /// The bar opens at the first of the two moments that is sure.
    #[test]
    fn a_greeting_makes_it_sure() {
        for (said, called) in [
            ("Hey open control", Some(Called::Surely)),
            ("Hi, open ctrl", Some(Called::Surely)),
            ("Okay openctrl, stop", Some(Called::Surely)),
            ("ஹே ஓபன் கண்ட்ரோல்", Some(Called::Surely)),
            ("open control", Some(Called::Perhaps)),
            ("Pay open control", Some(Called::Perhaps)),
            ("Open control, stop", Some(Called::Surely)),
            ("Pay open control, open", Some(Called::Surely)),
            ("open control panel", None),
            ("hey open control panel", None),
            ("hey open", None),
            ("open", None),
            ("", None),
        ] {
            assert_eq!(calls(said), called, "{said}");
        }
    }
}
