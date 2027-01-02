//! Words that end the work that runs now, and mean something else as long as nothing does: "stop the presentation" is also for a talk
//! that somebody gives.

use super::{AROUND_STOP, FILLERS, Short, short};
use crate::indian;
use crate::spoken::plain_words;

/// Whether somebody who says this while openctrl works wants that to end. Each [`Short::Stop`] does.
pub fn ends_the_work(text: &str) -> bool {
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    short(text) == Some(Short::Stop) || names_the_work(&words) || indian::ends_the_work(&words)
}

/// "Stop making slides", "quit", "end it"
fn names_the_work(words: &[&str]) -> bool {
    const STOPS: [&str; 4] = ["stop", "halt", "abort", "quit"];
    const DOING: [&str; 10] = [
        "making", "writing", "creating", "building", "typing", "drawing", "doing", "with", "my",
        "on",
    ];
    /// What openctrl makes for somebody.
    const MADE: [&str; 15] = [
        "slide",
        "slides",
        "presentation",
        "presentations",
        "deck",
        "story",
        "poem",
        "letter",
        "text",
        "report",
        "essay",
        "document",
        "mail",
        "email",
        "message",
    ];
    let is_around = |word: &&str| AROUND_STOP.contains(word) || FILLERS.contains(word);
    let begins = words.iter().position(|word| !is_around(word));
    let Some(begins) = begins else {
        return false;
    };
    match &words[begins..] {
        // "End the story" can say how it goes on.
        ["end", "it" | "this" | "that" | "everything", rest @ ..] => rest.iter().all(is_around),
        [stops, rest @ ..] if STOPS.contains(stops) => rest
            .iter()
            .all(|word| is_around(word) || DOING.contains(word) || MADE.contains(word)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_being_made_can_be_stopped_by_its_name() {
        for words in [
            "stop",
            "Stop the slides.",
            "stop the presentation",
            "Stop making slides!",
            "please stop making the presentation",
            "stop writing",
            "Okay, stop writing the story now",
            "stop working on my letter",
            "quit",
            "Quit it.",
            "end it",
            "Just end this now",
            "इसे बंद करो",
            "सब कुछ बंद करो",
            "लिखना बंद करो",
            "स्लाइड्स बनाना बंद करो",
            "प्रेज़ेंटेशन रोको",
            "कहानी को रोक दो",
            "likhna band karo",
            "sab band karo na",
            "எழுதுறதை நிறுத்து",
            "ஸ்லைடு பண்றதை நிறுத்து",
            "பிரசன்டேஷனை நிறுத்து",
            "கதையை நிறுத்திடு",
        ] {
            assert!(ends_the_work(words), "{words}");
        }
    }

    /// They say more about the work, or are for something else.
    #[test]
    fn what_says_how_the_work_goes_on_ends_nothing() {
        for words in [
            "",
            "please",
            "the slides",
            "stop after the third slide",
            "stop the music",
            "end the story with a joke",
            "end the story",
            "stop the slides from moving",
            "don't stop writing",
            "quit the calculator",
            "write a stop sign",
            "स्लाइड्स बनाओ",
            "गाना बंद करो",
            "दूसरी स्लाइड के बाद रोको",
            "लिखना मत रोको",
            // Behind a verb of Bengali, "na" says not to do it.
            "bandh koro na",
            "sab bandh koro na",
            "stop koro na",
            "கதையை எழுது",
            "பாட்டை நிறுத்து",
        ] {
            assert!(!ends_the_work(words), "{words}");
        }
    }
}
