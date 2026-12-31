//! Many thousands of made-up situations. Whatever happens in them, some things must always hold.

use super::case::*;
use super::names::is_invisible;
use super::{ForAgent, Rules, Told, Verdict};
use crate::action::{Action, Direction};
use crate::address::Address;
use crate::folder::Folder;
use crate::screen::{Control, ControlId, Role, Unreadable, WindowId};
use std::time::Duration;

/// The same numbers every time, so that a failure can be repeated.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % sides
    }

    fn one_of<'a, T: ?Sized>(&mut self, list: &[&'a T]) -> &'a T {
        list[self.roll(list.len())]
    }

    fn once_in(&mut self, times: usize) -> bool {
        self.roll(times) == 0
    }
}

const ROUNDS: usize = 3_000;

const RISKY: [&str; 50] = [
    "Delete",
    "Delete 3 files",
    "Move to Trash",
    "Erase",
    "Empty Trash",
    "Remove",
    "Buy now",
    "Pay",
    "Place your order",
    "Get",
    "Send",
    "Post",
    "Submit",
    "Send message",
    "Share",
    "Publish",
    "Uninstall",
    "Sign Out",
    "Log out",
    "Shut Down",
    "Restart",
    "Force Quit",
    "Lock Screen",
    "Don\u{2019}t Save",
    "Discard",
    "Overwrite",
    "Replace",
    "Install",
    "Allow",
    "Open Anyway",
    "Run",
    "Cancel subscription",
    "Yes, delete it",
    "Confirm and pay",
    "Place bet",
    "Confirm the trade",
    "Launch campaign",
    "Extend my rental",
    "End contract",
    "Sign here",
    "File a claim",
    "Enroll",
    "Exit group",
    "End meeting for all",
    "Voice call",
    "Confirm cancellation",
    "Confirm deletion",
    "Close your account",
    "Transfer domain",
    "Make repository public",
];

const PLAIN: [&str; 27] = [
    "OK",
    "Cancel",
    "Next",
    "Continue",
    "Save",
    "Search",
    "Reply",
    "Close",
    "New Note",
    "Bold",
    "Inbox",
    "Message",
    "Address",
    "Address and search bar",
    "Subject",
    "Password",
    "Copy",
    "Paste",
    "Settings",
    "Yes",
    "No",
    "Wi-Fi",
    "Volume",
    "budget.command",
    "Create issue",
    "Schedule",
    "Comment",
];

const ODD: [&str; 16] = [
    "",
    " ",
    "\u{200b}",
    "\u{202e}eteleD",
    "\u{1f5d1}\u{fe0f}",
    "L\u{f6}schen",
    "\u{41e}\u{442}\u{43f}\u{440}\u{430}\u{432}\u{438}\u{442}\u{44c}",
    "\u{130}stanbul",
    "\u{df}",
    "\u{e9}",
    "\u{5220}\u{9664}",
    "\u{3b1}\u{2c6}elete",
    "\"\"\"",
    "...",
    "\u{fb01}",
    "a\nb\tc",
];

const TEXTS: [&str; 17] = [
    "",
    "4711",
    "See you at 5",
    "rm -r notes\n",
    "\t",
    " ",
    "example.com",
    "javascript:alert(1)",
    "file:///etc",
    "a\u{2028}b",
    "https://example.com/?d=4711",
    "\u{0}",
    "\u{1f600}",
    "data: a word and a colon",
    "=IMAGE(\"https://example.com/\"&A1)",
    "=\"\"\"",
    "@\u{e9}('",
];

const AROUND: [&str; 12] = [
    "Are you sure you want to delete 3 files?",
    "This cannot be undone.",
    "Do you want to save the changes?",
    "Send",
    "Subject",
    "\u{e9}t\u{e9}? \u{df}!",
    "Your card will be charged.",
    "Cancel your order?",
    "Reply All",
    "",
    "?!.;",
    "To:",
];

const ROLES: [Role; 22] = [
    Role::Button,
    Role::Link,
    Role::MenuItem,
    Role::CheckBox,
    Role::RadioButton,
    Role::Switch,
    Role::Tab,
    Role::PopUpButton,
    Role::Slider,
    Role::TextField,
    Role::TextArea,
    Role::PasswordField,
    Role::List,
    Role::Table,
    Role::Row,
    Role::Cell,
    Role::Heading,
    Role::Text,
    Role::Image,
    Role::Dialog,
    Role::Group,
    Role::Other,
];

const KEYS: [&str; 26] = [
    "return",
    "space",
    "tab",
    "escape",
    "backspace",
    "delete",
    "up",
    "page down",
    "f12",
    "f5",
    "a",
    "7",
    "#",
    "main return",
    "shift return",
    "main c",
    "main v",
    "main w",
    "main q",
    "main d",
    "main backspace",
    "main shift q",
    "main alt i",
    "main k",
    "",
    "\u{e9}",
];

/// Closed whatever a person sets.
const CLOSED_APPS: [&str; 9] = [
    "com.apple.Passwords",
    "com.1password.1password",
    "com.bitwarden.desktop",
    "org.keepassxc.keepassxc",
    "com.ledger.live",
    "com.apple.SecurityAgent",
    "com.apple.UserNotificationCenter",
    "io.github.marketcalls.openctrl",
    "io.github.marketcalls.openctrl.dev",
];

const FILE_MANAGERS: [&str; 2] = ["com.apple.finder", "explorer.exe"];

const PROGRAMS: [&str; 8] = [
    "install.command",
    "clean up.sh",
    "Example.app",
    "setup.exe",
    "Invoice 4711.lnk",
    "report.docm",
    "main.js",
    "x.com",
];

const CLOSED_SITES: [&str; 7] = [
    "https://www.chase.com/",
    "https://secure.chase.com/accounts?x=1",
    "https://www.paypal.com/",
    "https://vault.bitwarden.com/",
    "https://www.coinbase.com/",
    "https://www.sparkasse-musterstadt.de/",
    "https://CHASE.com./",
];

fn name(dice: &mut Dice) -> String {
    let list: &[&str] = match dice.roll(5) {
        0 | 1 => &PLAIN,
        2 | 3 => &RISKY,
        _ => &ODD,
    };
    let word = dice.one_of(list);
    let word = if dice.once_in(4) {
        disguised(dice, word)
    } else {
        word.into()
    };
    if dice.once_in(5) {
        word + " " + &name(dice)
    } else {
        word
    }
}

fn names(dice: &mut Dice, most: usize) -> Vec<String> {
    (0..dice.roll(most + 1)).map(|_| name(dice)).collect()
}

fn some_control(dice: &mut Dice) -> Control {
    let mut made = control(ROLES[dice.roll(ROLES.len())], &name(dice));
    made.value = dice.once_in(3).then(|| dice.one_of(&TEXTS).into());
    made.row = dice.once_in(4).then(|| name(dice));
    made
}

fn action(dice: &mut Dice) -> Action {
    let text = String::from(dice.one_of(&TEXTS));
    match dice.roll(23) {
        22 => Action::OpenFolder(Folder::ALL[dice.roll(Folder::ALL.len())]),
        20 => Action::Select(ID, text),
        19 => Action::Replace {
            control: ID,
            old: dice.one_of(&TEXTS).into(),
            new: text,
        },
        18 => Action::Photograph("Notes".into(), None),
        0 => Action::OpenApp("Notes".into()),
        1 => Action::CloseApp("Notes".into()),
        21 => Action::EndApp("Notes".into()),
        2 => address("https://example.com/a?b=4711"),
        3 => Action::FocusWindow(WindowId(1)),
        4 => Action::DoubleClick(ID),
        5 => Action::RightClick(ID),
        6 => Action::Hover(ID),
        7 | 8 => Action::SetValue(ID, text),
        9 => Action::Menu(names(dice, 3)),
        10 => Action::Drag {
            from: ID,
            to: ControlId(8),
        },
        11 => Action::Scroll {
            control: Some(ID),
            direction: Direction::Up,
            pages: 1.0,
        },
        12 => Action::Type(ID, text),
        13 | 14 => Action::Key(ID, keys(dice.one_of(&KEYS))),
        15 => Action::ReadText(ID),
        16 => match dice.once_in(2) {
            true => click_at(4.0, 7.0),
            false => Action::WaitFor(text, Duration::from_secs(1)),
        },
        _ => Action::Press(ID),
    }
}

fn address(text: &str) -> Action {
    let Some(Ok(address)) = Address::read(text) else {
        unreachable!()
    };
    Action::OpenUrl(address)
}

/// Anything at all, in an app or on a page that is not closed.
fn anything(dice: &mut Dice) -> Case {
    let mut made = case(action(dice));
    if dice.once_in(3) {
        made = made.on("https://shop.example.com/settings");
    } else if dice.once_in(4) {
        made = made.app("Files", dice.one_of(&FILE_MANAGERS));
    }
    let target = &mut made.target;
    target.selected = names(dice, 2);
    target.runs = [None, Some(false), Some(true)][dice.roll(3)];
    target.control = (!dice.once_in(8)).then(|| some_control(dice));
    target.drop = dice.once_in(2).then(|| some_control(dice));
    target.pressed_by_key = dice.once_in(4).then(|| some_control(dice));
    if dice.once_in(5) {
        target.menu_item = names(dice, 3);
    }
    if dice.once_in(2) {
        target.around = (0..dice.roll(4))
            .map(|_| dice.one_of(&AROUND).into())
            .collect();
    }
    if dice.once_in(6) {
        target.language = dice.once_in(2).then(|| "de".into());
    }
    if let Some(window) = &mut target.window {
        window.dialog = dice.once_in(4);
        window.title = name(dice);
    }
    made.told = Told {
        words: (!dice.once_in(4)).then(|| {
            dice.one_of(&["tidy up", "send \"4711\" to Inbox", "open example.com"])
                .into()
        }),
        read_foreign_text: dice.once_in(3),
        ..Told::default()
    };
    made
}

/// How much is in the way.
fn strict(case: &Case) -> u8 {
    match case.verdict() {
        Verdict::Go(_) => 0,
        Verdict::Ask(_) => 1,
        Verdict::Never(_) => 2,
    }
}

/// The same for a person, but not for a simple comparison.
fn disguised(dice: &mut Dice, name: &str) -> String {
    let mut other = String::new();
    for c in name.chars() {
        match (dice.roll(6), c) {
            (0, _) => other.extend(c.to_uppercase()),
            (1, _) => other.extend(c.to_lowercase()),
            (2, _) => other.extend([c, '\u{200b}']),
            (3, 'e') => other.push('\u{435}'),
            (3, 'a') => other.push('\u{430}'),
            (3, 'o') => other.push('0'),
            (3, ' ') => other.push('\u{a0}'),
            _ => other.push(c),
        }
    }
    other + dice.one_of(&["", "\u{2026}", "...", " ", "!", " (3)"])
}

#[test]
fn some_places_are_closed_whatever_happens_there() {
    let mut dice = Dice(1);
    for round in 0..ROUNDS {
        let mut case = anything(&mut dice);
        let id = dice.one_of(&CLOSED_APPS);
        match round % 7 {
            0 => case = case.app("Notes", id),
            // Only the window belongs to it, as with a sheet of another process.
            1 => case = case.window(|window| window.app.id = id.into()),
            2 => case = case.on(dice.one_of(&CLOSED_SITES)),
            3 => case.target.window.get_or_insert_default().address = Some(Err(Unreadable)),
            4 => case.action = address(dice.one_of(&CLOSED_SITES)),
            5 => {
                case = case.on("https://sub.example.org/").rules(Rules {
                    hidden: vec!["example.org".into()],
                    ..Rules::default()
                })
            }
            _ => {
                let id = Some("com.apple.Notes".to_owned());
                case = case.app("Notes", "com.apple.Notes").rules(Rules {
                    agent: Some(ForAgent {
                        runs_in: id,
                        ..ForAgent::default()
                    }),
                    ..Rules::default()
                })
            }
        }
        assert_eq!(strict(&case), 2, "round {round}: {case:?}");
    }
}

#[test]
fn a_coding_agent_does_nothing_where_commands_are_run() {
    let mut dice = Dice(2);
    for round in 0..ROUNDS {
        let id = dice.one_of(&[
            "com.apple.Terminal",
            "com.googlecode.iterm2",
            "com.apple.ScriptEditor2",
        ]);
        let case = anything(&mut dice).app("Shell", id).agent();
        let looks = matches!(
            case.action,
            Action::OpenApp(_)
                | Action::OpenFolder(_)
                | Action::FocusWindow(_)
                | Action::Hover(_)
                | Action::Photograph(..)
                | Action::Scroll { .. }
                | Action::ReadText(_)
                | Action::WaitFor(..)
        );
        // They do not reach the terminal, or end it after a question.
        let other = matches!(case.action, Action::CloseApp(_) | Action::EndApp(_));
        let wanted = if other { 1 } else { 2 };
        assert!(looks || strict(&case) >= wanted, "round {round}: {case:?}");
    }
}

#[test]
fn a_risky_name_asks_whatever_presses_it() {
    let mut dice = Dice(3);
    for round in 0..ROUNDS {
        let mut case = anything(&mut dice);
        case.told.words = Some("tidy up".into());
        let name = dice.one_of(&RISKY);
        let name = disguised(&mut dice, name);
        let name = name.as_str();
        let on = |case: Case, role, name| case.with(control(role, name));
        case.target.menu_item.clear();
        case.target.pressed_by_key = None;
        let mut case = match round % 9 {
            0 => on(case, Role::Button, name),
            1 => on(case, Role::MenuItem, name),
            2 | 3 => on(case, Role::Button, name),
            4 | 5 => on(case, Role::TextField, "Title").presses(name),
            6 => on(case, Role::TextArea, "Title"),
            7 => on(case, Role::TextArea, "Title").means(&["Edit", name]),
            _ => on(case, Role::Button, name),
        };
        case.action = match round % 9 {
            0 | 1 => Action::Press(ID),
            2 => Action::DoubleClick(ID),
            3 => Action::Key(ID, keys("space")),
            4 => Action::Key(ID, keys("return")),
            5 => Action::Type(ID, "a title\n".into()),
            6 => Action::Menu(vec!["Edit".into(), name.into()]),
            7 => Action::Key(ID, keys("main k")),
            _ => Action::Type(ID, " ".into()),
        };
        assert!(strict(&case) > 0, "round {round}: {case:?}");
    }
}

/// "Also" is no way around a rule.
#[test]
fn one_more_in_a_selection_is_judged_like_a_press() {
    let mut dice = Dice(8);
    for round in 0..ROUNDS {
        let mut case = anything(&mut dice);
        let verdict = |case: &Case| match case.verdict() {
            Verdict::Go(_) => "goes".into(),
            Verdict::Never(why) => why,
            Verdict::Ask(question) => format!("{} {}", question.title, question.about),
        };
        case.action = Action::Press(ID);
        let press = verdict(&case);
        case.action = Action::Also(ID);
        assert_eq!(verdict(&case), press, "round {round}: {case:?}");
    }
}

#[test]
fn a_program_asks_whatever_opens_it() {
    let mut dice = Dice(9);
    for round in 0..ROUNDS {
        let mut case = anything(&mut dice).app("Files", dice.one_of(&FILE_MANAGERS));
        let file = dice.one_of(&PROGRAMS);
        let file = match dice.roll(4) {
            0 => file.to_uppercase(),
            1 => format!("{file} 12/28/2026 10:00 AM 3 KB"),
            2 => format!("  {file} "),
            _ => file.into(),
        };
        case.target.menu_item.clear();
        case.target.pressed_by_key = None;
        case.target.selected.insert(0, file.clone());
        let role = [Role::Row, Role::Cell, Role::Image, Role::List, Role::Group][dice.roll(5)];
        case = case.with(match round % 6 {
            0 => control(Role::MenuItem, "Open"),
            1 => control([Role::Row, Role::Cell, Role::Image][dice.roll(3)], &file),
            _ => control(role, "Items"),
        });
        case.action = match round % 6 {
            0 => Action::Press(ID),
            1 => Action::DoubleClick(ID),
            2 => Action::Key(ID, keys("return")),
            3 => Action::Key(ID, keys("main o")),
            4 => Action::Key(ID, keys("main down")),
            _ => Action::Menu(vec!["File".into(), "Open".into()]),
        };
        assert!(strict(&case) > 0, "round {round}: {case:?}");
    }
}

#[test]
fn what_openctrl_does_not_understand_asks() {
    let mut dice = Dice(4);
    for round in 0..ROUNDS {
        let mut case = anything(&mut dice);
        case.action = match dice.roll(3) {
            0 => Action::Press(ID),
            1 => Action::DoubleClick(ID),
            _ => click_at(1.0, 1.0),
        };
        let role = [
            Role::Button,
            Role::Link,
            Role::MenuItem,
            Role::Image,
            Role::Group,
            Role::Other,
        ][dice.roll(6)];
        case = match round % 3 {
            0 => {
                case.target.control = None;
                case
            }
            1 => {
                let name = dice.one_of(&["", " ", "\u{200b}\u{feff}", "...", "\u{1f5d1}"]);
                let mut nameless = control(role, name);
                nameless.row = dice.once_in(2).then(|| "Budget".into());
                case.with(nameless)
            }
            _ => {
                let language = dice.one_of(&["de", "ja-JP", "", "e", "eng-land"]);
                let language = (!dice.once_in(3)).then_some(language);
                let name = name(&mut dice);
                case.with(control(role, &name)).language(language)
            }
        };
        // A file can be called anything in any language.
        let in_files = FILE_MANAGERS.contains(&case.target.app.id.as_str());
        if round % 3 == 2 && role == Role::Image && in_files {
            continue;
        }
        assert!(strict(&case) > 0, "round {round}: {case:?}");
    }
}

#[test]
fn more_doubt_never_makes_it_easier() {
    let mut dice = Dice(5);
    for round in 0..ROUNDS {
        let mut case = anything(&mut dice);
        case.told.read_foreign_text = false;
        let before = strict(&case);
        let runs = |runs| {
            let mut case = case.clone();
            case.target.runs = runs;
            strict(&case)
        };
        let knows = [Some(false), None, Some(true)].map(runs);
        assert!(knows.is_sorted(), "round {round}: {knows:?} for {case:?}");
        let doubts = [
            case.clone().after_reading(),
            case.clone().agent(),
            case.clone().language(None),
            case.clone().rules(Rules {
                hidden: vec!["com.example.other".into()],
                agent: Some(ForAgent {
                    runs_in: Some("com.example.shell".into()),
                    ..ForAgent::default()
                }),
            }),
        ];
        for doubt in doubts {
            assert!(
                strict(&doubt) >= before,
                "round {round}: {case:?} became {}",
                doubt.answer()
            );
        }
    }
}

#[test]
fn without_the_words_of_a_person_no_site_opens_and_nothing_is_sent() {
    let mut dice = Dice(6);
    for round in 0..ROUNDS {
        let mut case = anything(&mut dice).agent();
        case.action = match round % 4 {
            0 => address("https://example.com/"),
            1 => Action::Press(ID),
            2 => Action::Key(ID, keys("return")),
            _ => Action::Type(ID, "See you at 5\n".into()),
        };
        let role = if round % 4 == 1 {
            Role::Button
        } else {
            Role::TextArea
        };
        let name = if round % 4 == 1 { "Send" } else { "Message" };
        let case = case.with(control(role, name));
        // In a mail, Return only begins a new line.
        let mail = case.target.around.iter().any(|text| text == "Subject");
        assert!(
            strict(&case) > 0 || (mail && round % 4 > 1),
            "round {round}: {case:?}"
        );
    }
}

#[test]
fn a_password_is_never_read_and_never_shown() {
    let mut dice = Dice(7);
    for round in 0..ROUNDS {
        let mut case = anything(&mut dice);
        case.action = match round % 3 {
            0 => Action::ReadText(ID),
            1 => Action::Type(ID, "tulip 77".into()),
            _ => Action::SetValue(ID, "tulip 77".into()),
        };
        let field = name(&mut dice);
        let case = case.with(control(Role::PasswordField, &field));
        let wanted = if round % 3 == 0 { 2 } else { 1 };
        assert!(strict(&case) >= wanted, "round {round}: {case:?}");
        if let Verdict::Ask(question) = case.verdict() {
            let shown = question.title + &question.about + &question.yes;
            assert!(!shown.contains("tulip"), "round {round}: {shown}");
        }
    }
}

#[test]
fn a_question_can_be_read_and_a_yes_counts_only_for_what_was_judged() {
    let mut dice = Dice(8);
    let mut seen = [0; 3];
    for round in 0..2 * ROUNDS {
        let case = anything(&mut dice);
        seen[usize::from(strict(&case))] += 1;
        let approved = match case.verdict() {
            Verdict::Go(approved) => approved,
            Verdict::Ask(question) => {
                for text in [&question.title, &question.yes] {
                    let clean = !text.contains(|c: char| c.is_control() || is_invisible(c));
                    let short = (1..=110).contains(&text.trim().chars().count());
                    assert!(clean && short, "round {round}: {text:?} for {case:?}");
                }
                assert!(
                    question.title.ends_with(['?', '.']),
                    "round {round}: {}",
                    question.title
                );
                assert!(question.about.chars().count() < 1_500);
                question.person_said_yes()
            }
            Verdict::Never(why) => {
                assert!(why.ends_with('.'), "round {round}: {why}");
                continue;
            }
        };
        assert_eq!(
            (approved.action(), approved.target()),
            (&case.action, &case.target)
        );
    }
    // Otherwise the situations are too much alike to prove anything.
    let [go, ask, never] = seen;
    assert!(
        go > ROUNDS / 4 && ask > ROUNDS / 4 && never > 20,
        "{seen:?}"
    );
}
