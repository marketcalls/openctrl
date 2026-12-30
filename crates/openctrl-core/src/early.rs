//! What can happen while the person still speaks, and when they have finished.

use crate::ai::{Request, Turn};
use crate::command::{App, Meaning, asks_for_the_browser, understand};
use crate::local::Local;
use crate::safety::names_something_for_good;
use crate::spoken::{is_unfinished, plain_words};
use crate::touch::Touch;
use crate::wish::Wish;
use std::time::Duration;

/// After "and" or "to".
const BREATH: Duration = Duration::from_secs(2);
/// Shorter cuts people off.
const CAREFUL: Duration = Duration::from_millis(900);
/// Whoever says more after that is heard as well: the task gets it while it runs.
const LONG: Duration = Duration::from_millis(600);
const WHOLE: Duration = Duration::from_millis(450);
/// So many words are more than the name of something.
const MANY: usize = 4;

/// Between two things to do.
const JOINS: [&str; 6] = ["and", "then", "also", "और", "फिर", "तो"];
/// These begin something new without a word between.
const GOES_ON: [&[&str]; 4] = [
    &["go", "to"],
    &["search", "for"],
    &["look", "for"],
    &["look", "up"],
];

/// The apps and addresses that the sentence opens first, as far as that is certain by now: something else stands behind each of
/// them. To open one too many does no harm.
pub fn opens_first(heard: &str, apps: &[App], browser: Option<&App>) -> Vec<Meaning> {
    let wish = Wish::spoken(heard, None);
    let words: Vec<_> = wish.words.split_whitespace().collect();
    let mut rest = &words[..];
    let mut opened = Vec::new();
    while let Some((first, next)) = first_part(rest, apps) {
        let first = Wish::from(first.join(" ").as_str());
        let meaning = match browser.filter(|_| asks_for_the_browser(&first, apps)) {
            Some(browser) => Meaning::Open(browser.clone()),
            None => understand(&first.words, apps),
        };
        if !matches!(meaning, Meaning::Open(_) | Meaning::Visit(_)) {
            break;
        }
        opened.push(meaning);
        rest = next;
    }
    opened
}

/// The first thing to do, and everything behind it. Nothing if it may still go on.
fn first_part<'a, 'b>(
    words: &'a [&'b str],
    apps: &[App],
) -> Option<(&'a [&'b str], &'a [&'b str])> {
    let plain = |at: usize| words.get(at).and_then(|it| plain_words(it).pop());
    let is_joined = |at: usize| plain(at).is_some_and(|it| JOINS.contains(&it.as_str()));
    for at in 1..words.len() {
        let next = (at..words.len()).find(|it| !is_joined(*it))?;
        let is_parted = next > at || words[at - 1].ends_with([',', '.', ';', '!']);
        let begins_anew = GOES_ON.iter().any(|begin| {
            let there = (at..at + begin.len()).map(plain);
            there.eq(begin.iter().map(|it| Some((*it).to_owned())))
        });
        let is_in_a_name =
            next > at && apps.iter().any(|app| has(&app.name, &words[at - 1..=next]));
        if (is_parted || begins_anew) && !is_in_a_name {
            return Some((&words[..at], &words[next..]));
        }
    }
    None
}

/// Whether these words stand in the name one after the other. The last one may not be finished yet.
fn has(name: &str, words: &[&str]) -> bool {
    let (name, words) = (plain_words(name), plain_words(&words.join(" ")));
    let Some((last, words)) = words.split_last() else {
        return false;
    };
    name.windows(words.len() + 1)
        .any(|part| part.starts_with(words) && part[words.len()].starts_with(last.as_str()))
}

/// How long it has to be quiet after these words, until the sentence is over.
pub fn pause_after(heard: &str) -> Duration {
    if is_unfinished(heard) {
        return BREATH;
    }
    let words = Wish::spoken(heard, None).words;
    match understand(&words, &[]) {
        Meaning::Visit(_)
        | Meaning::Touch(Touch::ShowNumbers | Touch::ShowGrid)
        | Meaning::Do(
            Local::Adjust(_)
            | Local::Arrange(_)
            | Local::SideBySide
            | Local::Scroll(_)
            | Local::Photograph(None),
        ) => WHOLE,
        Meaning::Unknown
            if words.split_whitespace().count() >= MANY && !names_something_for_good(&words) =>
        {
            LONG
        }
        // "Type" and the text after it, or what presses something.
        _ => CAREFUL,
    }
}

/// Whether the AI can begin with these words before the sentence is over.
pub fn is_worth_a_try(heard: &str) -> bool {
    let wish = Wish::spoken(heard, None);
    wish.words.split_whitespace().count() >= 3
        && !is_unfinished(heard)
        && wish.short().is_none()
        && understand(&wish.words, &[]) == Meaning::Unknown
}

/// Whether both times the same was said. The end of a sentence often brings only its signs and capitals.
pub fn are_the_same_words(one: &str, other: &str) -> bool {
    // "No, send it" and "no send it" are not the same.
    const TURNS: [&str; 16] = [
        "no",
        "not",
        "dont",
        "never",
        "stop",
        "wait",
        "cancel",
        "without",
        "except",
        "unless",
        "nor",
        "नहीं",
        "मत",
        "ना",
        "வேண்டாம்",
        "இல்லை",
    ];
    let words = |text: &str| -> Vec<String> {
        let plain = |word: &str| word.to_lowercase().replace('\u{2019}', "'");
        text.split_whitespace().map(plain).collect()
    };
    let (mut one, mut other) = (words(one), words(other));
    let is_turned = |words: &[String]| {
        let mut plain = words.iter().flat_map(|it| plain_words(it));
        plain.any(|it| TURNS.contains(&it.as_str()))
    };
    let counts = is_turned(&one) || is_turned(&other);
    for words in [&mut one, &mut other] {
        let last = words.len().saturating_sub(1);
        for (at, word) in words.iter_mut().enumerate() {
            let signs: &[char] = match counts && at < last {
                true => &[],
                false => &['.', ',', '!', ';', ':', '\u{2026}', '।'],
            };
            word.truncate(word.trim_end_matches(signs).len());
        }
    }
    !one.is_empty() && one == other
}

/// Whether a request that was sent before the sentence was over is as good as this one. Then the AI knows the same words and the
/// same screen, and its steps mean the same controls. With the words of both.
pub fn is_as_good(sent: &Request, said: &str, request: &Request, words: &str) -> bool {
    // The words stand at the end of what the person said, after everything that they asked for before.
    let same_but_for_the_words = |sent: &str, now: &str| {
        let (sent, now) = (sent.rsplit_once(said), now.rsplit_once(words));
        sent.is_some() && sent == now
    };
    let is_same = |turns: (&Turn, &Turn)| match turns {
        (Turn::Person(sent), Turn::Person(now)) => {
            same_but_for_the_words(sent.as_str(), now.as_str())
        }
        (Turn::Screen(sent), Turn::Screen(now)) | (Turn::Ai(sent), Turn::Ai(now)) => sent == now,
        _ => false,
    };
    let pictures = [&sent.picture, &sent.kept, &request.picture, &request.kept];
    are_the_same_words(said, words)
        && pictures.iter().all(|picture| picture.is_none())
        && sent.rules == request.rules
        && sent.turns.len() == request.turns.len()
        && sent.turns.iter().zip(&request.turns).all(is_same)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::privacy::Masked;

    fn app(name: &str) -> App {
        App {
            name: name.into(),
            path: name.into(),
        }
    }

    /// Their names, or the hosts.
    fn opens(heard: &str) -> String {
        let apps = [
            "Photo Studio",
            "Sound Studio",
            "Notes",
            "Page Reader",
            "Sand",
            "Sand and Stone",
        ];
        let apps = apps.map(app);
        let opened = opens_first(heard, &apps, Some(&apps[3]));
        let names = opened.iter().map(|it| match it {
            Meaning::Open(app) => app.name.clone(),
            Meaning::Visit(address) => address.host().to_owned(),
            other => format!("{other:?}"),
        });
        names.collect::<Vec<_>>().join(", ")
    }

    #[test]
    fn what_a_sentence_opens_first_is_known_before_its_end() {
        for (heard, expected) in [
            // As it comes in, word by word.
            ("Open", ""),
            ("Open photo", ""),
            ("Open photo studio", ""),
            ("Open photo studio and", ""),
            ("Open photo studio and play", "Photo Studio"),
            ("Open photo studio and play some music", "Photo Studio"),
            ("Open Photo Studio, then search for cats", "Photo Studio"),
            ("Open notes. Write down that", "Notes"),
            ("Open notes go to the last one", "Notes"),
            (
                "Can you open the browser and look for a painting app",
                "Page Reader",
            ),
            ("please open the browser and search", "Page Reader"),
            (
                "open notes and then open photo studio and draw",
                "Notes, Photo Studio",
            ),
            ("open example dot com and find the", "example.com"),
            ("go to example.com and click", "example.com"),
            ("Notes खोलो और", ""),
            ("Notes खोलो और कुछ", "Notes"),
            // Whatever comes next, the first one is needed.
            ("open the browser and example, play", "Page Reader"),
            ("open notes and photo studio", "Notes"),
            ("open notes, please", "Notes"),
            // The next word belongs to the name, or nobody knows yet.
            ("open sand and", ""),
            ("open sand and st", ""),
            ("open sand and stone", ""),
            ("open sand and stone and look", "Sand and Stone"),
            ("open sand and look", "Sand"),
            ("open the studio and play", ""),
            ("open something and play", ""),
            // Not the first thing, or no order.
            ("don't open notes and write", ""),
            ("never open notes and write", ""),
            ("when I say so open notes and write", ""),
            ("tell Sam to open notes and write", ""),
            ("type open notes and write", ""),
            ("close notes and open photo studio and play", ""),
            ("if it rains open notes and write", ""),
            ("how do I open notes and write", ""),
        ] {
            assert_eq!(opens(heard), expected, "{heard}");
        }
    }

    #[test]
    fn a_sentence_is_over_sooner_if_nothing_in_it_can_do_harm() {
        const UNFINISHED: u128 = 2_000;
        const CAREFUL: u128 = 900;
        const LONG: u128 = 600;
        const WHOLE: u128 = 450;
        for (heard, expected) in [
            ("scroll down", WHOLE),
            ("volume 40", WHOLE),
            ("open example.com", WHOLE),
            ("press enter", CAREFUL),
            ("click save", CAREFUL),
            ("type hello", CAREFUL),
            ("type see you at the station", CAREFUL),
            ("close this window", CAREFUL),
            ("open notes", CAREFUL),
            ("find a painting app in the browser", LONG),
            ("play some music to start the day", LONG),
            ("send the report to Kim", CAREFUL),
            ("write to Sam that I am late", CAREFUL),
            ("delete all of the old photos", CAREFUL),
            ("order a pizza with extra cheese", CAREFUL),
            ("do not submit the form yet", CAREFUL),
            ("restart the computer after that", CAREFUL),
            ("find a painting app and", UNFINISHED),
            ("open", UNFINISHED),
            ("send the report to", UNFINISHED),
            ("", CAREFUL),
        ] {
            assert_eq!(pause_after(heard).as_millis(), expected, "{heard}");
        }
    }

    #[test]
    fn only_whole_wishes_for_the_ai_are_tried_early() {
        for heard in [
            "find a painting app",
            "what is on this page",
            "send the report to Kim",
        ] {
            assert!(is_worth_a_try(heard), "{heard}");
        }
        for heard in [
            "",
            "find",
            "scroll down",
            "find a painting app and",
            "stop",
            "never mind",
            "hello there",
            "okay thank you",
            "no thank you",
        ] {
            assert!(!is_worth_a_try(heard), "{heard}");
        }
    }

    #[test]
    fn an_early_request_counts_only_for_the_same_words_and_the_same_screen() {
        let screen = |text| Turn::Screen(Masked::fixed(text));
        let request = |words, seen| Request {
            rules: Some(Masked::fixed("rules")),
            turns: vec![Turn::Person(Masked::fixed(words)), screen(seen)],
            ..Request::default()
        };
        let sent = request("Before: make a note\nmake a note\n(aloud)", "[1] New note");
        let same = "Before: make a note\nMake a note.\n(aloud)";
        let is_as_good =
            |request: &Request, words| is_as_good(&sent, "make a note", request, words);
        assert!(is_as_good(&request(same, "[1] New note"), "Make a note."));
        let more = Request {
            turns: [
                request(same, "[1] New note").turns,
                vec![screen("[2] Save")],
            ]
            .concat(),
            ..request(same, "")
        };
        let other_rules = Request {
            rules: Some(Masked::fixed("other rules")),
            ..request(same, "[1] New note")
        };
        let as_the_screen = Request {
            turns: vec![screen(same), screen("[1] New note")],
            ..request(same, "")
        };
        for (other, words) in [
            (request(same, "[1] Delete note"), "Make a note."),
            (
                request("Before: buy a note\nMake a note.\n(aloud)", "[1] New note"),
                "Make a note.",
            ),
            (
                request("Before: make a note\nMake a vote.\n(aloud)", "[1] New note"),
                "Make a vote.",
            ),
            // Something in it was private, so nobody can compare it.
            (
                request("Before: make a note\nCARD_1\n(aloud)", "[1] New note"),
                "Make a note.",
            ),
            (more, "Make a note."),
            (other_rules, "Make a note."),
            (as_the_screen, "Make a note."),
        ] {
            assert!(!is_as_good(&other, words), "{other:?}");
        }
        // In both, something is hidden, and it can be something else.
        let hidden = |words| request(words, "[1] New note");
        let (one, other) = (hidden("pay (a number)"), hidden("send (a number)"));
        assert!(!super::is_as_good(&one, "pay 4821", &other, "pay 4821"));
    }

    #[test]
    fn signs_and_capitals_are_no_other_words() {
        for (one, other) in [
            ("open the page", "Open the page."),
            ("open the page and play", "Open the page, and play."),
            ("open  the page", "open the page"),
            ("don't send it", "Don’t send it."),
        ] {
            assert!(are_the_same_words(one, other), "{one} | {other}");
        }
        for (one, other) in [
            ("open the page", "open the pages"),
            ("delete it", "delete it?"),
            ("don't send it", "Don't, send it."),
            ("no send it", "No, send it."),
            ("stop deleting it", "Stop, deleting it."),
            ("pay 1.5 dollars", "pay 15 dollars"),
            ("pay 1,5 dollars", "pay 15 dollars"),
            ("open the page", ""),
        ] {
            assert!(!are_the_same_words(one, other), "{one} | {other}");
        }
    }
}
