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
const GOES_ON: [&str; 29] = [
    "panel", "panels", "center", "centre", "room", "rooms", "setting", "settings", "tower", "key",
    "keys", "group", "system", "sheet", "sheets", "menu", "menus", "app", "apps", "window",
    "windows", "file", "files", "document", "bar", "of", "over", "for", "to",
];

/// What other models make of "control" now and then, after "open and".
const ROLL: [&str; 7] = ["roll", "rolls", "role", "troll", "floor", "lock", "drol"];
const JOINS: [&str; 4] = ["and", "in", "an", "on"];
/// So many words may stand before the name where somebody has heard it: "of the open control".
const BEFORE: usize = 3;

/// Whether the words begin with the name. They may be only the first ones of a sentence.
pub fn calls(words: &str) -> Option<Called> {
    let said = split(words);
    let name = find(words, &said)?;
    let is_sure = name.is_one_word || name.last + 1 < said.len();
    Some(if is_sure {
        Called::Surely
    } else {
        Called::Perhaps
    })
}

/// What is said to openctrl, without its name before it. "Open control sheet" may mean a sheet, so it stays as it is.
pub fn without_name(words: &str) -> &str {
    let mut left = words;
    loop {
        let said = split(left);
        let Some(name) = find(left, &said) else {
            return left;
        };
        let end = said[name.last].1.end;
        let next = said.get(name.last + 1);
        let has_sign = next.is_some_and(|next| !left[end..next.1.start].trim().is_empty());
        // Of a game, or on a page.
        let is_many = said[name.last].0 == "controls";
        if is_many && !(name.is_greeted || has_sign) {
            return left;
        }
        left = rest(left, end);
    }
}

/// The same for a sentence in which another model has heard the name already, so it is there, however it is written now. Nothing if
/// it cannot be found: then nobody knows where the order begins.
pub fn after_name(words: &str) -> Option<&str> {
    let said = split(words);
    let is = |at: usize, of: &[&str]| said.get(at).is_some_and(|it| of.contains(&it.0.as_str()));
    let sounds_like_it =
        |at: usize| (is(at, &OPEN) && is(at + 1, &JOINS) && is(at + 2, &ROLL)).then_some(at + 2);
    let last = (0..=BEFORE).find_map(|at| ends(words, &said, at));
    let last = last.or_else(|| (0..=BEFORE).find_map(sounds_like_it))?;
    Some(without_name(rest(words, said[last].1.end)))
}

struct Name {
    /// The number of its last word.
    last: usize,
    is_greeted: bool,
    /// No other words sound like that.
    is_one_word: bool,
}

fn rest(words: &str, end: usize) -> &str {
    words[end..].trim_start_matches(is_between)
}

type Said = (String, Range<usize>);

fn find(words: &str, said: &[Said]) -> Option<Name> {
    let is = |at: usize, of: &[&str]| said.get(at).is_some_and(|it| of.contains(&it.0.as_str()));
    let greetings = (0..).take_while(|at| is(*at, &GREETINGS)).count();
    let start = greetings + usize::from(greetings == 0 && is(0, &MISHEARD));
    Some(Name {
        last: ends(words, said, start)?,
        is_greeted: start > 0,
        is_one_word: is(start, &AT_ONCE),
    })
}

/// The last word of the name, if it begins with the word `start`.
fn ends(words: &str, said: &[Said], start: usize) -> Option<usize> {
    let is = |at: usize, of: &[&str]| said.get(at).is_some_and(|it| of.contains(&it.0.as_str()));
    let last = if is(start, &AT_ONCE) {
        start
    } else if is(start, &OPEN) && is(start + 1, &CONTROL) {
        start + 1
    } else {
        return None;
    };
    // A sign between them ends the name, so the next word belongs to something new.
    let goes_on = said.get(last + 1).is_some_and(|next| {
        words[said[last].1.end..next.1.start].trim().is_empty() && is(last + 1, &GOES_ON)
    });
    (!goes_on).then_some(last)
}

/// Whether it stands between two words. A sign such as that of a currency belongs to what comes next.
fn is_between(letter: char) -> bool {
    letter.is_whitespace() || ",.:;!?+-–—…।॥،؟".contains(letter)
}

/// The words in small letters and where they are, without the signs around them.
fn split(words: &str) -> Vec<Said> {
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

    /// Said to the open bar. Nobody needs the name there, so what may mean something else stays whole.
    #[test]
    fn a_command_that_only_begins_like_the_name_keeps_its_words() {
        // Many models write no signs.
        let said = "open control take a screenshot";
        assert_eq!(without_name(said), "take a screenshot");
        assert_eq!(without_name("Open controls, scroll down"), "scroll down");
        for said in [
            "open control window",
            "open control file in the editor",
            "Open control sheet",
            "open control menu",
            "Open Control app",
            "Open controls",
            "Open controls.",
            "open controls in the browser",
        ] {
            assert_eq!(without_name(said), said);
        }
    }

    #[test]
    fn the_name_may_be_said_twice() {
        let said = "Hey open control, hey openctrl, open the browser";
        assert_eq!(without_name(said), "open the browser");
        assert_eq!(after_name(said), Some("open the browser"));
        assert_eq!(
            without_name("Hey openctrl, open control panel"),
            "open control panel"
        );
    }

    /// The small model has heard the name, and now another one writes down the same sound. As they wrote it for computer voices.
    #[test]
    fn where_the_name_was_heard_it_is_found_however_it_is_written() {
        for (said, meant) in [
            ("K open control open the browser", "open the browser"),
            ("K open control", ""),
            ("Hit open control, open the browser", "open the browser"),
            ("Of the open control slow down", "slow down"),
            ("A open and lock stop", "stop"),
            ("Hey, open and roll, stop!", "stop!"),
            ("Open and roll what time visit.", "what time visit."),
            ("Oakley open and floor sclaw down.", "sclaw down."),
            ("They opened and floor, stop!", "stop!"),
            ("Open control what time is it", "what time is it"),
            ("Open controls scroll down", "scroll down"),
            ("ஹே ஓபன் கண்ட்ரோல் பிரவுசர் திற", "பிரவுசர் திற"),
        ] {
            assert_eq!(after_name(said), Some(meant), "{said}");
        }
    }

    /// Then nobody knows where the order begins, and a wrong one would run.
    #[test]
    fn without_the_name_nothing_of_the_sentence_counts() {
        for said in [
            "",
            "Hey",
            "Hey open",
            "Hey open control panel",
            "Hey open patrol delete it",
            "open the browser",
            "please go to the shop and open control",
        ] {
            assert_eq!(after_name(said), None, "{said}");
        }
    }

    #[test]
    fn a_model_is_told_to_expect_what_counts_as_the_name() {
        assert!(EXPECTED.iter().all(|it| calls(it).is_some()));
    }

    /// "Panel" may still come, also after a greeting.
    #[test]
    fn the_next_word_makes_it_sure() {
        for (said, called) in [
            ("Hey open control", Some(Called::Perhaps)),
            ("Hi, open ctrl", Some(Called::Perhaps)),
            ("Hey openctrl", Some(Called::Surely)),
            ("Hey open control, open", Some(Called::Surely)),
            ("Okay openctrl, stop", Some(Called::Surely)),
            ("ஹே ஓபன் கண்ட்ரோல்", Some(Called::Perhaps)),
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
