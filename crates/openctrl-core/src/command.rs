//! What a typed command means, as far as that is certain without any AI. In English, and a few commands also in Indian
//! languages.

use crate::address::{Address, Refused};
use crate::indian;
use crate::local::{self, Local};
use crate::spoken::plain_words;
use crate::touch::{self, Touch};
use crate::wish::Wish;
use std::path::PathBuf;

/// An app on this computer, with the name that the person sees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Meaning {
    Open(App),
    /// Something with the computer itself or with an app, without opening one.
    Do(Local),
    /// Something in the window in front. Whether it is there shows only when it is done.
    Touch(Touch),
    Visit(Address),
    /// The words fit more than one app. The person chooses.
    Several(Vec<App>),
    Refused(Refused),
    Unknown,
}

/// What was said, whatever the language. A translation is not always as short as the words themselves.
pub fn meant(wish: &Wish, apps: &[App]) -> Meaning {
    match understand(wish.in_english(), apps) {
        Meaning::Unknown if wish.english.is_some() => understand(&wish.words, apps),
        // Whoever dictates in Tamil does not want to read it in English.
        Meaning::Touch(Touch::Type(..)) if wish.english.is_some() => {
            match understand(&wish.words, apps) {
                Meaning::Touch(touch) => Meaning::Touch(touch),
                _ => Meaning::Unknown,
            }
        }
        meaning => meaning,
    }
}

/// Only a command that matches completely counts. "Open my mail and reply to Sam" is for the AI.
pub fn understand(text: &str, apps: &[App]) -> Meaning {
    let english = indian::in_english(text);
    let text = english.as_deref().unwrap_or(text);
    // A question mark is none of the address before it.
    let text = text.trim_end_matches(|c: char| c.is_whitespace() || ".,!?".contains(c));
    match exact(text, apps) {
        Meaning::Unknown => exact(&bare(text), apps),
        meaning => meaning,
    }
}

fn exact(text: &str, apps: &[App]) -> Meaning {
    if let Some(local) = local::read(text) {
        return Meaning::Do(local);
    }
    if let Some(touch) = touch::read(text) {
        return Meaning::Touch(touch);
    }
    if let Some(name) = local::read_pictured(text) {
        return match &called(&name, apps)[..] {
            [only] => Meaning::Do(Local::Photograph(Some(only.clone()))),
            _ => Meaning::Unknown,
        };
    }
    if let (true, wanted) = split(text, &CLOSING) {
        return match &called(&plain(&wanted), apps)[..] {
            [only] => Meaning::Do(Local::Close(only.clone())),
            _ => Meaning::Unknown,
        };
    }
    let (named, wanted) = split(text, &OPENING);
    if wanted.is_empty() {
        return Meaning::Unknown;
    }
    let name = plain(&wanted);
    if let Some(app) = exactly(&name, apps) {
        return Meaning::Open(app.clone());
    }
    if let [address] = without_browser(&wanted)[..]
        && let Some(address) = Address::read(address)
    {
        return address.map_or_else(Meaning::Refused, Meaning::Visit);
    }
    if !named {
        return Meaning::Unknown;
    }
    let mut found = called(&name, apps);
    match found.len() {
        0 => Meaning::Unknown,
        1 => Meaning::Open(found.remove(0)),
        _ => Meaning::Several(found),
    }
}

fn exactly<'a>(name: &str, apps: &'a [App]) -> Option<&'a App> {
    apps.iter().find(|app| {
        let app = app.name.to_lowercase();
        name == app || name.strip_suffix(".app") == Some(&app)
    })
}

/// The app with this name, or else all that have these words in their name.
fn called(name: &str, apps: &[App]) -> Vec<App> {
    if let Some(app) = exactly(name, apps) {
        return vec![app.clone()];
    }
    let words: Vec<_> = name.split(' ').collect();
    let has_them = |app: &&App| {
        let app = app.name.to_lowercase();
        let app: Vec<_> = app.split_whitespace().collect();
        app.windows(words.len()).any(|part| part == words)
    };
    apps.iter().filter(has_them).cloned().collect()
}

/// Up to three apps that the person may be about to name, and whether their name begins with what was typed.
pub fn suggest<'a>(text: &str, apps: &'a [App]) -> Vec<(&'a App, bool)> {
    let begun = plain(&split(text, &OPENING).1);
    if begun.is_empty() || OPENING.iter().any(|verb| verb.join(" ") == begun) {
        return Vec::new();
    }
    // The smaller the number, the better the match.
    let rank = |app: &App| {
        let name = app.name.to_lowercase();
        if name == begun {
            Some(0)
        } else if name.starts_with(&begun) {
            Some(1)
        } else {
            let inside = name.match_indices(' ');
            let mut later_words = inside.map(|(space, _)| &name[space + 1..]);
            later_words
                .any(|word| word.starts_with(&begun))
                .then_some(2)
        }
    };
    let mut found: Vec<_> = apps
        .iter()
        .filter_map(|app| Some((rank(app)?, app)))
        .collect();
    found.sort_by_key(|(rank, app)| (*rank, app.name.to_lowercase()));
    let found = found.into_iter().take(3);
    found.map(|(rank, app)| (app, rank < 2)).collect()
}

const CLOSING: [&[&str]; 3] = [&["close"], &["quit"], &["exit"]];

const OPENING: [&[&str]; 6] = [
    &["open"],
    &["start"],
    &["launch"],
    &["visit"],
    &["go", "to"],
    &["switch", "to"],
];

/// Whether the person said what to do, and the words that say with what. Those keep their capitals, because the path of an
/// address needs them.
fn split<'a>(text: &'a str, verbs: &[&[&str]]) -> (bool, Vec<&'a str>) {
    let mut words: Vec<_> = text
        .trim()
        .trim_end_matches(['.', '!'])
        .split_whitespace()
        .collect();
    if words
        .first()
        .is_some_and(|w| w.eq_ignore_ascii_case("please"))
    {
        words.remove(0);
    }
    let verb = verbs.iter().find(|verb| {
        words.len() > verb.len()
            && verb
                .iter()
                .zip(&words)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
    });
    if let Some(verb) = verb {
        words.drain(..verb.len());
        if words.len() > 1 && words[0].eq_ignore_ascii_case("the") {
            words.remove(0);
        }
        if words.len() > 1 && words[words.len() - 1].eq_ignore_ascii_case("app") {
            words.pop();
        }
    }
    (verb.is_some(), words)
}

/// What people put before a command and behind it. It changes nothing about what they want.
const POLITE: [&[&str]; 41] = [
    &["please"],
    &["kindly"],
    &["hey"],
    &["hi"],
    &["hello"],
    &["ok"],
    &["okay"],
    &["now"],
    &["so"],
    &["just"],
    &["also"],
    &["and"],
    &["then"],
    &["yes"],
    &["no"],
    &["well"],
    &["um"],
    &["uh"],
    &["actually"],
    &["lets"],
    &["can", "you"],
    &["could", "you"],
    &["would", "you"],
    &["will", "you"],
    &["can", "we"],
    &["can", "i"],
    &["i", "want", "to"],
    &["i", "want", "you", "to"],
    &["i", "need", "to"],
    &["i", "need", "you", "to"],
    &["i", "would", "like", "to"],
    &["i", "would", "like", "you", "to"],
    &["id", "like", "to"],
    &["id", "like", "you", "to"],
    &["i", "wanna"],
    &["go", "ahead", "and"],
    &["try", "to"],
    &["help", "me"],
    &["next"],
    &["quickly"],
    &["first"],
];
const THANKS: [&[&str]; 7] = [
    &["please"],
    &["for", "me"],
    &["now"],
    &["right", "now"],
    &["thanks"],
    &["thank", "you"],
    &["quickly"],
];

/// "Can you open the calculator, please?" is "open the calculator". Alone, each of these words may be a name.
fn bare(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    let plain: Vec<_> = words
        .iter()
        .map(|word| plain_words(word).concat())
        .collect();
    let is = |part: &[String], known: &[&str]| part.iter().eq(known.iter());
    let (mut begin, mut end) = (0, words.len());
    loop {
        let rest = &plain[begin..end];
        let starts = |known: &&&[&str]| rest.len() > known.len() && is(&rest[..known.len()], known);
        let ends = |known: &&&[&str]| {
            rest.len() > known.len() && is(&rest[rest.len() - known.len()..], known)
        };
        if let Some(known) = POLITE.iter().filter(starts).map(|known| known.len()).max() {
            begin += known;
        } else if let Some(known) = THANKS.iter().find(ends) {
            end -= known.len();
        } else {
            break;
        }
    }
    let rest = words[begin..end].join(" ");
    rest.trim_end_matches(['.', ',']).into()
}

/// Without "in the browser" and "in a new tab", because that is where every page opens.
fn without_browser<'a, 'b>(words: &'b [&'a str]) -> &'b [&'a str] {
    let is = |word: &str, of: &[&str]| of.iter().any(|it| word.eq_ignore_ascii_case(it));
    let is_there = |words: &[&str]| {
        let [first, between @ .., last] = words else {
            return false;
        };
        let which = |word: &&str| is(word, &["the", "my", "a", "new", "web"]);
        is(first, &["in", "on"]) && between.iter().all(which) && is(last, &["browser", "tab"])
    };
    match words {
        [_, there @ ..] if is_there(there) => &words[..1],
        [there @ .., _] if is_there(there) => &words[there.len()..],
        words => words,
    }
}

fn plain(words: &[&str]) -> String {
    words.join(" ").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps() -> Vec<App> {
        [
            "Calculator",
            "Calendar",
            "Mail",
            "Big Mail",
            "Photo Studio",
            "Sound Studio",
            "Text Editor",
            "Éditeur",
            "Go",
        ]
        .map(|name| App {
            name: name.into(),
            path: PathBuf::from(format!("/Apps/{name}.app")),
        })
        .to_vec()
    }

    fn understood(text: &str) -> String {
        match understand(text, &apps()) {
            Meaning::Open(app) => format!("open {}", app.name),
            Meaning::Visit(address) => format!("visit {}", address.as_str()),
            Meaning::Do(Local::Close(app)) => format!("close {}", app.name),
            Meaning::Do(Local::Photograph(Some(app))) => format!("photograph {}", app.name),
            Meaning::Do(Local::Photograph(None)) => "photograph what is in front".into(),
            Meaning::Do(local) => local.done(),
            Meaning::Touch(touch) => format!("{touch:?}"),
            Meaning::Several(apps) => {
                let names: Vec<_> = apps.iter().map(|app| app.name.as_str()).collect();
                format!("which: {}", names.join(", "))
            }
            Meaning::Refused(reason) => format!("{reason:?}"),
            Meaning::Unknown => "unknown".into(),
        }
    }

    fn suggested(text: &str) -> Vec<String> {
        let apps = apps();
        let found = suggest(text, &apps);
        found.iter().map(|(app, _)| app.name.clone()).collect()
    }

    #[test]
    fn opens_an_app_by_its_name() {
        for text in [
            "open calculator",
            "Open Calculator",
            "  please   open the calculator app. ",
            "launch calculator",
            "start calculator",
            "switch to Calculator",
            "go to calculator",
            "calculator",
        ] {
            assert_eq!(understood(text), "open Calculator", "{text}");
        }
        assert_eq!(understood("open éditeur"), "open Éditeur");
        assert_eq!(understood("open go"), "open Go");
    }

    /// The verb comes last there, and many people say "open" and "close" in English.
    #[test]
    fn opens_and_closes_an_app_in_indian_languages() {
        for text in [
            "Calculator खोलो।",
            "calculator kholo",
            "Calculator खोल दो",
            "Calculator open करो।",
            "Calculator open பண்ணு.",
            "Calculator open பண்ணுங்க",
            "calculator open pannu",
            "Calculator teruvu.",
            "Calculator open చెయ్యి",
            "Calculator open ಮಾಡಿ.",
            "Calculator খোলো।",
            "कृपया Calculator खोलिए",
        ] {
            assert_eq!(understood(text), "open Calculator", "{text}");
        }
        assert_eq!(understood("Calculator बंद करो।"), "close Calculator");
        assert_eq!(understood("Calculator close பண்ணு"), "close Calculator");
        assert_eq!(understood("example.com खोलो"), "visit https://example.com/");
        assert_eq!(
            understood("Studio खोलो"),
            "which: Photo Studio, Sound Studio"
        );
        for text in [
            "Calculator open பண்ணி mail பாரு",
            "Mail और Calculator खोलो",
            "Mail खोलो और Sam को लिखो",
            "Calculator मत खोलो",
            "Calculator बंद मत करो",
            "Mail delete करो",
            "Mail करो",
            "खोलो",
            "open करो",
            "बंद करो",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    #[test]
    fn a_text_is_typed_in_the_language_it_was_said_in() {
        let typed = |words, english| match meant(&Wish::spoken(words, Some(english)), &apps()) {
            Meaning::Touch(Touch::Type(text, _)) => text,
            other => format!("{other:?}"),
        };
        assert_eq!(typed("Type வணக்கம்", "Type hello."), "வணக்கம்");
        assert_eq!(typed("Type hello.", "Type hello."), "hello");
        assert_eq!(typed("வணக்கம் type பண்ணு", "Type hello."), "Unknown");
    }

    /// What a service for speech says in English is as certain as if the person had typed it.
    #[test]
    fn what_was_said_in_any_language_is_understood_through_its_english() {
        let meant = |words, english| match meant(&Wish::spoken(words, Some(english)), &apps()) {
            Meaning::Open(app) => format!("open {}", app.name),
            Meaning::Do(local) => local.done(),
            Meaning::Visit(address) => format!("visit {}", address.as_str()),
            other => format!("{other:?}"),
        };
        for (words, english, expected) in [
            ("கால்குலேட்டர் திற", "Open the calculator.", "open Calculator"),
            ("క్యాలిక్యులేటర్ ఓపెన్", "Calculator open.", "open Calculator"),
            ("आवाज़ बंद करो", "Mute the sound.", "The sound is off"),
            (
                "திரையை படம் எடு",
                "Take a screenshot.",
                "The screenshot is saved",
            ),
            (
                "example dot com खोलो",
                "Open example dot com.",
                "visit https://example.com/",
            ),
            // Not every translation is as short as the words.
            (
                "Calculator खोलो",
                "Could you get the calculator going",
                "open Calculator",
            ),
            ("Sam को लिखो", "Write to Sam.", "Unknown"),
        ] {
            assert_eq!(meant(words, english), expected, "{words}");
        }
    }

    /// The whole screen can show what is nobody's business.
    #[test]
    fn a_screenshot_of_one_app_is_not_one_of_the_whole_screen() {
        for text in [
            "take a screenshot of mail",
            "Take only a screenshot of Mail.",
            "take only screenshot of mail",
            "Please take a screenshot of the Mail app",
            "can you take a screenshot of the mail window only",
            "take a screenshot of just mail",
            "screenshot of mail",
            "take a mail screenshot",
            "Mail screenshot",
            "capture the mail window",
            "screenshot mail",
            "Mail screenshot எடு",
            "mail screenshot lo",
            "Mail का screenshot लो",
            "mail oda screenshot edu",
            "only mail screenshot edu",
            "Mail mattum screenshot edu",
            "Mail மட்டும் screenshot எடுங்க",
            "sirf mail ka screenshot lo",
        ] {
            assert_eq!(understood(text), "photograph Mail", "{text}");
        }
        for text in [
            "take a screenshot of this window",
            "take a screenshot of this app",
            "take a screenshot of the window",
            "capture this window",
        ] {
            assert_eq!(understood(text), "photograph what is in front", "{text}");
        }
        for text in [
            // Nobody knows which one.
            "take a screenshot of studio",
            "take a screenshot of the invoice",
            "take a screenshot of mail and send it to Sam",
            "take a screenshot of mail and calendar",
            "take a screenshot of mail in dark mode",
            "take a picture of mail",
            "delete the mail screenshot",
            "Mail screenshot delete करो",
            "Mail screenshot मत लो",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    #[test]
    fn takes_a_screenshot_in_indian_languages() {
        for text in [
            "screenshot எடு",
            "Screenshot edu.",
            "ஒரு screenshot எடுங்க",
            "ஸ்கிரீன்ஷாட் எடு",
            "screenshot लो",
            "एक स्क्रीनशॉट लीजिए।",
            "ek screenshot lo",
            "screenshot తీసుకో",
            "Screenshot ತೆಗೆ.",
            "screenshot എടുക്കൂ",
            "screenshot নাও",
            "screenshot karo",
        ] {
            assert_eq!(understood(text), "The screenshot is saved", "{text}");
        }
        for text in [
            "screenshot मत लो",
            "screenshot delete करो",
            "Mail लो",
            "लो",
            "screenshot लेकर Sam को भेजो",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    #[test]
    fn closes_an_app_that_it_knows() {
        for text in [
            "quit calculator",
            "Close the Calculator app.",
            "please exit calculator",
        ] {
            assert_eq!(understood(text), "close Calculator", "{text}");
        }
        assert_eq!(understood("close editor"), "close Text Editor");
        for text in [
            "close studio",
            "close",
            "quit",
            "close this window",
            "close mail and go",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    #[test]
    fn the_computer_itself_comes_before_an_app_unless_the_person_says_open() {
        let mut apps = apps();
        apps.push(App {
            name: "Mute".into(),
            path: PathBuf::new(),
        });
        assert!(matches!(understand("mute", &apps), Meaning::Do(_)));
        assert!(matches!(understand("open mute", &apps), Meaning::Open(_)));
        assert_eq!(understood("switch to dark mode"), "Dark mode is on");
    }

    #[test]
    fn a_word_of_the_name_is_enough_if_only_one_app_has_it() {
        assert_eq!(understood("open editor"), "open Text Editor");
        // The app that is called exactly that wins.
        assert_eq!(understood("open mail"), "open Mail");
        // Without "open", only the whole name counts.
        assert_eq!(understood("editor"), "unknown");
        // A piece of a word is not the word.
        assert_eq!(understood("open edit"), "unknown");
    }

    #[test]
    fn never_guesses_between_two_apps() {
        assert_eq!(
            understood("open studio"),
            "which: Photo Studio, Sound Studio"
        );
    }

    #[test]
    fn opens_a_website() {
        assert_eq!(understood("open example.com"), "visit https://example.com/");
        for text in [
            "open in the browser example.com",
            "Open example.com in my web browser.",
            "go to example.com in a new tab",
        ] {
            assert_eq!(understood(text), "visit https://example.com/", "{text}");
        }
        for text in [
            "open example.com in a new window",
            "open example.com in the browser and scroll down",
            "open in the browser",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
        assert_eq!(
            understood("go to Example.com/News."),
            "visit https://example.com/News"
        );
        assert_eq!(
            understood("visit http://example.com"),
            "visit http://example.com/"
        );
        assert_eq!(understood("example.com"), "visit https://example.com/");
    }

    #[test]
    fn a_name_with_app_at_its_end_is_the_app_if_there_is_one() {
        assert_eq!(understood("open Mail.app"), "open Mail");
        assert_eq!(understood("open example.app"), "visit https://example.app/");
    }

    #[test]
    fn a_dangerous_address_is_refused_with_its_reason() {
        assert_eq!(
            understood("open https://mybank.com@192.0.2.7"),
            "HidesItsHost"
        );
        assert_eq!(understood("open file:///etc/hosts"), "NotAWebPage");
    }

    /// Whoever speaks says more than whoever types.
    #[test]
    fn a_polite_command_needs_no_ai_either() {
        for (text, meaning) in [
            ("Can you open the calculator?", "open Calculator"),
            ("Could you please open Calculator for me", "open Calculator"),
            ("Hey, can you open calculator please?", "open Calculator"),
            ("Okay now close the calculator, thanks.", "close Calculator"),
            ("Now open the calculator.", "open Calculator"),
            ("I want you to open the calculator", "open Calculator"),
            ("No, open the calculator", "open Calculator"),
            ("Can you mute the sound?", "The sound is off"),
            ("would you scroll down please", "Scrolled down"),
            (
                "Can you open sketch.example.in?",
                "visit https://sketch.example.in/",
            ),
            (
                "please open example.com, please.",
                "visit https://example.com/",
            ),
            // "Next" is a part of this one.
            ("Next song.", "Next song"),
            ("and now the next song please", "Next song"),
            ("Can you see the calculator?", "unknown"),
            ("can you", "unknown"),
            ("please", "unknown"),
            ("Can you open the calculator and add 2 and 3?", "unknown"),
        ] {
            assert_eq!(understood(text), meaning, "{text}");
        }
    }

    #[test]
    fn anything_longer_is_left_to_the_ai() {
        for text in [
            "open my mail and reply to Sam",
            "open mail and calendar",
            "open example.com and log in",
            "do not open mail",
            "open budget.pdf",
            "open",
            "please",
            "go to",
            "",
        ] {
            assert_eq!(understood(text), "unknown", "{text}");
        }
    }

    #[test]
    fn suggests_apps_while_the_person_types() {
        assert_eq!(suggested("open cal"), ["Calculator", "Calendar"]);
        assert_eq!(suggested("CAL"), ["Calculator", "Calendar"]);
        // A name that begins with it comes before a word inside a name.
        assert_eq!(suggested("open ma"), ["Mail", "Big Mail"]);
        assert_eq!(suggested("photo st"), ["Photo Studio"]);
        // Only the first one is so likely that Return may take it.
        let apps = apps();
        let sure: Vec<_> = suggest("ma", &apps).iter().map(|(_, sure)| *sure).collect();
        assert_eq!(sure, [true, false]);
    }

    #[test]
    fn suggests_nothing_that_was_not_begun() {
        for text in ["", "open", "open ", "please", "open mail for Sam", "tudio"] {
            assert!(suggested(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn at_most_three_suggestions() {
        let apps: Vec<_> = (0..9)
            .map(|number| App {
                name: format!("Tool {number}"),
                path: PathBuf::new(),
            })
            .collect();
        assert_eq!(suggest("tool", &apps).len(), 3);
    }

    /// Whatever a person types or pastes: an answer, never a crash, and never a page that is not on the web.
    #[test]
    fn survives_anything() {
        const PIECES: [&str; 20] = [
            "open",
            "go",
            "to",
            "please",
            "the",
            "app",
            " ",
            "  ",
            ".",
            "/",
            ":",
            "@",
            "https://",
            "example.com",
            "İ",
            "ß",
            "👍🏽",
            "\u{0}",
            "mail",
            "%",
        ];
        let mut number: u64 = 0x2026_1228;
        for _ in 0..50_000 {
            let mut text = String::new();
            for _ in 0..6 {
                number ^= number << 13;
                number ^= number >> 7;
                number ^= number << 17;
                text.push_str(PIECES[(number % 20) as usize]);
            }
            suggest(&text, &apps());
            if let Meaning::Visit(address) = understand(&text, &apps()) {
                let page = address.as_str();
                assert!(page.starts_with("http://") || page.starts_with("https://"));
                assert!(!address.host().is_empty(), "{text}");
                assert!(!page.split('/').nth(2).unwrap().contains('@'), "{text}");
            }
        }
    }
}
