//! "Isko theek karo", "இத சுருக்கமா எழுது": whether a request wants something changed that is there already.

use super::super::{WRITE, is};
use super::{DO_NOT, GIVE, NOT, NOT_NEEDED, done, words};

/// Orders in one word. Some have "give" behind them.
const CHANGE: &[&str] = &[
    "बदलो",
    "बदलिए",
    "सुधारो",
    "सुधारिए",
    "जोड़ो",
    "डालो",
    "भरो",
    "badlo",
    "sudharo",
    "sudhaaro",
    "jodo",
    "daalo",
    "dalo",
    "bharo",
    "மாத்து",
    "மாத்துங்க",
    "மாத்திடு",
    "மாற்று",
    "மாற்றவும்",
    "திருத்து",
    "திருத்துங்க",
    "சுருக்கு",
    "சேர்",
    "சேர்த்துடு",
    "maathu",
    "maathunga",
    "maathidu",
    "maatru",
    "thiruthu",
    "thiruthunga",
    "surukku",
    "serthudu",
    "ezhudhu",
    "ezhudhunga",
    "ezhuthunga",
    "ezhudu",
    "మార్చు",
    "మార్చండి",
    "marchu",
    "ಬದಲಾಯಿಸು",
    "ತಿದ್ದು",
    "badalayisu",
    "bareyiri",
    "മാറ്റൂ",
    "തിരുത്തൂ",
    "বদলাও",
    "બદલો",
    "ਬਦਲੋ",
];
/// With "give" behind them
const BEGUN: &[&str] = &[
    "लिख",
    "बदल",
    "सुधार",
    "जोड़",
    "डाल",
    "भर",
    "likh",
    "badal",
    "sudhar",
    "jod",
    "daal",
    "bhar",
];
/// With "do" behind them
const WITH_DO: &[&str] = &[
    "ठीक",
    "सही",
    "छोटा",
    "छोटी",
    "बड़ा",
    "लंबा",
    "आसान",
    "अनुवाद",
    "एडिट",
    "चेंज",
    "theek",
    "thik",
    "sahi",
    "chhota",
    "chota",
    "bada",
    "lamba",
    "aasaan",
    "anuvad",
    "edit",
    "change",
    "correct",
    "fix",
    "translate",
    "update",
    "add",
    "replace",
    "rewrite",
    "shorten",
    "format",
    "convert",
    "short",
    "simple",
    "formal",
    "சரி",
    "சின்னதா",
    "எளிமையா",
    "எடிட்",
    "சேஞ்ச்",
    "sari",
    "chinnadha",
];

/// Only if nothing in it says no, because "change nothing" has the same words.
pub fn wants_a_change(text: &str) -> bool {
    text.lines().any(|line| {
        let words = words(line);
        let plain: Vec<_> = words.iter().map(|word| word.plain.as_str()).collect();
        let says_no = plain.iter().any(|word| {
            is(NOT, word) || is(NOT_NEEDED, word) || DO_NOT.iter().any(|end| word.ends_with(end))
        });
        let asks = line.trim_end().ends_with(['?', '؟']);
        !says_no && !asks && (0..plain.len()).any(|at| changes(&plain[at..]))
    })
}

fn changes(words: &[&str]) -> bool {
    let next = words.get(1).copied().unwrap_or_default();
    let is_whole = |word: &str| is(CHANGE, word) || is(WRITE, word) && !is(BEGUN, word);
    is_whole(words[0])
        || is(BEGUN, words[0]) && is(GIVE, next)
        || is(WITH_DO, words[0]) && done(&words[1..]).is_some()
}
