//! What a step does, in plain words for the person, and why it did not work, for the AI.

use super::Budget;
use crate::action::{Action, Click, Dial, Direction};
use crate::ai::AiTrouble;
use crate::folder::Folder;
use crate::projects::Work;
use crate::safety::is_calculator;
use crate::screen::{Control, Field, Target, Trouble, shortened, visible};
use crate::spoken::plain_words;
use std::time::Duration;

/// Such as "Pressing Reply". The names come from the control that would really be reached, not from the AI.
pub(super) fn doing(action: &Action, target: &Target) -> String {
    let control = name(target.control.as_ref());
    match action {
        Action::OpenApp(name) => format!("Opening {}", app(target, name)),
        Action::CloseApp(name) => format!("Closing {}", app(target, name)),
        Action::EndApp(name) => format!("Ending {}", app(target, name)),
        Action::OpenUrl(address) => format!("Opening {}", address.host()),
        Action::OpenFolder(Folder::Trash) => "Opening the trash".into(),
        Action::OpenFolder(folder) => format!("Opening the {} folder", folder.word()),
        Action::FocusWindow(_) => format!("Going to {}", window(target)),
        Action::Arrange(..) => format!("Moving {}", window(target)),
        Action::Adjust(dial) => adjusting(*dial).into(),
        Action::Photograph(name, _) => format!("Taking a screenshot of {}", app(target, name)),
        Action::Press(_) => format!("Pressing {control}"),
        Action::Also(_) => format!("Selecting {control} as well"),
        Action::DoubleClick(_) => format!("Double-clicking {control}"),
        Action::RightClick(_) => format!("Right-clicking {control}"),
        Action::Hover(_) => format!("Pointing at {control}"),
        Action::SetValue(..) => format!("Filling in {control}"),
        Action::Type(_, sum) if is_calculator(&target.app.id) => {
            format!("Typing {}", short(sum, NAME))
        }
        Action::Type(..) => format!("Typing in {control}"),
        Action::Replace { .. } => format!("Changing words in {control}"),
        Action::Select(..) => format!("Selecting words in {control}"),
        Action::ReadText(_) => format!("Reading {control}"),
        Action::Menu(names) => match &target.control {
            Some(item) => format!("Choosing {}", name(Some(item))),
            None => format!("Choosing {}", short(&names.join(", "), NAME)),
        },
        Action::ShowMenu(names) => match names.last() {
            Some(name) => format!("Opening the menu {}", short(name, NAME)),
            None => "Closing the menu".into(),
        },
        Action::Drag { .. } => format!("Dragging {control} to {}", name(target.drop.as_ref())),
        Action::Draw(..) => format!("Drawing in {}", window(target)),
        Action::Scroll { direction, .. } => format!("Scrolling {}", way(*direction)),
        Action::Key(_, keys) => match (&target.pressed_by_key, target.menu_item.last()) {
            (Some(button), _) => format!("Pressing {}", name(Some(button))),
            (None, Some(item)) => format!("Choosing {}", short(item, NAME)),
            (None, None) if keys.main || keys.alt || keys.other => {
                format!("Using a shortcut in {control}")
            }
            (None, None) => format!("Pressing the {} key in {control}", short(&keys.key, NAME)),
        },
        Action::ClickAt { how, .. } => {
            let clicking = match how {
                Click::Once => "Clicking",
                Click::Twice => "Double-clicking",
                Click::Right => "Right-clicking",
            };
            match &target.control {
                Some(it) if !it.name.trim().is_empty() => format!("{clicking} {control}"),
                _ => format!("{clicking} in {}", window(target)),
            }
        }
        Action::DragAt { .. } => match &target.control {
            Some(it) if !it.name.trim().is_empty() => format!("Moving {control}"),
            _ => format!("Moving something in {}", window(target)),
        },
        Action::WaitFor(..) => format!("Waiting for {}", window(target)),
    }
}

/// Whether a step, as `doing` and `working` name it, wrote something.
pub(super) fn has_typed(step: &str) -> bool {
    const WRITES: [&str; 4] = ["Typing ", "Filling in ", "Changing words in ", "Writing "];
    WRITES.iter().any(|it| step.starts_with(it))
}

/// Such as "Writing game.js".
pub(super) fn working(work: &Work) -> String {
    let last = |file: &str| short(file.rsplit('/').next().unwrap_or(file), NAME);
    match work {
        Work::Write(at, _) => format!("Writing {}", last(&at.file)),
        Work::Change { at, .. } => format!("Changing {}", last(&at.file)),
        Work::Read(at, _) => format!("Reading {}", last(&at.file)),
        Work::List(Some(project)) => format!("Looking into {}", short(project, NAME)),
        Work::List(None) => "Looking for your projects".into(),
        Work::Open(project, None) => format!("Opening {}", short(project, NAME)),
        Work::Open(_, Some(page)) => format!("Opening {}", last(page)),
        Work::Picture { at, .. } => format!("Saving {}", last(&at.file)),
    }
}

/// For the AI. Nine buttons "Download" have the same name, and once the old lists are left out, only this tells which one it was.
pub(super) fn with_its_row(doing: &str, target: &Target) -> String {
    let control = target.control.as_ref();
    let row = control.and_then(|it| Some((it.row.as_deref()?.trim(), it.name.trim())));
    match row.filter(|(row, name)| !row.is_empty() && row != name) {
        Some((row, _)) => format!("{doing} in row {}", short(row, LONGEST_ABOUT)),
        None => doing.into(),
    }
}

/// Of a name in the bar.
pub(super) const NAME: usize = 40;
const TITLE: usize = 80;
/// Of somebody who got a message, or of something that is gone.
const LONGEST_ABOUT: usize = 60;

/// Whom a message is for, or what is deleted, as far as the window shows it. "Pressing Send" is the same for everybody.
pub(super) fn about(target: &Target, is_message: bool) -> String {
    let row = target.control.as_ref().and_then(|it| it.row.clone());
    let is_to = |field: &&Field| {
        let words = plain_words(&field.name);
        let is_to =
            |word: &String| matches!(word.as_str(), "to" | "cc" | "recipient" | "recipients");
        is_message && words.iter().any(is_to)
    };
    let to = || {
        let fields = target.fields.iter().filter(is_to);
        let all: Vec<_> = fields.map(|field| field.content.trim()).collect();
        all.join(" ")
    };
    let selected = || target.selected.join(", ");
    let title = || target.window.as_ref().map(|it| it.title.clone());
    let all = [row, Some(to()), Some(selected()), title()];
    let first = all.into_iter().flatten().find(|it| !it.trim().is_empty());
    short(&first.unwrap_or_default(), LONGEST_ABOUT)
}

pub(super) fn name(control: Option<&Control>) -> String {
    match control.map(|control| short(&control.name, NAME)) {
        Some(name) if !name.is_empty() => name,
        _ => "something without a name".into(),
    }
}

fn app(target: &Target, called: &str) -> String {
    match target.app.name.is_empty() {
        true => short(called, NAME),
        false => short(&target.app.name, NAME),
    }
}

fn window(target: &Target) -> String {
    let title = target.window.as_ref().map(|w| short(&w.title, NAME));
    let title = title.filter(|title| !title.is_empty());
    title.unwrap_or_else(|| app(target, "the app"))
}

fn adjusting(dial: Dial) -> &'static str {
    match dial {
        Dial::Louder => "Turning the sound up",
        Dial::Quieter => "Turning the sound down",
        Dial::Volume(_) => "Setting the volume",
        Dial::Brightness(_) => "Setting the brightness",
        Dial::SoundOff => "Turning the sound off",
        Dial::SoundOn => "Turning the sound on",
        Dial::Brighter => "Making the display brighter",
        Dial::Darker => "Making the display darker",
        Dial::PlayOrPause => "Playing or pausing",
        Dial::NextTrack => "Going to the next track",
        Dial::PreviousTrack => "Going to the previous track",
        Dial::DarkMode => "Turning on dark mode",
        Dial::LightMode => "Turning on light mode",
        Dial::Screenshot => "Taking a screenshot",
        Dial::OpenScreenshot => "Opening the screenshot",
    }
}

fn way(direction: Direction) -> &'static str {
    match direction {
        Direction::Up => "up",
        Direction::Down => "down",
        Direction::Left => "left",
        Direction::Right => "right",
    }
}

/// Whether somebody has to see it to do it. Where this is wrong, the AI only gets a picture that it did not need.
pub(super) fn is_about_pictures(request: &str) -> bool {
    const SEEN: &str = "photo photos photograph photographs picture pictures image images drawing drawings painting icon logo \
        chart charts graph graphs map game games chess checkers sudoku solitaire minesweeper puzzle crossword video videos clip \
        clips movie film timeline canvas color colour colors colours screen screenshot";
    /// Said after "play", these are games.
    const PLAYED: &str =
        "2048 snake blocks bricks tiles balls bubbles jewels board level round match cards words";
    let words = plain_words(request);
    let has = |list: &str, word: &String| list.split_whitespace().any(|it| it == word);
    let mut after_play = words.iter().skip_while(|word| *word != "play");
    words.iter().any(|word| has(SEEN, word)) || after_play.any(|word| has(PLAYED, word))
}

/// Whether an AI only says what it is about to do. It never asks more than one request too much, so it may be wrong at times.
pub(super) fn announces(said: &str) -> bool {
    let end = said.trim_end();
    end.ends_with([':', '…'])
        || end.ends_with("...")
        || sentences(end).last().is_some_and(|it| is_promise(it))
}

/// Without what an AI promises to do next. Whoever reads the answer at the end only stumbles over it. Nothing if there was
/// nothing else.
pub(super) fn without_promise(said: &str) -> Option<String> {
    let mut left = sentences(said);
    while left.last().is_some_and(|it| is_promise(it)) {
        left.pop();
    }
    let text = left.concat().trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// Whether one of the last sentences asks something. An AI likes to say how to answer, and openctrl may have added a sentence
/// of its own. When in doubt, it is a question: a yes that nobody takes costs the person their task.
pub(super) fn asks(said: &str) -> bool {
    sentences(said)
        .iter()
        .rev()
        .take(3)
        .any(|it| is_question(it))
}

pub(super) fn is_question(sentence: &str) -> bool {
    let closes = |letter: char| letter.is_whitespace() || CLOSES.contains(&letter);
    sentence
        .trim_end_matches(closes)
        .ends_with(['?', '؟', '？'])
}

/// Whether the last words of a task only say that the answer before them was given, such as "Told the time.". One short sentence,
/// which asks nothing and does not say that something is missing.
pub(super) fn only_closes(last: &str, answer: &str) -> bool {
    const MISSING: &str = "not no nothing nobody without cannot cant couldnt didnt wasnt isnt but except only failed wrong still";
    let all = plain_words(last);
    let is_missing = |word: &String| MISSING.split(' ').any(|it| it == word);
    all.len() <= 10
        && last.trim().chars().count() <= answer.trim().chars().count()
        && sentences(last.trim()).len() == 1
        && !asks(last)
        && !all.iter().any(is_missing)
}

const CLOSES: [char; 8] = ['"', '\'', '”', '’', '»', ')', ']', '*'];

/// Each with what stands behind it. "31.5" and the name of a site stay in one piece.
pub(super) fn sentences(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let (mut from, mut ended) = (0, false);
    for (at, letter) in text.char_indices() {
        if letter == '\n' || ended && letter.is_whitespace() {
            let end = at + letter.len_utf8();
            found.push(&text[from..end]);
            (from, ended) = (end, false);
        } else if ['.', '!', '?', '।', '؟', '۔', '？', '。'].contains(&letter) {
            ended = true;
        } else if !CLOSES.contains(&letter) {
            ended = false;
        }
    }
    found.push(&text[from..]);
    found.retain(|it| !it.trim().is_empty());
    found
}

/// "Now I ..." in the languages of the people who speak to openctrl. The AI answers in theirs.
const NOW_I: [&str; 25] = [
    "अब मैं",
    "पहले मैं",
    "मैं अब",
    "आता मी",
    "मी आता",
    "अब म ",
    "এখন আমি",
    "আমি এখন",
    "এতিয়া মই",
    "মই এতিয়া",
    "હવે હું",
    "હું હવે",
    "ਹੁਣ ਮੈਂ",
    "ਮੈਂ ਹੁਣ",
    "ଏବେ ମୁଁ",
    "ମୁଁ ଏବେ",
    "இப்போது நான்",
    "நான் இப்போது",
    "முதலில் நான்",
    "ఇప్పుడు నేను",
    "నేను ఇప్పుడు",
    "ಈಗ ನಾನು",
    "ನಾನು ಈಗ",
    "ഇപ്പോൾ ഞാൻ",
    "اب میں",
];

fn is_promise(sentence: &str) -> bool {
    const COMES_NEXT: [&str; 12] = [
        "i will",
        "ill",
        "let me",
        "im going to",
        "i am going to",
        "im about to",
        "now i",
        "next i",
        "first i",
        "then i",
        "lets",
        "proceeding to",
    ];
    let start = sentence.trim_start();
    if NOW_I.iter().any(|begins| start.starts_with(begins)) {
        return true;
    }
    let words = plain_words(sentence);
    let all = words.join(" ");
    let order = ["now", "next", "first", "then", "so", "ok", "okay"];
    let rest = words
        .iter()
        .skip_while(|word| order.contains(&word.as_str()));
    let rest = rest.cloned().collect::<Vec<_>>().join(" ");
    // This one leaves it to the person.
    if rest.starts_with("let me know") {
        return false;
    }
    COMES_NEXT.iter().any(|begins| {
        let begins = format!("{begins} ");
        all.starts_with(&begins) || rest.starts_with(&begins)
    })
}

/// The task in a few words.
pub(super) fn title(words: &str) -> String {
    short(words, TITLE)
}

pub(super) fn short(text: &str, limit: usize) -> String {
    shortened(&visible(text), limit)
}

/// What the bar says while openctrl waits for the AI service.
pub(super) fn waiting(trouble: &AiTrouble, time: Duration) -> String {
    let time = match time.as_secs_f32().ceil() {
        1.0 => "1 second".into(),
        seconds => format!("{seconds} seconds"),
    };
    match trouble {
        AiTrouble::NoInternet => format!("No internet connection. I try again in {time}"),
        AiTrouble::Unreachable(_) => {
            format!("Your AI service does not answer. I try again in {time}")
        }
        AiTrouble::BrokenReply => {
            format!("The reply of your AI broke off. I try again in {time}")
        }
        _ => format!("Your AI service needs {time}"),
    }
}

pub(super) fn why(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Gone => GONE.into(),
        Trouble::Several => "More than one control fits. Find another way to the right one.".into(),
        Trouble::NotInMenu(names) => names.clone(),
        // Without its name, because it may be private.
        Trouble::LostFocus(_) => "Something else came to the front.".into(),
        Trouble::Held => "The person holds down a key or a button of the mouse.".into(),
        Trouble::NoAnswer => "The app did not answer in time.".into(),
        Trouble::Slow => SLOW.into(),
        Trouble::Locked => LOCKED.into(),
        Trouble::NotPermitted(what) => format!("The system does not allow it: {what}"),
        Trouble::OutOfReach(why) => format!("This window is out of reach for openctrl. {why}"),
        Trouble::Unclear => "Nobody knows whether it worked.".into(),
        Trouble::Stopped | Trouble::Paused => "The person interrupted it.".into(),
        Trouble::Failed(why) => why.clone(),
    }
}

/// What the bar says once, below the steps, if the person has set no limit.
pub(super) fn expensive_day() -> String {
    let dollars = Budget::WORTH_TELLING;
    format!(
        "Today has cost more than ${dollars:.2} so far. I go on. You can set a limit for a day in the settings."
    )
}

pub(super) const LOCKED: &str = "The computer is locked.";
pub(super) const NO_ADDRESS: &str = "The address of the page in front cannot be read.";
pub(super) const PAGE_IS_LATE: &str = "Waiting for the page in front";
const SLOW: &str = "The app answers so slowly that openctrl cannot tell whether the control is still the same. Nothing was \
                    done. It may work in a moment.";
const GONE: &str =
    "The control is not there any more, or it changed, or the newest list has no such number.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Keys;
    use crate::screen::{ControlId, Running, Window};

    fn called(name: &str) -> Option<Control> {
        Some(Control {
            name: name.into(),
            ..Control::default()
        })
    }

    #[test]
    fn a_key_is_named_after_what_it_does() {
        let id = ControlId(0);
        let paste = |key: &str, main| {
            let key = key.into();
            let keys = Keys {
                key,
                main,
                ..Keys::default()
            };
            Action::Key(id, keys)
        };
        let mut target = Target {
            control: called("Message"),
            ..Target::default()
        };
        assert_eq!(
            doing(&paste("return", false), &target),
            "Pressing the return key in Message"
        );
        assert_eq!(
            doing(&paste("k", true), &target),
            "Using a shortcut in Message"
        );
        target.menu_item = vec!["Edit".into(), "Paste".into()];
        assert_eq!(doing(&paste("v", true), &target), "Choosing Paste");
        target.pressed_by_key = called("Send");
        assert_eq!(doing(&paste("return", false), &target), "Pressing Send");
    }

    #[test]
    fn the_app_that_really_opens_is_named() {
        let open = Action::OpenApp("Notes".into());
        let app = Running {
            name: "Fake Notes".into(),
            ..Running::default()
        };
        let target = Target {
            app,
            ..Target::default()
        };
        assert_eq!(doing(&open, &target), "Opening Fake Notes");
        assert_eq!(doing(&open, &Target::default()), "Opening Notes");
        let folder = |folder| doing(&Action::OpenFolder(folder), &target);
        assert_eq!(folder(Folder::Downloads), "Opening the downloads folder");
        assert_eq!(folder(Folder::Trash), "Opening the trash");
    }

    #[test]
    fn a_name_from_the_screen_stays_short_and_on_one_line() {
        let mut target = Target {
            control: called("Reply\nand then a very long story that nobody wants to read"),
            ..Target::default()
        };
        let press = Action::Press(ControlId(0));
        assert_eq!(
            doing(&press, &target),
            "Pressing Reply and then a very long story that n…"
        );
        target.control = called(" ");
        assert_eq!(doing(&press, &target), "Pressing something without a name");
        let title = "Inbox".into();
        target.control = None;
        target.window = Some(Window {
            title,
            ..Window::default()
        });
        let (x, y) = (0.0, 0.0);
        let click = |how| Action::ClickAt { x, y, how };
        assert_eq!(doing(&click(Click::Once), &target), "Clicking in Inbox");
        target.control = called(" ");
        assert_eq!(
            doing(&click(Click::Twice), &target),
            "Double-clicking in Inbox"
        );
        let (from, to) = ((x, y), (9.0, 9.0));
        assert_eq!(
            doing(&Action::DragAt { from, to }, &target),
            "Moving something in Inbox"
        );
    }
}
