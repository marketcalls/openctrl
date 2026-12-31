//! Whether a task does the same every time that somebody asks for it. When in doubt it does not, and the AI does it again.

use super::deed::Deed;
use super::request::{Request, is_in, plain, words_of};
use super::spot::{Spot, is_used};
use super::step::Way;
use crate::action::{Dial, Keys};
use crate::address::Address;
use crate::privacy::Masker;
use crate::screen::Role;

/// A longer task is no routine.
const STEPS: usize = 30;
const STATES: usize = 300;

/// What stands on buttons and in menus everywhere. Any other name may be a person, a message or a file.
const BUTTONS: &str = "\
    a about account actions add address advanced and appearance apply archive arrange as at attach bar battery bluetooth \
    body bold bookmark bookmarks brightness browse browser by calendar camera cancel cc center channel chat clear close code \
    collapse color columns compose confirm connect contact contacts continue copy create crop cut dark date default delete \
    description desktop details dialog disconnect discard display do document documents done dont download downloads draft \
    drafts duplicate edit effects email empty enable enter erase event exit expand export favorites field file files filter \
    find finish folder folders font for format forward full gallery general get go group help hide history home icons image \
    import in inbox info insert inspector italic item items keep keyboard kind label language layout left light line link \
    links list location login mail menu message messages microphone minimize mode month mouse move mute name network new \
    next no note notes notifications of off ok okay on open options order out page pages panel password paste pause photo \
    photos play playlist picture post preferences preview print privacy profile project quit recent record refresh reload \
    remove rename replace reply reset resize restore return rotate row rows run save screen search select send settings \
    share sheet show sidebar sign sign-in size skip sort sound start status stop subject submit switch table tag text theme \
    time title to toolbar tools trash turn type underline update upload url use user video view volume website week wi-fi \
    window windows with without yes your zoom";

/// They bring back something from before, and nobody knows what that is then.
const FROM_BEFORE: &str = "paste undo redo repeat";

const SECRETS: &str = "password passcode passphrase pin cvv cvc code secret key phrase";

/// Keys whose effect depends on nothing but what has the focus.
const KEYS: &str = "return escape tab space backspace delete";

pub(super) fn qualifies(words: &str, request: &Request, way: &Way) -> bool {
    let does_nothing = |deed: &Deed| {
        matches!(
            deed,
            Deed::WaitFor { .. } | Deed::Scroll { .. } | Deed::Hover(_)
        )
    };
    let rules = Fixed { request };
    let deeds = || way.steps.iter().map(|step| &step.deed);
    request.is_fixed()
        && way.steps.len() <= STEPS
        && way.states.len() <= STATES
        && !deeds().all(does_nothing)
        && deeds().all(|deed| rules.allows(deed))
        && way.steps.iter().all(|step| step.shows())
        && !is_private(words, deeds())
}

/// Whether pressing something with this name brings back what was copied or done before.
pub(super) fn is_from_before(name: &str) -> bool {
    words_of(&plain(name)).any(|word| is_in(FROM_BEFORE, word))
}

/// Whether it is made of nothing but words that stand on buttons everywhere.
pub(super) fn is_usual(name: &str) -> bool {
    words_of(&plain(name)).all(|word| is_in(BUTTONS, word))
}

struct Fixed<'a> {
    request: &'a Request,
}

impl Fixed<'_> {
    fn allows(&self, deed: &Deed) -> bool {
        match deed {
            Deed::OpenApp(_) | Deed::OpenFolder(_) | Deed::WaitFor { .. } => true,
            Deed::CloseApp(name) => self.request.names(name),
            Deed::OpenUrl(address) => {
                let address = Address::read(address).and_then(Result::ok);
                address.is_some_and(|address| self.request.names_address(&address))
            }
            Deed::FocusWindow { app, title } => {
                self.request.names(app) || self.request.names(title)
            }
            Deed::Press(spot)
            | Deed::Also(spot)
            | Deed::DoubleClick(spot)
            | Deed::RightClick(spot) => self.names(spot),
            Deed::Hover(spot) => self.names(spot),
            Deed::SetValue(spot, text) | Deed::Type(spot, text) => {
                self.request.names(text)
                    && !text.contains(char::is_control)
                    && self.names_field(spot)
            }
            Deed::Menu(names) => {
                !names.is_empty() && names.iter().all(|name| self.names_button(name))
            }
            Deed::Drag { from, to } => self.names(from) && self.names(to),
            Deed::Scroll { control, .. } => control.as_ref().is_none_or(|spot| !is_secret(spot)),
            // For a list, the names of what is selected in it were looked at when the step was written down.
            Deed::Key(spot, keys) => {
                let is_any_list = spot.is_list() && spot.row.is_none() && !is_secret(spot);
                is_fixed_key(keys) && (is_any_list || self.names_field(spot))
            }
            // Of the others nobody can see whether they are still needed.
            Deed::Adjust(dial) => match dial {
                Dial::SoundOff | Dial::SoundOn | Dial::DarkMode | Dial::LightMode => true,
                Dial::Volume(percent) | Dial::Brightness(percent) => {
                    self.request.names(&percent.to_string())
                }
                _ => false,
            },
        }
    }

    /// Whether the request itself says that it is about this control.
    fn names(&self, spot: &Spot) -> bool {
        if is_secret(spot) {
            return false;
        }
        if let Some(row) = &spot.row {
            // A row can repeat what stands on its button.
            let name = plain(&spot.name);
            let on_it = |word: &str| words_of(&name).any(|own| own == word);
            let known = spot.name.trim().is_empty() || self.names_button(&spot.name);
            return known && self.request.has_words(row, on_it) && !self.only(row, &name);
        }
        match is_used(spot.role) {
            true => self.names_button(&spot.name),
            false => self.request.names(&spot.name),
        }
    }

    /// Whether a row says nothing but what stands on the button. Then it does not tell which row it is.
    fn only(&self, row: &str, name: &str) -> bool {
        let row = plain(row);
        !self.request.names(&row)
            && words_of(&row).all(|word| words_of(name).any(|own| own == word))
    }

    /// What a field is called does not matter, only what gets into it.
    fn names_field(&self, spot: &Spot) -> bool {
        let field = matches!(spot.role, Role::TextField | Role::TextArea);
        match field && spot.row.is_none() {
            true => !is_secret(spot),
            false => self.names(spot),
        }
    }

    fn names_button(&self, name: &str) -> bool {
        let usual = |word: &str| is_in(BUTTONS, word);
        self.request.has_words(name, usual) && !is_from_before(name)
    }
}

fn is_secret(spot: &Spot) -> bool {
    let secret = |word: &str| is_in(SECRETS, word);
    spot.role == Role::PasswordField || words_of(&plain(&spot.name)).any(secret)
}

/// A letter is a text that nobody compared with the request, and an arrow chooses whatever comes next.
fn is_fixed_key(keys: &Keys) -> bool {
    let held = keys.main || keys.alt || keys.other;
    let is_letter = keys.key.chars().count() == 1;
    // Copy, cut, paste and undo.
    let from_before = keys.main && ["c", "x", "v", "z", "y"].contains(&keys.key.as_str());
    is_in(KEYS, &keys.key) || (held && is_letter && !from_before)
}

/// Whether anything in it would be hidden from the AI.
fn is_private<'a>(words: &str, deeds: impl Iterator<Item = &'a Deed>) -> bool {
    let mut masker = Masker::new(Some(words));
    for deed in deeds {
        let text = match deed {
            Deed::OpenApp(text) | Deed::CloseApp(text) | Deed::OpenUrl(text) => text.clone(),
            Deed::FocusWindow { app, title } => format!("{app}: {title}"),
            Deed::SetValue(_, text) | Deed::Type(_, text) | Deed::WaitFor { text, .. } => {
                text.clone()
            }
            Deed::Menu(names) => names.join(" "),
            _ => String::new(),
        };
        let spots = match deed {
            Deed::Drag { from, to } => vec![from, to],
            _ => deed.spot().into_iter().collect(),
        };
        let names = spots.iter().map(|spot| {
            let row = spot.row.as_deref().unwrap_or_default();
            format!("{} = {text} in row {row}", spot.name)
        });
        let lines: Vec<_> = names.chain([text.clone()]).collect();
        lines.iter().for_each(|line| {
            masker.mask(line);
        });
    }
    masker.hid_something()
}

#[cfg(test)]
mod tests {
    use super::super::step::Step;
    use super::*;
    use crate::action::Direction;

    fn spot(role: Role, name: &str, row: Option<&str>) -> Spot {
        Spot {
            role,
            name: name.into(),
            row: row.map(Into::into),
            place: None,
        }
    }

    fn button(name: &str) -> Spot {
        spot(Role::Button, name, None)
    }

    fn body() -> Spot {
        spot(Role::TextArea, "Body", None)
    }

    fn key(keys: &str) -> Deed {
        let has = |held: &str| keys.contains(held);
        let keys = Keys {
            key: keys.rsplit('+').next().unwrap_or_default().into(),
            main: has("main+"),
            shift: has("shift+"),
            alt: has("alt+"),
            other: false,
        };
        Deed::Key(body(), keys)
    }

    /// With steps that everybody could see working.
    fn may_be_saved(words: &str, deeds: Vec<Deed>) -> bool {
        let step = |deed| Step {
            deed,
            asked: false,
            foreign: false,
            aim: 0,
            before: None,
            after: Some(super::super::step::After::nothing()),
        };
        let way = Way {
            steps: deeds.into_iter().map(step).collect(),
            states: Vec::new(),
        };
        qualifies(words, &Request::new(words), &way)
    }

    #[track_caller]
    fn check(words: &str, good: Vec<Deed>, bad: Vec<Deed>) {
        for (number, deed) in good.into_iter().enumerate() {
            assert!(may_be_saved(words, vec![deed]), "good {number}: {words}");
        }
        for (number, deed) in bad.into_iter().enumerate() {
            assert!(!may_be_saved(words, vec![deed]), "bad {number}: {words}");
        }
    }

    #[test]
    fn every_app_window_and_address_that_was_chosen_has_to_be_named() {
        let window = |app: &str, title: &str| Deed::FocusWindow {
            app: app.into(),
            title: title.into(),
        };
        check(
            "Close Notes and go to example.org/a",
            vec![
                Deed::CloseApp("Notes".into()),
                Deed::OpenUrl("https://example.org/a".into()),
                window("Notes", "Plan"),
            ],
            vec![
                Deed::CloseApp("Chat".into()),
                Deed::OpenUrl("https://example.org/b".into()),
                window("Chat", "Alex"),
            ],
        );
        assert!(may_be_saved("Go to Plan", vec![window("Notes", "Plan")]));
    }

    #[test]
    fn every_item_that_was_chosen_has_to_be_named() {
        let drag = |from, to| Deed::Drag { from, to };
        let cell = |name| spot(Role::Cell, name, None);
        let in_row = |name, row| Deed::Press(spot(Role::Button, name, Some(row)));
        check(
            "Move plan.txt to Receipts and clear the list of Kim",
            vec![
                Deed::DoubleClick(cell("plan.txt")),
                drag(cell("plan.txt"), cell("Receipts")),
                in_row("Delete", "Kim"),
                in_row("Delete", "Kim Delete"),
            ],
            vec![
                Deed::DoubleClick(cell("letter.txt")),
                Deed::RightClick(cell("letter.txt")),
                Deed::Press(cell("letter.txt")),
                Deed::Also(cell("letter.txt")),
                Deed::Press(cell("Delete")),
                Deed::Press(cell("")),
                Deed::Press(button("")),
                Deed::Press(button("Alex")),
                drag(cell("plan.txt"), cell("Bin")),
                drag(cell("letter.txt"), cell("Receipts")),
                in_row("Delete", "Alex"),
                in_row("Delete", "Kim 10:42"),
                in_row("Alex", "Kim"),
                // Every row could say that.
                in_row("Delete", "Delete"),
            ],
        );
    }

    /// The way in which a person renames a file, too: choose it, press return, write the name, press return.
    #[test]
    fn a_file_that_is_renamed_with_keys_can_be_saved() {
        let press_return = |spot| {
            let Deed::Key(_, keys) = key("return") else {
                unreachable!()
            };
            Deed::Key(spot, keys)
        };
        let way = |file: &str, new: &str| {
            vec![
                Deed::Press(spot(Role::Image, file, None)),
                press_return(spot(Role::List, "icon view", None)),
                Deed::SetValue(spot(Role::TextField, "", None), new.into()),
                press_return(spot(Role::TextField, "", None)),
            ]
        };
        const WORDS: &str = "Rename plan.txt to notes.txt";
        let list = |name, row| spot(Role::List, name, row);
        check(
            WORDS,
            vec![press_return(list("icon view", None))],
            vec![
                press_return(list("PIN code", None)),
                press_return(list("icon view", Some("letter.txt"))),
                Deed::Press(list("icon view", None)),
            ],
        );
        assert!(may_be_saved(WORDS, way("plan.txt", "notes.txt")));
        assert!(!may_be_saved(WORDS, way("letter.txt", "notes.txt")));
        assert!(!may_be_saved(WORDS, way("plan.txt", "letter.txt")));
    }

    #[test]
    fn what_was_copied_or_done_before_is_another_thing_every_time() {
        let menu = |names: [&str; 2]| Deed::Menu(names.map(Into::into).into());
        check(
            "Copy the text of plan and put the date in the title",
            vec![
                Deed::Press(button("Copy")),
                menu(["Edit", "Copy"]),
                menu(["Insert", "Date"]),
            ],
            vec![
                Deed::Press(button("Paste")),
                Deed::Press(button("Undo")),
                menu(["Edit", "Paste"]),
                menu(["Edit", "Redo"]),
                menu(["Open Recent", "letter.txt"]),
                Deed::Menu(vec![]),
            ],
        );
    }

    #[test]
    fn a_key_must_not_type_choose_or_paste_something() {
        let keys = |keys: &[&str]| keys.iter().map(|keys| key(keys)).collect();
        check(
            "Make the text bold",
            keys(&[
                "return",
                "escape",
                "tab",
                "main+b",
                "main+shift+s",
                "main+a",
            ]),
            keys(&[
                "b",
                "shift+b",
                "down",
                "up",
                "end",
                "main+v",
                "main+shift+v",
                "main+z",
                "main+c",
                "main+down",
            ]),
        );
    }

    #[test]
    fn typing_must_not_press_a_key_that_nobody_named() {
        let into = |text: &str| Deed::Type(body(), text.into());
        check(
            "Type hi Sam into the body",
            vec![into("hi Sam"), into("hi")],
            vec![
                into("hi\n"),
                into("hi\nSam"),
                into("hi\tSam"),
                into("ho"),
                into(""),
            ],
        );
    }

    #[test]
    fn a_field_for_a_secret_is_never_touched() {
        let set = |name| Deed::SetValue(spot(Role::TextField, name, None), "hall".into());
        let secret = Deed::Press(spot(Role::PasswordField, "Name", None));
        let scroll = Deed::Scroll {
            control: Some(spot(Role::TextArea, "Secret key", None)),
            direction: Direction::Down,
            pages: 1.0,
        };
        check(
            "Set the name to hall",
            vec![set("Name"), set("Anything")],
            vec![
                set("PIN"),
                set("New password"),
                set("Security code"),
                secret,
                scroll,
            ],
        );
    }

    #[test]
    fn only_a_dial_that_says_how_it_shall_be_is_the_same_every_time() {
        let dials = |dials: &[Dial]| dials.iter().copied().map(Deed::Adjust).collect();
        check(
            "Set the sound for work",
            dials(&[
                Dial::SoundOff,
                Dial::SoundOn,
                Dial::DarkMode,
                Dial::LightMode,
            ]),
            dials(&[
                Dial::Louder,
                Dial::Darker,
                Dial::PlayOrPause,
                Dial::Screenshot,
                Dial::OpenScreenshot,
            ]),
        );
    }

    #[test]
    fn a_volume_is_the_same_every_time_if_the_request_names_it() {
        let volume = |percent| Deed::Adjust(Dial::Volume(percent));
        check(
            "Open the player and set the volume to 40",
            vec![volume(40)],
            vec![volume(4), volume(100), Deed::Adjust(Dial::Brightness(60))],
        );
    }

    #[test]
    fn a_task_has_to_do_something() {
        let scroll = || Deed::Scroll {
            control: None,
            direction: Direction::Down,
            pages: 1.0,
        };
        let words = "Go to the end";
        assert!(!may_be_saved(words, vec![]));
        assert!(!may_be_saved(
            words,
            vec![scroll(), Deed::Hover(button("End"))]
        ));
        assert!(may_be_saved(
            words,
            vec![scroll(), Deed::Press(button("Go"))]
        ));
        assert!(!may_be_saved(
            words,
            vec![Deed::Press(button("Go")); STEPS + 1]
        ));
    }

    #[test]
    fn what_openctrl_hides_from_the_ai_is_never_kept() {
        let card = ["4111", "1111", "1111", "1111"].join(" ");
        let words = format!("Set the number to {card}");
        let number = spot(Role::TextField, "Number", None);
        let set = |text: &str| vec![Deed::SetValue(number.clone(), text.into())];
        assert!(!may_be_saved(&words, set(&card)));
        assert!(may_be_saved("Set the number to 4111", set("4111")));
    }
}
