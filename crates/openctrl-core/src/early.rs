//! What can happen while the person still speaks, and when they have finished.

use crate::action::{Action, Position};
use crate::ai::{Request, Step, Turn};
use crate::command::{App, Meaning, asks_for_the_browser, understand};
use crate::itself::about_mode;
use crate::local::Local;
use crate::projects::Work;
use crate::safety::names_something_for_good;
use crate::screen::{ControlId, WindowId};
use crate::sketch::Aim;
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
/// Whoever sounds as if there is more to come.
const THINKS: Duration = Duration::from_millis(1_500);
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

/// How long it has to be quiet after these words, until the sentence is over. `finished` is what the voice sounded like in this
/// pause, if anybody could tell.
pub fn pause_after(heard: &str, finished: Option<bool>) -> Duration {
    if is_unfinished(heard) {
        return BREATH;
    }
    let words = Wish::spoken(heard, None).words;
    let meaning = understand(&words, &[]);
    let usual = match &meaning {
        Meaning::Visit(_)
        | Meaning::Touch(Touch::ShowNumbers | Touch::ShowGrid)
        | Meaning::Do(
            Local::Adjust(_)
            | Local::Arrange(_)
            | Local::SideBySide
            | Local::Playing(_)
            | Local::Scroll(_)
            | Local::Photograph(None),
        ) => return WHOLE,
        Meaning::Unknown | Meaning::Sum(_)
            if words.split_whitespace().count() >= MANY && !names_something_for_good(&words) =>
        {
            LONG
        }
        Meaning::Touch(touch) if touch.only_zooms() => LONG,
        // "Type" and the text after it, or what presses something.
        _ => CAREFUL,
    };
    let is_harmless = !words.trim().is_empty()
        && !matches!(meaning, Meaning::Touch(_))
        && !names_something_for_good(&words);
    match finished {
        Some(false) => THINKS,
        Some(true) if is_harmless && usual == LONG => WHOLE,
        Some(true) if is_harmless => LONG,
        _ => usual,
    }
}

/// Whether the AI can begin with these words before the sentence is over.
pub fn is_worth_a_try(heard: &str) -> bool {
    let wish = Wish::spoken(heard, None);
    wish.words.split_whitespace().count() >= 3
        && !is_unfinished(heard)
        && wish.short().is_none()
        && about_mode(&wish).is_none()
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

/// What reads differently on the screen than in the request that the AI got early: a clock, a price, the time of a song.
#[derive(Debug, Default)]
pub struct Moved {
    controls: Vec<String>,
}

impl Moved {
    /// Whether the step names something of it. The AI had another control in mind then, or the same one in another state.
    pub fn touches(&self, step: &Step) -> bool {
        let has = |name: String| self.controls.contains(&name);
        let control = |id: &ControlId| has(id.0.to_string());
        let window = |id: &WindowId| has(format!("window {}", id.0));
        let action = match step {
            Step::Point(id, _) => return control(id),
            Step::Do(action) => action,
            Step::Show(sketch) => {
                let mut aims = sketch.marks.iter().filter_map(|mark| mark.shape.at());
                let has_spots = sketch
                    .marks
                    .iter()
                    .any(|mark| !mark.shape.spots().is_empty());
                return has_spots
                    || aims.any(|aim| match aim {
                        Aim::Control(id) => control(id),
                        Aim::Picture(_) => true, // as below
                    });
            }
            // Places in a picture, as below.
            Step::Project(Work::Picture { .. }) => return true,
            Step::Project(_)
            | Step::Slides(_)
            | Step::Look
            | Step::Keep
            | Step::ReadOn(_)
            | Step::Watch(..)
            | Step::Listen(_)
            | Step::Ask(..)
            | Step::Say(_)
            | Step::Done(_) => return false,
        };
        match action {
            Action::Press(id)
            | Action::Also(id)
            | Action::DoubleClick(id)
            | Action::RightClick(id)
            | Action::Hover(id)
            | Action::SetValue(id, _)
            | Action::Replace { control: id, .. }
            | Action::Select(id, _)
            | Action::Draw(id, _)
            | Action::Type(id, _)
            | Action::Key(id, _)
            | Action::ReadText(id) => control(id),
            Action::Drag { from, to } => control(from) || control(to),
            Action::Scroll { control: id, .. } => id.as_ref().is_some_and(control),
            Action::Arrange(one, Position::RightOf(other)) => window(one) || window(other),
            Action::FocusWindow(id) | Action::Arrange(id, _) => window(id),
            Action::Photograph(_, id) => id.as_ref().is_some_and(window),
            Action::OpenApp(_)
            | Action::CloseApp(_)
            | Action::EndApp(_)
            | Action::OpenUrl(_)
            | Action::OpenFolder(_)
            | Action::Menu(_)
            | Action::ShowMenu(_)
            | Action::Adjust(_)
            | Action::WaitFor(..) => false,
            // Places in a picture, and an early request has none.
            Action::ClickAt { .. } | Action::DragAt { .. } => true,
        }
    }

    /// Nothing if the two texts show more than what moves by itself: another window, other controls, or too much that is new.
    fn between(sent: &str, now: &str) -> Option<Moved> {
        /// Of so many lines, one may be new.
        const SHARE: usize = 8;
        let is_behind = |line: &&str| line.starts_with("[window ");
        let (behind, sent): (Vec<_>, Vec<_>) = sent.lines().partition(is_behind);
        let (behind_now, now): (Vec<_>, Vec<_>) = now.lines().partition(is_behind);
        if sent.len() != now.len() {
            return None;
        }
        let mut moved = Moved::default();
        for (one, other) in sent.iter().zip(&now).filter(|(one, other)| one != other) {
            // What it is stands before its name.
            let (what, name) = one.split_once('"')?;
            let (is_now, now) = other.split_once('"')?;
            if what != is_now {
                return None;
            }
            match what.strip_prefix('[').and_then(|it| it.split_once(']')) {
                Some((id, _)) => moved.controls.push(id.into()),
                // Such as the number of new mails in the title.
                None if what == "Window: " && only_letters(name) == only_letters(now) => {}
                None => return None,
            }
        }
        if moved.controls.len() > (sent.len() / SHARE).max(2) {
            return None;
        }
        // The AI cannot name one that it did not see.
        let others = behind.iter().filter(|line| !behind_now.contains(line));
        let ids = others.filter_map(|line| line.strip_prefix('[')?.split_once(']'));
        moved.controls.extend(ids.map(|(id, _)| id.into()));
        Some(moved)
    }
}

fn only_letters(text: &str) -> String {
    text.chars().filter(|sign| sign.is_alphabetic()).collect()
}

/// Whether a request that was sent before the sentence was over is as good as this one. Then the AI knows the same words and the
/// same screen, and its steps mean the same controls, but for what moved. `said` is what was said until then.
///
/// A translation comes only at the end, and it may be new: the AI has understood their own words. Whether they have ordered a step
/// is judged with the translation all the same, because that happens in the task.
pub fn is_as_good(sent: &Request, said: &str, request: &Request, wish: &Wish) -> Option<Moved> {
    let words = &wish.words;
    // As the task writes it. If it ever writes something else, a test of the engine fails.
    let translated = wish.english.as_ref();
    let translated = translated.map(|it| format!("{words}\n(In English: {it})"));
    // The words stand at the end of what the person said, after everything that they asked for before.
    let same_but_for_the_words = |sent: &str, now: &str| {
        let sent = sent.rsplit_once(said);
        let is_same = |words: &str| sent == now.rsplit_once(words);
        sent.is_some() && (is_same(words) || translated.as_deref().is_some_and(is_same))
    };
    let pictures = [&sent.picture, &sent.kept, &request.picture, &request.kept];
    let is_same = are_the_same_words(said, words)
        && pictures.iter().all(|picture| picture.is_none())
        && sent.rules == request.rules
        && sent.thought == request.thought
        && sent.hears == request.hears
        && sent.presents == request.presents
        && sent.turns.len() == request.turns.len();
    if !is_same {
        return None;
    }
    let mut moved = Moved::default();
    for turns in sent.turns.iter().zip(&request.turns) {
        let is_same = match turns {
            (Turn::Person(sent), Turn::Person(now)) => {
                same_but_for_the_words(sent.as_str(), now.as_str())
            }
            (Turn::Ai(sent), Turn::Ai(now)) => sent == now,
            (Turn::Screen(sent), Turn::Screen(now)) => {
                moved
                    .controls
                    .extend(Moved::between(sent.as_str(), now.as_str())?.controls);
                true
            }
            _ => false,
        };
        if !is_same {
            return None;
        }
    }
    Some(moved)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Position;
    use crate::ai::Thought;
    use crate::privacy::Masked;
    use crate::screen::{ControlId, Place, WindowId};
    use crate::sketch::{Aim, Board, Color, Mark, Shape, Sketch};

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
            ("आवाज़ ज़रा कम कर दो", WHOLE),
            ("stop the music", WHOLE),
            ("zoom in a bit", LONG),
            ("what is 18 percent of 2450", LONG),
            ("page बड़ा करो", LONG),
            ("close this", CAREFUL),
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
            ("what is 8 plus", UNFINISHED),
            ("", CAREFUL),
        ] {
            assert_eq!(pause_after(heard, None).as_millis(), expected, "{heard}");
        }
    }

    #[test]
    fn a_voice_that_sounds_finished_needs_no_long_pause() {
        for (heard, expected) in [
            ("open the calculator", 600),
            ("find shoes", 600),
            ("how do I bake a good bread", 450),
            ("scroll down", 450),
            // These can do something for good, or are a text that goes on.
            ("send the report to Kim", 900),
            ("delete all of the old photos", 900),
            ("type see you at five", 900),
            ("click on save", 900),
            // The words say more than the voice.
            ("find a painting app and", 2_000),
            ("open", 2_000),
            // Nobody has understood a word yet.
            ("", 900),
        ] {
            assert_eq!(
                pause_after(heard, Some(true)).as_millis(),
                expected,
                "{heard}"
            );
        }
    }

    #[test]
    fn a_voice_that_goes_on_gets_the_time_to_think() {
        for (heard, expected) in [
            ("open the calculator", 1_500),
            ("find shoes", 1_500),
            ("how do I bake a good bread", 1_500),
            ("send the report to Kim", 1_500),
            ("type see you at five", 1_500),
            // Over before the voice is judged, and nobody minds if it is done too early.
            ("scroll down", 450),
            ("find a painting app and", 2_000),
        ] {
            assert_eq!(
                pause_after(heard, Some(false)).as_millis(),
                expected,
                "{heard}"
            );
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
            "what is 18 percent of 2450",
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
        let is_as_good = |request: &Request, words: &str| {
            is_as_good(&sent, "make a note", request, &words.into()).is_some()
        };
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
        let with_more_thought = Request {
            thought: Thought::More,
            ..request(same, "[1] New note")
        };
        let with_ears = Request {
            hears: true,
            ..request(same, "[1] New note")
        };
        let with_slides = Request {
            presents: true,
            ..request(same, "[1] New note")
        };
        for (other, words) in [
            (with_more_thought, "Make a note."),
            (with_ears, "Make a note."),
            (with_slides, "Make a note."),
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
        assert!(super::is_as_good(&one, "pay 4821", &other, &"pay 4821".into()).is_none());
    }

    #[test]
    fn a_translation_may_be_new_and_nothing_else() {
        let request = |words: &'static str| Request {
            turns: vec![Turn::Person(Masked::fixed(words))],
            ..Request::default()
        };
        let sent = request("Before: buy milk\nदूध खरीदो\n(aloud)");
        let is_as_good = |now: &'static str, words: &str, english: &str| {
            let wish = Wish::spoken(words, Some(english));
            is_as_good(&sent, "दूध खरीदो", &request(now), &wish).is_some()
        };
        let now = "Before: buy milk\nदूध खरीदो।\n(In English: Buy milk)\n(aloud)";
        assert!(is_as_good(now, "दूध खरीदो।", "Buy milk"));
        // The translation can have a word of their own in it.
        let now = "Before: buy milk\nदूध खरीदो\n(In English: Buy दूध खरीदो)\n(aloud)";
        assert!(is_as_good(now, "दूध खरीदो", "Buy दूध खरीदो"));
        for (now, words, english) in [
            // Another word, another translation than the one that they said, and something else that is new.
            (
                "Before: buy milk\nदूध मत खरीदो\n(In English: Buy no milk)\n(aloud)",
                "दूध मत खरीदो",
                "Buy no milk",
            ),
            (
                "Before: buy milk\nदूध खरीदो\n(In English: Buy tea)\n(aloud)",
                "दूध खरीदो",
                "Buy milk",
            ),
            (
                "Before: buy milk\nदूध खरीदो\n(In English: Buy milk)\n(more)\n(aloud)",
                "दूध खरीदो",
                "Buy milk",
            ),
            (
                "Before: buy tea\nदूध खरीदो\n(In English: Buy milk)\n(aloud)",
                "दूध खरीदो",
                "Buy milk",
            ),
        ] {
            assert!(!is_as_good(now, words, english), "{now}");
        }
    }

    const SCREEN: &str = "\
App in front: \"Mail\"
Window: \"(3) Inbox\"
Page: \"mail.example/inbox\"
[0] text field \"Search\" = \"\"
[1] button \"Write\"
[2] text \"Now 9:41:07\"
[3] button \"Delete\" in row \"Order 12\"
[4] text \"Hello\"
[window 2] \"Song 1:07\" of \"Player\"";

    /// What a step may not touch any more after these changes. Nothing if the whole reply is of no use.
    fn moved(changes: &[(&str, &str)]) -> Option<Moved> {
        let request = |seen: String| Request {
            turns: vec![
                Turn::Person(Masked::fixed("write")),
                Turn::Screen(Masked::fixed(seen.leak())),
            ],
            ..Request::default()
        };
        let mut now = SCREEN.to_string();
        for (old, new) in changes {
            assert!(now.contains(old), "{old}");
            now = now.replace(old, new);
        }
        let (sent, now) = (request(SCREEN.into()), request(now));
        is_as_good(&sent, "write", &now, &"write".into())
    }

    /// A clock or a price would make every early thought useless.
    #[test]
    fn what_moves_by_itself_spoils_only_the_steps_that_touch_it() {
        let press = |id| Step::Do(Action::Press(ControlId(id)));
        let still = moved(&[]).unwrap();
        assert!((0..5).all(|id| !still.touches(&press(id))));
        let clock = moved(&[("9:41:07", "9:41:09"), ("(3) Inbox", "(4) Inbox")]).unwrap();
        assert!(clock.touches(&press(2)));
        assert!([0, 1, 3, 4].iter().all(|id| !clock.touches(&press(*id))));
        // The row is another one, so the button deletes something else.
        let row = moved(&[("Order 12", "Order 13")]).unwrap();
        assert!(row.touches(&press(3)) && !row.touches(&press(1)));
        let song = moved(&[("Song 1:07", "Song 1:08")]).unwrap();
        assert!(song.touches(&Step::Do(Action::FocusWindow(WindowId(2)))));
        assert!(!song.touches(&press(2)));
    }

    /// Which windows stand behind is not always known in time, and it says nothing about the one in front.
    #[test]
    fn a_window_behind_that_comes_or_goes_spoils_only_the_steps_that_name_it() {
        let shows = |id| Step::Do(Action::FocusWindow(WindowId(id)));
        let press = Step::Do(Action::Press(ControlId(1)));
        let song = "[window 2] \"Song 1:07\" of \"Player\"";
        let more = format!("{song}\n[window 5] \"Plan\" of \"Notes\"");
        let came = moved(&[(song, &more)]).unwrap();
        assert!(!came.touches(&shows(2)) && !came.touches(&press));
        let went = moved(&[(&format!("\n{song}"), "")]).unwrap();
        assert!(went.touches(&shows(2)) && !went.touches(&press));
    }

    #[test]
    fn a_step_that_names_two_things_or_only_points_touches_them_too() {
        let clock = moved(&[("9:41:07", "9:41:09")]).unwrap();
        let (moves, rests) = (ControlId(2), ControlId(1));
        let window = WindowId(2);
        let shows = |to, from| {
            Step::Show(Sketch {
                marks: vec![Mark {
                    shape: Shape::Arrow { from, to },
                    color: Color::Pink,
                    words: String::new(),
                }],
                board: None,
            })
        };
        for step in [
            Step::Point(moves, "There.".into()),
            shows(Aim::Control(moves), None),
            shows(Aim::Control(rests), Some((1.0, 2.0))),
            shows(Aim::Picture(Place::default()), None),
            Step::Do(Action::Drag {
                from: rests,
                to: moves,
            }),
            Step::Do(Action::Drag {
                from: moves,
                to: rests,
            }),
            Step::Do(Action::Type(moves, "hello".into())),
            Step::Do(Action::ReadText(moves)),
        ] {
            assert!(clock.touches(&step), "{step:?}");
        }
        for step in [
            Step::Point(rests, "There.".into()),
            shows(Aim::Control(rests), None),
            Step::Show(Sketch {
                marks: vec![],
                board: Some(Board::default()),
            }),
            Step::Do(Action::Drag {
                from: rests,
                to: rests,
            }),
            Step::Do(Action::OpenApp("Notes".into())),
            Step::Do(Action::FocusWindow(window)),
            Step::Done("Done.".into()),
        ] {
            assert!(!clock.touches(&step), "{step:?}");
        }
        let song = moved(&[("Song 1:07", "Song 1:08")]).unwrap();
        let right_of = Action::Arrange(window, Position::Left);
        assert!(song.touches(&Step::Do(right_of)));
        let right_of = Action::Arrange(WindowId(1), Position::RightOf(window));
        assert!(song.touches(&Step::Do(right_of)));
    }

    #[test]
    fn another_screen_makes_the_early_thoughts_useless() {
        for changes in [
            &[("App in front: \"Mail\"", "App in front: \"Notes\"")][..],
            &[("Window:", "Dialog:")],
            &[("Inbox\"\n", "Sent\"\n")],
            &[("mail.example/inbox", "mail.example/inbox2")],
            // Something came or went, or is something else now.
            &[("\n[4] text \"Hello\"", "")],
            &[(
                "[4] text \"Hello\"",
                "[4] text \"Hello\"\n[5] button \"OK\"",
            )],
            &[("[1] button", "[1] link")],
            &[("[1] button", "[7] button")],
            // Too much of it is new.
            &[("Search", "Find"), ("Write", "Reply"), ("Hello", "Bye")],
        ] {
            assert!(moved(changes).is_none(), "{changes:?}");
        }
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
