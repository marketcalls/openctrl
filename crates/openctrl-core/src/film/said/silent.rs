//! The few words that count while openctrl's own player plays. The microphone hears the video as well, and nobody can tell whose voice a
//! word is. So each of them does only one thing, and that does no harm if it was the video: it makes the player silent. Then everything
//! that is said counts as always, because nothing plays any more.

use super::{Said, Seen, understand};
use crate::film::Order;
use crate::name::calls;
use crate::short::{Short, short};
use crate::spoken::plain_words;

/// "Here", for whoever wants to say something about this moment.
const HERE: [&str; 24] = [
    "here",
    "right here",
    "just here",
    "there",
    "right there",
    "over here",
    "here please",
    "यहाँ",
    "यहां",
    "यहीं",
    "यहाँ पर",
    "यहां पर",
    "yahan",
    "yahaan",
    "yahin",
    "yahan par",
    "இங்கே",
    "இங்க",
    "இங்கேயே",
    "inge",
    "inga",
    "ఇక్కడ",
    "ಇಲ್ಲಿ",
    "ഇവിടെ",
];

/// Whether a sentence is nothing but one of those words, or begins with the name of openctrl. What follows the name does not count, because
/// it may be the video that says it.
pub fn makes_silent(text: &str) -> bool {
    let plays = Seen {
        plays: true,
        ..Seen::default()
    };
    let is_here = || HERE.contains(&plain_words(text).join(" ").as_str());
    matches!(short(text), Some(Short::Stop | Short::Wait))
        || calls(text).is_some()
        || is_here()
        || understand(text, &plays) == Said::Orders(vec![Order::Pause])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_words_and_the_name_make_it_silent() {
        for text in [
            "Stop.",
            "stop",
            "Stop it.",
            "Stop here!",
            "pause",
            "Pause the video.",
            "Wait.",
            "wait a second",
            "Here.",
            "Right here!",
            "stop playing",
            "hold on",
            "रुको",
            "रुको।",
            "बस",
            "ठहरो",
            "ruko",
            "यहाँ",
            "yahan",
            "நிறுத்து",
            "niruthu",
            "இங்கே",
            "inge",
            "openctrl",
            "Hey openctrl, cut everything before here.",
            "openctrl, send it to Mara",
        ] {
            assert!(makes_silent(text), "{text}");
        }
    }

    /// Or a video with somebody who explains something would stop at every second sentence.
    #[test]
    fn what_a_video_usually_says_does_not() {
        for text in [
            "",
            "Here you see the bill.",
            "Stop the car!",
            "Click here.",
            "And then you wait for the mail",
            "Cut it out.",
            "Delete it.",
            "save it",
            "send it to Mara",
            "close it",
            "Play",
            "Go on.",
            "Yes.",
            "undo",
            "Open the calculator.",
            "यहाँ आओ",
            "இங்கே பாருங்கள்",
        ] {
            assert!(!makes_silent(text), "{text}");
        }
    }
}
