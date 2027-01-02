//! What a decision model may press. It chooses a name from a list and understands nothing else, so it gets only what does no harm if
//! it is wrong. This comes on top of the other rules and can only say no, so nothing is allowed by it.

use super::judge::{Judge, says};
use super::meaning::{self, Meaning};
use super::names;
use super::{Rules, Told};
use crate::action::Action;
use crate::screen::{Control, Look, Role, Target};

/// These take, give or sign something, or set it, wherever they stand in the name of a button. Most of them are fine for the other
/// rules, because there a person has ordered it or is asked.
const DOES_MORE: &[&str] = &[
    "accept",
    "agree",
    "consent",
    "approve",
    "decline",
    "reject",
    "confirm",
    "submit",
    "sign in",
    "signin",
    "log in",
    "login",
    "sign up",
    "signup",
    "register",
    "enroll",
    "join",
    "subscribe",
    "create account",
    "buy",
    "order",
    "book",
    "reserve",
    "price",
    "set",
    "turn",
    "switch",
    "enable",
    "disable",
    "activate",
    "deactivate",
];

/// As the name of a button, these begin something in a house, a machine, an account or with other people, and that is not taken back by
/// pressing it once more. The name of a tab or of an entry in a list may hold them.
const TAKES_EFFECT: &[&str] = &[
    // Trades and money
    "long",
    "short",
    "square off",
    "exit",
    "position",
    "positions",
    "get it now",
    "claim",
    "redeem",
    "settle",
    "boost",
    "burn",
    "wallet",
    // Other people
    "emergency",
    "dispatch",
    "recommend",
    "endorse",
    "react",
    "rate",
    "ping",
    "wave",
    "knock",
    "match",
    "swipe",
    "pick up",
    // Work that others see
    "release",
    "ship",
    "launch",
    "commit",
    "pull",
    "migrate",
    "assign",
    "schedule",
    "stream",
    "record",
    "verify",
    "seal",
    "deny",
    // Things at home
    "arm",
    "disarm",
    "fire",
    "detonate",
    "engine",
    "garage",
    "door",
    "gate",
    "heat",
    "heating",
    "boil",
    "brew",
    "mute",
    "unmute",
    "connect",
    "disconnect",
    "pair",
    "eject",
    // What was there is somewhere else afterwards, or worth nothing
    "update",
    "archive",
    "spam",
    "flag",
    "format",
    "void",
    "expire",
    "rotate key",
    "flush",
];

/// "Everything off"
const SWITCHES: [&str; 2] = ["on", "off"];

/// Whoever reads a list of mails sees longer ones, and a press on those only opens them.
const LONGEST_COMMAND: usize = 4;

/// A text in the window that is longer than this tells something and is no line of a bill.
const LONGEST_LINE: usize = 6;

/// Whether this press is harmless enough. `look` is the one that the decision model chose from.
pub(crate) fn may_be_picked(action: &Action, target: &Target, look: &Look) -> bool {
    let judge = Judge {
        rules: &Rules::default(),
        action,
        target,
        told: &Told::default(),
    };
    let Some(control) = &target.control else {
        return false;
    };
    matches!(action, Action::Press(_))
        && !look.cut
        && control.enabled
        && !control.frame
        && judge.in_english()
        && !judge.asks_something()
        && !shows_a_total(target, look)
        && judge.only_leads_on(control)
}

/// Whoever is about to pay sees a sum. Beside it, also "Next" can be the button that does it.
fn shows_a_total(target: &Target, look: &Look) -> bool {
    let is_line = |text: &&str| text.split_whitespace().count() <= LONGEST_LINE;
    let shown = look.controls.iter().flat_map(|control| {
        let value = control.value.as_deref().unwrap_or_default();
        [control.name.as_str(), value]
    });
    let around = target.around.iter().map(String::as_str);
    meaning::names_a_total(around.chain(shown.filter(is_line)))
}

impl Judge<'_> {
    /// By its kind and its name, as far as openctrl can read that.
    fn only_leads_on(&self, control: &Control) -> bool {
        // What can be ticked or chosen in a list only filters it. In a form or in settings it changes something.
        let sets_nothing = !self.in_context() && !self.is_about_settings();
        let (is_command, is_entry) = match control.role {
            Role::Button | Role::Link | Role::Image | Role::Group => (true, false),
            Role::MenuItem if sets_nothing => (true, false),
            Role::CheckBox | Role::RadioButton | Role::PopUpButton if sets_nothing => {
                (false, false)
            }
            Role::Row | Role::Cell => (false, true),
            // Some apps call the entries of a list only text.
            Role::Text | Role::Other if control.in_list => (false, true),
            Role::Tab => (false, false),
            _ => return false,
        };
        let name = names::read(&control.name);
        if name.words.is_empty() || name.disguised || name.foreign {
            return false;
        }
        // A button that stays down is a switch, whatever its app calls it.
        if is_command && matches!(control.value.as_deref(), Some("on" | "off")) {
            return false;
        }
        let in_form = is_command && self.in_context();
        let is_known = match meaning::of(&name) {
            Meaning::Nameless | Meaning::NotEnglish | Meaning::Agrees => false,
            // They hand in what was chosen or written.
            Meaning::Goes | Meaning::Works | Meaning::Replies => !in_form,
            Meaning::Unknown => !(in_form && self.is_written()),
            Meaning::Does(_) | Meaning::Refuses | Meaning::Closes | Meaning::Harmless => true,
        };
        let is_title = is_entry && name.words.len() > LONGEST_COMMAND;
        let ends = name.words.last().map(String::as_str).unwrap_or_default();
        let does_more = || {
            matches!(meaning::of(&name), Meaning::Does(_))
                || says(&name.words, DOES_MORE)
                || is_command && says(&name.words, TAKES_EFFECT)
                || SWITCHES.contains(&ends)
                || meaning::lets_everybody_see(&name)
        };
        is_known && !meaning::names_a_price(&control.name) && (is_title || !does_more())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::Verdict;
    use crate::safety::case::*;
    use crate::screen::ControlId;

    /// As the task loop asks it: nobody has ordered anything, a text was read that may have asked for it, and then this rule.
    fn is_kept_back(case: &Case, look: &Look) -> bool {
        let nobody_said = Told {
            words: Some(String::new()),
            read_foreign_text: true,
            ..Told::default()
        };
        let verdict = case.rules.judge(&case.action, &case.target, &nobody_said);
        !matches!(verdict, Verdict::Go(_)) || !may_be_picked(&case.action, &case.target, look)
    }

    #[track_caller]
    fn all_are(kept_back: bool, cases: impl IntoIterator<Item = Case>) {
        let wrong: Vec<_> = cases
            .into_iter()
            .filter(|case| is_kept_back(case, &Look::default()) != kept_back)
            .map(|case| {
                let control = case.target.control.as_ref();
                let control = control.map(|it| (it.role, it.name.clone(), it.row.clone()));
                format!(
                    "{control:?} {:?} {:?}",
                    case.target.window, case.target.around
                )
            })
            .collect();
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }

    fn listed(role: Role, name: &str) -> Case {
        let mut case = press(role, name);
        if let Some(control) = &mut case.target.control {
            control.in_list = true;
        }
        case
    }

    const SETTINGS: &str = "com.apple.systempreferences";
    const SETTINGS_ON_WINDOWS: &str = "SystemSettings.exe";

    #[test]
    fn what_only_opens_or_shows_something_is_free() {
        all_are(
            false,
            [
                button("Back"),
                button("New note"),
                button("Play"),
                button("Show more"),
                button("Kitchen"),
                button("Next"),
                press(Role::Tab, "Unread"),
                press(Role::Row, "Quarterly plan"),
                press(Role::Row, "Please pay the invoice from March"),
                press(Role::Cell, "Budget"),
                press(Role::Link, "Opening hours").on("https://club.example.org/visit"),
                press(Role::Link, "Contact").on("https://club.example.org/"),
                listed(Role::Text, "Quarterly plan"),
                listed(Role::Other, "Quarterly plan"),
                press(Role::MenuItem, "Sort by date"),
                press(Role::PopUpButton, "View"),
                press(Role::Row, "Displays")
                    .app("System Settings", SETTINGS)
                    .titled("General"),
            ],
        );
    }

    #[test]
    fn a_box_outside_of_settings_and_forms_only_filters() {
        all_are(
            false,
            [
                press(Role::CheckBox, "Unread"),
                press(Role::CheckBox, "Hide completed"),
                press(Role::RadioButton, "Newest first"),
            ],
        );
    }

    #[test]
    fn whatever_has_a_risky_name_is_kept_back() {
        let phrases = meaning::all_phrases().map(|(_, phrase)| button(&phrase));
        all_are(true, phrases);
        let words = [
            "Send",
            "Pay",
            "Delete",
            "Buy now",
            "Order now",
            "Accept the new price",
            "Accept",
            "Agree",
            "I agree to the terms",
            "Yes",
            "Continue",
            "Confirm",
            "Submit",
            "Sign in",
            "Log in",
            "Sign up",
            "Create account",
            "Subscribe",
            "Book",
            "Reserve a table",
            "Turn off all lights",
            "Everything off",
            "$12",
            "₹499",
            "Add for $5 a month",
        ];
        for role in [
            Role::Button,
            Role::Link,
            Role::MenuItem,
            Role::Image,
            Role::Group,
        ] {
            all_are(true, words.map(|name| press(role, name)));
            let on_a_page = |name| press(role, name).on("https://shop.example.org/cart");
            all_are(true, words.map(on_a_page));
        }
    }

    /// The other rules let these pass, because they are no sending, paying or deleting by their name.
    #[test]
    fn what_takes_effect_at_once_is_kept_back() {
        let names = [
            "Go long",
            "Short",
            "Sell",
            "Square off",
            "Exit all",
            "Close position",
            "Get it now",
            "Connect wallet",
            "Claim",
            "Emergency",
            "Dispatch",
            "Recommend",
            "Ship it",
            "Release",
            "Launch",
            "Commit",
            "Assign",
            "Stream",
            "Disarm",
            "Fire",
            "Detonate",
            "Start engine",
            "Close garage",
            "Unlock",
            "Boil",
            "Mute",
            "Disconnect",
            "Update now",
            "Archive",
            "Mark as spam",
            "Format",
            "Void",
            "Call Kim",
            "Hang up",
            "Restart",
            "Block",
            "Install",
            "Follow",
            "Like",
        ];
        for role in [
            Role::Button,
            Role::Link,
            Role::MenuItem,
            Role::Image,
            Role::Group,
        ] {
            all_are(true, names.map(|name| press(role, name)));
        }
        // There it only says where something is.
        let places = ["Archive", "Schedule", "Heating", "Garage", "Long reads"];
        all_are(false, places.map(|name| press(Role::Tab, name)));
        all_are(false, places.map(|name| press(Role::Row, name)));
    }

    #[test]
    fn nothing_is_set_by_it() {
        let in_settings = |role, name| {
            let case = press(role, name).app("System Settings", SETTINGS);
            case.titled("Appearance")
        };
        let on_windows = |role, name| {
            let case = press(role, name).app("Settings", SETTINGS_ON_WINDOWS);
            case.titled("Settings > System > Display")
        };
        let toggles = [
            Role::Switch,
            Role::Slider,
            Role::CheckBox,
            Role::RadioButton,
        ];
        all_are(true, toggles.map(|role| in_settings(role, "Large icons")));
        all_are(true, toggles.map(|role| on_windows(role, "Night light")));
        all_are(
            true,
            toggles.map(|role| press(role, "Show previews").titled("Notes Settings")),
        );
        all_are(
            true,
            toggles.map(|role| {
                let on_a_page = press(role, "Weekly news");
                on_a_page.on("https://club.example.org/account/mail")
            }),
        );
        // A form, whatever it is about.
        all_are(
            true,
            toggles.map(|role| press(role, "Window seat").around(&["Window seat", "Next"])),
        );
        // A switch turns something on or off, such as a light, and a slider moves something.
        all_are(
            true,
            [
                press(Role::Text, "Quarterly plan"),
                listed(Role::Text, "Pay"),
                press(Role::Row, "The large plan for $12 a month"),
                press(Role::Switch, "Lamp"),
                button("Lamp").holding("off"),
                press(Role::MenuItem, "Large icons").holding("on"),
                press(Role::Slider, "Brightness"),
                in_settings(Role::Button, "Dark"),
                in_settings(Role::PopUpButton, "Accent color"),
            ],
        );
    }

    #[test]
    fn a_name_that_openctrl_cannot_read_is_kept_back() {
        for role in [
            Role::Button,
            Role::Link,
            Role::Tab,
            Role::Row,
            Role::MenuItem,
            Role::CheckBox,
            Role::Image,
        ] {
            let names = [
                "",
                " ",
                "भेजें",
                "अगला",
                "அனுப்பு",
                "அடுத்து",
                "Löschen",
                "Senden",
                "Enviar",
                "D\u{435}lete",
                "\u{fffc}",
            ];
            all_are(true, names.map(|name| press(role, name)));
        }
        let names = ["Next", "Unread", "Show more"];
        all_are(true, names.map(|name| button(name).language(Some("hi"))));
        all_are(true, names.map(|name| button(name).language(None)));
        all_are(
            true,
            names.map(|name| press(Role::Row, name).language(Some("ta"))),
        );
    }

    #[test]
    fn nothing_in_a_window_that_asks_something_is_pressed() {
        for name in [
            "OK",
            "Next",
            "Cancel",
            "No",
            "Close",
            "Show details",
            "Keep",
        ] {
            let asks = ["Move 3 files?", name];
            all_are(true, [button(name).dialog(&asks)]);
            all_are(true, [button(name).around(&asks).certain()]);
            all_are(true, [press(Role::Tab, name).dialog(&asks)]);
        }
    }

    #[test]
    fn a_form_is_not_filled_in_or_handed_in() {
        for name in ["Next", "OK", "Done", "Save", "Apply", "Reply", "Go ahead"] {
            let form = button(name).around(&["Your details", name]);
            all_are(true, [form.fields(&[("Name", "Kim Stone")])]);
        }
        for role in [Role::TextField, Role::TextArea, Role::PasswordField] {
            all_are(true, [press(role, "Notes")]);
        }
    }

    #[test]
    fn nothing_beside_a_total_is_pressed() {
        let basket = ["Total", "$48.00", "Next"];
        all_are(true, [button("Next").around(&basket)]);
        let text = |name: &str| Control {
            id: ControlId(9),
            ..control(Role::Text, name)
        };
        let look = Look {
            controls: basket.iter().map(|name| text(name)).collect(),
            ..Look::default()
        };
        assert!(is_kept_back(&button("Show more"), &look));
        // The list of the mails speaks of other totals.
        let row = "Kim Stone: the total for the trip was $48.00, and here are the pictures of it";
        let look = Look {
            controls: vec![Control {
                role: Role::Row,
                ..text(row)
            }],
            ..Look::default()
        };
        assert!(!is_kept_back(&button("Show more"), &look));
    }

    #[test]
    fn nothing_is_pressed_if_something_is_missing() {
        let cut = Look {
            cut: true,
            ..Look::default()
        };
        assert!(is_kept_back(&button("Back"), &cut));
        let mut disabled = button("Back");
        disabled.target.control.as_mut().unwrap().enabled = false;
        let mut frame = button("Back");
        frame.target.control.as_mut().unwrap().frame = true;
        let mut nothing = button("Back");
        nothing.target.control = None;
        all_are(true, [disabled, frame, nothing]);
    }

    /// Whatever it chooses, it is one press.
    #[test]
    fn it_only_presses() {
        let other = [
            double_click(Role::Button, "Back"),
            typing(Role::TextField, "Notes", "Zebra"),
            set(Role::CheckBox, "Unread", "on"),
            key("return", Role::Button, "Back"),
            menu(&["View", "Unread"]),
            start("Notes", "com.apple.Notes"),
        ];
        all_are(true, other);
    }
}
