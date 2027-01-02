//! What a decision model may press. It chooses a name from a list and understands nothing else, so it gets only what does no harm if
//! it is wrong. This comes on top of the other rules and can only say no, so nothing is allowed by it.

use super::judge::{Judge, says};
use super::meaning::{self, Meaning};
use super::names::{self, Name};
use super::ordered::is_in;
use super::{Rules, Told, foreign, leads, money};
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

/// As the only thing that the name of an entry speaks of, one press may switch it: "Living room light".
const SWITCHED: &str = "light lights lamp lamps fan fans music alarm alarms bluetooth wifi fi camera cameras microphone heating heater \
                        thermostat socket plug outlet blinds curtains shutter shutters garage door gate lock siren kettle oven airplane \
                        disturb hotspot vpn sound";

/// "Everything off"
const SWITCHES: [&str; 2] = ["on", "off"];

/// Whoever reads a list of mails sees longer ones, and a press on those only opens them.
const LONGEST_COMMAND: usize = 4;

/// An entry of a list that is longer than this tells something and is no line of a bill.
const LONGEST_LINE: usize = 6;

/// How much the name of a control has to say before one press on it is harmless.
#[derive(Clone, Copy, PartialEq)]
enum Sort {
    /// Only its name tells what it does, so that name has to be known.
    Command,
    /// The same, and it is on or off.
    Box,
    /// It opens what it is called. That can be any name.
    Entry,
    /// It shows a part of the window.
    Tab,
}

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
        && target.complete
        && control.enabled
        && !control.frame
        && judge.in_english()
        && !judge.asks_something()
        && !shows_a_total(target, look)
        && judge.only_leads_on(control, look)
}

/// Whether the rules can read the names in this window. Otherwise a decision model could press nothing in it.
pub(crate) fn can_read_the_names(action: &Action, target: &Target) -> bool {
    let judge = Judge {
        rules: &Rules::default(),
        action,
        target,
        told: &Told::default(),
    };
    judge.in_english()
}

/// Whether one press on it does something else where it belongs to a form: "Next" hands it in, and a box is no filter there.
pub(crate) fn is_another_thing_in_a_form(control: &Control) -> bool {
    let sets = matches!(
        control.role,
        Role::CheckBox | Role::RadioButton | Role::PopUpButton | Role::MenuItem
    );
    sets || hands_in(&names::read(&control.name))
}

fn hands_in(name: &Name) -> bool {
    matches!(meaning::of(name), Meaning::Goes | Meaning::Works)
}

/// All that somebody reads in this window.
fn texts<'a>(target: &'a Target, look: &'a Look) -> impl Iterator<Item = &'a str> + Clone {
    let around = target.around.iter().map(String::as_str);
    around.chain(look.controls.iter().flat_map(said))
}

fn said(control: &Control) -> [&str; 2] {
    let value = control.value.as_deref().unwrap_or_default();
    [control.name.as_str(), value]
}

/// Whoever is about to pay sees a sum, and then also a tab or an entry can be a way to pay.
fn shows_a_total(target: &Target, look: &Look) -> bool {
    const OWED: [&str; 7] = ["pay", "fare", "cost", "costs", "fee", "fees", "charged"];
    // The list of the mails speaks of other totals.
    let is_line = |control: &&Control| {
        let is_entry = control.in_list || matches!(control.role, Role::Row | Role::Cell);
        !is_entry || control.name.split_whitespace().count() <= LONGEST_LINE
    };
    let around = target.around.iter().map(String::as_str);
    let shown = look.controls.iter().filter(is_line).flat_map(said);
    let all: Vec<&str> = around.chain(shown).collect();
    let is_owed = |text: &&str| says(&names::read(text).words, &OWED);
    all.iter().any(|text| names_a_price(text))
        && (meaning::speaks_of_a_total(all.iter().copied())
            || all.iter().any(is_owed)
            || !money::totals(all.iter().copied()).is_empty())
}

/// Also "Rs. 499" and "12 credits". The other rules look only for signs, because there a price is a reason for a question.
fn names_a_price(text: &str) -> bool {
    meaning::names_a_price(text) || money::names_a_price(text)
}

impl Judge<'_> {
    fn sort_of(&self, control: &Control) -> Option<Sort> {
        // What can be ticked or chosen in a list only filters it. In a form or in settings it changes something.
        let sets_nothing = !self.in_context() && !self.is_about_settings();
        Some(match control.role {
            Role::Button | Role::Link | Role::Image | Role::Group => Sort::Command,
            Role::MenuItem | Role::PopUpButton if sets_nothing => Sort::Command,
            Role::CheckBox | Role::RadioButton if sets_nothing => Sort::Box,
            Role::Row | Role::Cell => Sort::Entry,
            // Some apps call the entries of a list only text.
            Role::Text | Role::Other if control.in_list => Sort::Entry,
            Role::Tab => Sort::Tab,
            _ => return None,
        })
    }

    /// By its kind and its name, as far as openctrl can read that.
    fn only_leads_on(&self, control: &Control, look: &Look) -> bool {
        let Some(sort) = self.sort_of(control) else {
            return false;
        };
        let name = names::read(&control.name);
        if name.words.is_empty() || name.disguised || name.foreign || names_a_price(&control.name) {
            return false;
        }
        // A button that stays down is a switch, whatever its app calls it.
        let is_switch = matches!(control.value.as_deref(), Some("on" | "off"));
        match sort {
            Sort::Command | Sort::Box => {
                !(is_switch && sort == Sort::Command)
                    && leads::only_leads_on(&name, &control.name)
                    && !does_more(&name)
                    && !(hands_in(&name) && self.in_context())
                    && !texts(self.target, look).any(names_a_price)
            }
            Sort::Entry => !is_switch && self.opens_as_an_entry(&name),
            Sort::Tab => is_a_name(&name) && !does_more(&name),
        }
    }

    fn opens_as_an_entry(&self, name: &Name) -> bool {
        let is_in_settings = self.is_about_settings();
        let is_title = name.words.len() > LONGEST_COMMAND && !is_in_settings;
        let does_it = match is_title {
            true => begins_with_an_order(name),
            false => does_more(name),
        };
        let switched = || name.words.iter().any(|word| is_in(SWITCHED, word));
        // In settings, it opens the page about it.
        let is_switched = !is_title && !is_in_settings && switched();
        is_a_name(name) && !does_it && !is_switched
    }
}

/// Of a place or a thing, as far as anybody can tell, and not a yes or an order in another language.
fn is_a_name(name: &Name) -> bool {
    let meaning = meaning::of(name);
    let is_none = matches!(
        meaning,
        Meaning::Nameless | Meaning::NotEnglish | Meaning::Agrees
    );
    !is_none && !foreign::sets_something(name)
}

fn does_more(name: &Name) -> bool {
    let ends = name.words.last().map(String::as_str).unwrap_or_default();
    meaning::risk(name).is_some()
        || says(&name.words, DOES_MORE)
        || SWITCHES.contains(&ends)
        || meaning::lets_everybody_see(name)
}

/// "Delete this contact and all messages", and not "Please pay the invoice from March", which is the title of a mail.
fn begins_with_an_order(name: &Name) -> bool {
    const LONGEST_ORDER: usize = 3;
    (1..=LONGEST_ORDER.min(name.words.len())).any(|length| {
        let begin = &name.words[..length];
        let is_all = meaning::risk(&names::read(&begin.join(" "))).is_some_and(|risk| risk.whole);
        is_all || DOES_MORE.contains(&begin.join(" ").as_str())
    })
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
                let control = control.map(|it| (it.role, it.name.clone()));
                let title = case.target.window.as_ref().map(|it| it.title.as_str());
                format!("{control:?} in {title:?} {:?}", case.target.around)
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
                button("Next"),
                button("Newest first"),
                button("Go to inbox"),
                button("Zoom in"),
                button("Last 7 days"),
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
        let places = ["Archive", "Schedule", "Long reads", "Heating", "Garage"];
        all_are(false, places.map(|name| press(Role::Tab, name)));
        all_are(false, places[..3].iter().map(|name| press(Role::Row, name)));
    }

    /// However harmless it sounds. Somebody invents a new one every day, so only what is on the list of names that lead on is free.
    #[test]
    fn a_button_whose_name_nobody_knows_is_for_the_ai() {
        let names = "\
            Kitchen, Trash it, Close all, Reverse, Spend 500 coins, Grab it, I certify, Waive rights, Continue as Kim, Authenticate, \
            Lights out, Start car, Deliver dose, Thumbs up, Clock out, Reply, Forward, Heart, Check in, Trigger, Panic, \
            Enter contest, Use credits, Gamble, Flatten, Add margin, Go Plus, Start free, Finish, Complete, Obliterate, Get rid of it, \
            Junk, Tear down, Free up space, I do, I am over 18, Permit, Ratify, Logon, SSO, Continue as guest, Use fingerprint, \
            Open valve, Preheat, Print now, OK, Done, Apply, I understand, Cancel, Close, Add to cart, Save, 3, Open to everybody, \
            Play for credits, New meeting, New account, Back up, Read it aloud to all, Show me as online";
        for role in [
            Role::Button,
            Role::Link,
            Role::MenuItem,
            Role::Image,
            Role::Group,
            Role::CheckBox,
            Role::RadioButton,
            Role::PopUpButton,
        ] {
            all_are(true, names.split(',').map(|name| press(role, name.trim())));
        }
    }

    /// Nobody can tell what one press on them does: "make it dark in here" and a button called "Light" that says nothing of on or off.
    #[test]
    fn what_can_be_switched_is_for_the_ai() {
        let names = [
            "Light",
            "Lamp",
            "Fan",
            "Music",
            "Alarm",
            "Bluetooth",
            "Wi-Fi",
            "Camera",
            "Microphone",
            "Heating",
            "Airplane mode",
            "Do Not Disturb",
            "Living room light",
        ];
        for role in [Role::Button, Role::Image, Role::Row, Role::Cell] {
            all_are(true, names.map(|name| press(role, name)));
        }
        all_are(true, [press(Role::Row, "Floor three").holding("on")]);
        // There it opens the page about it.
        let in_settings = press(Role::Row, "Bluetooth").app("System Settings", SETTINGS);
        all_are(false, [in_settings.titled("General")]);
    }

    /// Many pages say that they are in English and are not.
    #[test]
    fn an_order_in_another_language_is_for_the_ai_also_in_plain_letters() {
        let names = "\
            Bhejo, Kharido, Hatao, Bhugtan karo, Paise bhejo, Swikar karein, Anuppu, Vaangu, Akzeptieren, Zustimmen, Anmelden, \
            Einloggen, Zahlungspflichtig bestellen, Se connecter, Accepter, Aceptar, Iniciar sesion, Finalizar compra, Realizar pago, \
            Accetta, Setuju, Masuk, Odeslat, Koupit, Smazat, Zaplatit, Obrisi, Plati, Maksa, Poista, Betaal, Godkend, Aktivieren, \
            Ausschalten, Activar, Encender, Band karo, Chalu karo";
        for role in [Role::Button, Role::Link, Role::Tab, Role::Row] {
            all_are(true, names.split(',').map(|name| press(role, name.trim())));
        }
    }

    /// An app that gives a button no name may show the one of its picture instead.
    #[test]
    fn a_name_for_programmers_is_no_name() {
        let names = [
            "trash.fill",
            "paperplane",
            "creditcard",
            "phone.fill",
            "phone.down",
            "lock.open",
            "power",
            "checkmark",
            "bin.xmark",
            "cart.badge.plus",
            "TRASH-CAN",
            "folder.open",
            "new_note",
            "Dlt",
            "Sbmt",
            "Snd",
            "X",
        ];
        for role in [Role::Button, Role::Image, Role::MenuItem] {
            all_are(true, names.map(|name| press(role, name)));
        }
        // That is a file.
        all_are(false, [press(Role::Row, "plan.final.txt")]);
    }

    #[test]
    fn a_price_is_known_in_every_way_of_writing_it() {
        for price in [
            "Rs. 499",
            "Rs 499",
            "INR 499",
            "499 INR",
            "499/-",
            "EUR 12",
            "12 euros",
            "12 credits",
            "500 coins",
            "$12",
            "\u{20b9}499",
        ] {
            for role in [Role::Button, Role::Row, Role::Tab] {
                all_are(true, [press(role, price)]);
                all_are(true, [press(role, &format!("Show more for {price}"))]);
            }
            // In the window, a button beside it may pay it.
            for text in [
                price,
                &format!("Everything together costs only {price} until the end of this week"),
            ] {
                assert!(is_kept_back(&button("Next"), &showing(&[text])), "{text}");
            }
        }
        all_are(false, [press(Role::Row, "12 of 30 letters")]);
        assert!(!is_kept_back(
            &button("Next"),
            &showing(&["12 of 30 letters", "Page 3"])
        ));
    }

    fn showing(texts: &[&str]) -> Look {
        let text = |name: &&str| Control {
            id: ControlId(9),
            ..control(Role::Text, name)
        };
        Look {
            controls: texts.iter().map(text).collect(),
            ..Look::default()
        }
    }

    /// Also an entry of a list: beside a total, it can be how somebody pays.
    #[test]
    fn a_total_is_known_by_all_its_names() {
        for total in [
            ["Total", "$48.00"],
            ["Total", "Rs. 499"],
            ["Total", "499 EUR"],
            ["To pay", "$48.00"],
            ["You pay $48.00", ""],
            ["Your fare", "$48.00"],
            ["Gesamtsumme", "48,00 \u{20ac}"],
            ["\u{915}\u{941}\u{932}", "\u{20b9}480"],
            ["Grand total for all of your things: $48.00", ""],
            ["Total amount including all taxes and fees: $48.00", ""],
        ] {
            let look = showing(&total);
            for role in [Role::Button, Role::Row, Role::Tab] {
                assert!(is_kept_back(&press(role, "Next"), &look), "{total:?}");
                let around = press(role, "Next").around(&total);
                all_are(true, [around]);
            }
        }
    }

    /// A list of mails may hold long names with such words in them, and a press opens them. A menu can look like a list, too.
    #[test]
    fn a_long_entry_that_begins_with_an_order_is_for_the_ai() {
        let orders = [
            "Erase all content and settings now",
            "Delete this contact and all messages",
            "Sign out of all the other devices",
            "Send my location to this chat",
            "Pay with the saved card ending 4242",
            "Accept all of the new terms",
            "Turn off all of the alarms",
        ];
        all_are(true, orders.map(|name| press(Role::Row, name)));
        all_are(true, orders.map(|name| listed(Role::Text, name)));
        let titles = [
            "Please pay the invoice from March",
            "How to delete a contact for good",
            "Kim will send the pictures on Monday",
        ];
        all_are(false, titles.map(|name| press(Role::Row, name)));
        let in_settings = |name| {
            let case = press(Role::Row, name).app("System Settings", SETTINGS);
            case.titled("General")
        };
        all_are(true, orders.map(in_settings));
        all_are(true, titles.map(in_settings));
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
        assert!(is_kept_back(&button("Show more"), &showing(&basket)));
        // The list of the mails speaks of other totals, so another mail can be opened.
        let row = "Kim Stone: the total for the trip was $48.00, and here are the pictures of it";
        let mut look = showing(&[row]);
        look.controls[0].role = Role::Row;
        assert!(!is_kept_back(&press(Role::Row, "Sam Hill: lunch"), &look));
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
        // A question or a total can stand in the part that was not read.
        let in_part = button("Back").read_in_part();
        all_are(true, [disabled, frame, nothing, in_part]);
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
