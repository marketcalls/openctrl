//! What openctrl does instead of pressing the keys that usually stand for it.

use super::asks::{ASKS, asks_about_it, asks_first, in_dialog};
use super::keys::{Stroke, Wanted};
use super::{How, Numbered, Touched, in_order, is_writing, names};
use crate::action::{Action, Direction, Keys};
use crate::local;
use crate::safety::Told;
use crate::safety::typing::is_for_documents;
use crate::screen::{Control, Look, Role};
use crate::spoken::plain_words;
use crate::task::{Hands, Outcome, System};
use std::time::Duration;

/// As far as one step may scroll.
const FAR: f32 = 50.0;
/// Some pages load more and more, and never end.
const MOST: u32 = 5;
/// At most this long for a page to come to rest.
const AT_REST: Duration = Duration::from_secs(1);

/// Nothing if the keys are right here.
pub(super) fn of_keys(
    stroke: &Stroke,
    look: &Look,
    told: &Told,
    hands: &mut Hands,
) -> Option<Touched> {
    let Stroke::Wanted(wanted) = stroke else {
        return None;
    };
    // There the keys only move the caret.
    let in_a_text = || is_writing(look).then_some(Touched::Nothing);
    match wanted {
        Wanted::Top if !is_in_document(look) => Some(to_the_end(Direction::Up, look, told, hands)),
        Wanted::Bottom if !is_in_document(look) => {
            Some(to_the_end(Direction::Down, look, told, hands))
        }
        // The keys for it would leave a form with several pages, and all that is filled in there.
        Wanted::PreviousPage => {
            let pressed = by_name(&["previous page", "previous", "prev"], look, told, hands);
            pressed.or_else(|| has_pages(look).then_some(Touched::Nothing))
        }
        // How else a page turns here, only the AI can find out.
        Wanted::NextPage => {
            let is_browser = look.window.as_ref().is_some_and(|it| it.address.is_some());
            let names = is_browser.then_some(&["next page", "next"]);
            let pressed = names.and_then(|names| by_name(names, look, told, hands));
            Some(pressed.unwrap_or(Touched::Nothing))
        }
        Wanted::NextSlide => by_name(&["next slide"], look, told, hands).or_else(in_a_text),
        Wanted::PreviousSlide => by_name(&["previous slide"], look, told, hands).or_else(in_a_text),
        Wanted::NextPhoto => {
            let names = ["next photo", "next picture", "next image"];
            by_name(&names, look, told, hands).or_else(in_a_text)
        }
        Wanted::PreviousPhoto => {
            let names = ["previous photo", "previous picture", "previous image"];
            by_name(&names, look, told, hands).or_else(in_a_text)
        }
        // Which key does it differs from player to player. Without the button, or with two of them, the AI looks for the way.
        Wanted::FullScreenVideo => match by_name(&FULL_SCREEN, look, told, hands) {
            None | Some(Touched::Which(_)) => Some(Touched::Nothing),
            pressed => pressed,
        },
        Wanted::NewLine | Wanted::NewParagraph => only_one_line(look),
        Wanted::AddressField if look.front.id == "explorer.exe" => {
            Some(Touched::Over(Outcome::Said(NOT_INTO_A_FOLDER.into())))
        }
        Wanted::Find if look.front.id == "outlook.exe" => {
            Some(Touched::Over(Outcome::Said(FORWARDS.into())))
        }
        Wanted::CloseWindow => {
            let button = buttons(look).find(|it| it.name == "Close window")?;
            Some(by_its_button(button, *wanted, look, told, hands))
        }
        Wanted::Save => {
            let button = only_button(&SAVE, look)?;
            Some(by_its_button(button, *wanted, look, told, hands))
        }
        Wanted::Print => {
            let Some(button) = only_button(&PRINT, look) else {
                // The keys would do nothing in it, however often they are pressed.
                return in_dialog(look).then(|| Touched::Over(Outcome::Said(ASKS.into())));
            };
            let pressed = local::step(&Action::Press(button.id), look, told, hands);
            Some(Touched::Over(match pressed {
                Err(end) => end,
                // The small window that shows how far it is asks nothing.
                Ok(_) if asks_about_it(look, hands) => Outcome::Said(ASKS.into()),
                Ok(_) => Outcome::Done("Printing".into()),
            }))
        }
        _ => None,
    }
}

/// What the button of a player is called that makes the video as large as the screen. Many name its key as well. The one that
/// leads back is called otherwise, such as "Exit full screen".
const FULL_SCREEN: [&str; 10] = [
    "full screen",
    "fullscreen",
    "full screen f",
    "fullscreen f",
    "full screen mode",
    "enter full screen",
    "enter fullscreen",
    "enter full screen f",
    "enter fullscreen f",
    "go full screen",
];

/// Whatever is typed there can also start a program.
const NOT_INTO_A_FOLDER: &str = "I do not type there.\nSay \u{201c}click Downloads\u{201d} for a folder in the list on the left, or \
                                 \u{201c}double click\u{201d} and the name of a folder.";

const FORWARDS: &str = "The keys for that forward the mail here.\nSay \u{201c}click search\u{201d} to look through all mails.";

/// Presses the button or link of a page that is called so and nothing else. Nothing if there is none.
fn by_name(names: &[&str], look: &Look, told: &Told, hands: &mut Hands) -> Option<Touched> {
    let is_one = |it: &&Control| {
        // Many have an arrow beside the word.
        let name = it.name.to_lowercase();
        let words = name.split(|c: char| !c.is_alphanumeric());
        let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
        let is_called_so = names.contains(&words.join(" ").as_str());
        matches!(it.role, Role::Button | Role::Link) && it.enabled && is_called_so
    };
    let found: Vec<_> = look.controls.iter().filter(is_one).collect();
    match found[..] {
        [] => None,
        [button] => {
            let pressed = local::step(&Action::Press(button.id), look, told, hands);
            let done = |_| Outcome::Done(How::Press.done(button));
            Some(Touched::Over(pressed.map_or_else(|end| end, done)))
        }
        _ => Some(Touched::Which(Numbered::Controls(in_order(found)))),
    }
}

/// Of its own, such as a document or a form: "Next page", "Page 3 of 7", "3 / 7".
fn has_pages(look: &Look) -> bool {
    let is_number = |word: &str| !word.is_empty() && word.bytes().all(|it| it.is_ascii_digit());
    let counts = |control: &Control| {
        let name = control.name.replace('/', " of ").to_lowercase();
        let words: Vec<_> = name.split_whitespace().collect();
        match words[..] {
            ["next", "page"] => true,
            ["page", at, "of", all] | [at, "of", all] => is_number(at) && is_number(all),
            _ => false,
        }
    };
    let address = look.window.as_ref().and_then(|it| it.address.as_ref());
    let is_paper = address.and_then(|it| it.as_ref().ok()).is_some_and(|it| {
        let page = it.split(['?', '#']).next().unwrap_or_default();
        page.to_lowercase().ends_with(".pdf")
    });
    is_paper || look.controls.iter().any(counts)
}

fn focused(look: &Look) -> Option<&Control> {
    look.controls.iter().find(|it| it.focused)
}

/// Whether the caret is in a text that fills most of the window. A field for a message has several lines, too.
fn is_in_document(look: &Look) -> bool {
    let size = |place: crate::screen::Place| place.width * place.height;
    let window = look.window.as_ref().map(|it| size(it.place));
    let text = focused(look).filter(|it| it.role == Role::TextArea);
    let sizes = text.map(|it| size(it.place)).zip(window);
    sizes.is_some_and(|(text, window)| text * 2.0 > window)
}

/// Scrolls until nothing moves any more. In a list of files the keys for it open what is selected, and in a field they only move
/// the caret.
fn to_the_end(direction: Direction, look: &Look, told: &Told, hands: &mut Hands) -> Touched {
    let action = Action::Scroll {
        control: None,
        direction,
        pages: FAR,
    };
    let is_up = direction == Direction::Up;
    let shown = |look: &Look| -> Vec<_> {
        let window = look.window.as_ref().map(|it| it.id);
        let controls = look.controls.iter();
        controls
            .map(|it| (window, it.role, it.name.clone(), it.place))
            .collect()
    };
    let mut before = look.clone();
    let mut was_gone = false;
    for _ in 0..MOST {
        let done = local::step(&action, &before, told, hands);
        let gone = !was_gone && local::may_work_in_a_moment(&done);
        if let (Err(end), false) = (done, gone) {
            return Touched::Over(end);
        }
        hands.desktop.settle(AT_REST);
        let now = match hands.desktop.look_at_front(false) {
            Ok(now) => now,
            Err(trouble) => return Touched::Over(local::stuck(trouble)),
        };
        if !gone && shown(&now) == shown(&before) {
            let done = if is_up {
                "This is the top"
            } else {
                "This is the end"
            };
            return Touched::Over(Outcome::Done(done.into()));
        }
        (before, was_gone) = (now, gone);
    }
    let done = if is_up {
        "Scrolled up"
    } else {
        "Scrolled down"
    };
    Touched::Over(Outcome::Done(done.into()))
}

/// Elsewhere the same keys send what is written, or press a button.
fn only_one_line(look: &Look) -> Option<Touched> {
    let why = match focused(look).map(|it| it.role) {
        Some(Role::TextArea) => return None,
        Some(Role::TextField | Role::PasswordField) => ONLY_ONE_LINE.into(),
        _ => format!("The caret is in no text.\n{INTO_A_FIELD}"),
    };
    Some(Touched::Over(Outcome::Said(why)))
}

/// How somebody without a mouse gets the caret there.
pub const INTO_A_FIELD: &str =
    "Say \u{201c}click\u{201d} and the name of the field first, or \u{201c}show numbers\u{201d}.";

pub(super) const ONLY_ONE_LINE: &str = "This field has only one line.";

/// The keys for it in this place. Return alone can send, but in a document Shift and Return would only break the line inside of a
/// paragraph, or of a point of a list.
pub(super) fn keys_in(
    control: &Control,
    look: &Look,
    stroke: &Stroke,
    system: Option<System>,
) -> Option<Keys> {
    let mut keys = stroke.keys(system)?;
    if stroke.begins_a_line() && is_document(control, look) {
        keys.shift = false;
    }
    Some(keys)
}

/// The rules let Return pass in these apps. So this has to leave out what can be a chat or a comment beside the document, and a
/// dialog, where Return presses a button.
fn is_document(control: &Control, look: &Look) -> bool {
    const CAN_SEND: [&str; 11] = [
        "message", "messages", "comment", "comments", "reply", "replies", "chat", "search", "find",
        "send", "ask",
    ];
    let name = plain_words(&control.name);
    let can_send = name.iter().any(|word| CAN_SEND.contains(&word.as_str()));
    let is_dialog = look.window.as_ref().is_none_or(|window| window.dialog);
    is_for_documents(&look.front.id) && !can_send && !is_dialog
}

fn buttons(look: &Look) -> impl Iterator<Item = &Control> {
    let is_button = |it: &&Control| it.role == Role::Button && it.enabled;
    look.controls.iter().filter(is_button)
}

/// The button that does it, in the languages of many people.
const PRINT: [&str; 26] = [
    "print",
    "drucken",
    "imprimer",
    "imprimir",
    "stampa",
    "afdrukken",
    "skriv ut",
    "udskriv",
    "tulosta",
    "drukuj",
    "tisk",
    "vytisknout",
    "nyomtatás",
    "yazdır",
    "cetak",
    "печать",
    "друк",
    "طباعة",
    "प्रिंट करें",
    "प्रिंट",
    "அச்சிடு",
    "印刷",
    "プリント",
    "打印",
    "列印",
    "프린트",
];
const SAVE: [&str; 26] = [
    "save",
    "sichern",
    "speichern",
    "enregistrer",
    "guardar",
    "salva",
    "salvar",
    "opslaan",
    "bewaar",
    "spara",
    "lagre",
    "gem",
    "tallenna",
    "zapisz",
    "uložit",
    "mentés",
    "kaydet",
    "simpan",
    "сохранить",
    "зберегти",
    "حفظ",
    "सेव करें",
    "सहेजें",
    "சேமி",
    "保存",
    "저장",
];

/// A window that asks where to save something, or how to print it, does not know the keys for it. Nothing if it could be more
/// than one.
fn only_button<'a>(called: &[&str], look: &'a Look) -> Option<&'a Control> {
    let is_one = |it: &&Control| called.iter().any(|name| names::is_whole(name, it));
    let mut found = buttons(look).filter(is_one);
    let only = found.next().filter(|_| found.next().is_none());
    only.filter(|_| in_dialog(look))
}

/// The button in the corner of a window closes all of it. In many apps the keys close only a tab.
fn by_its_button(
    button: &Control,
    wanted: Wanted,
    look: &Look,
    told: &Told,
    hands: &mut Hands,
) -> Touched {
    let pressed = local::step(&Action::Press(button.id), look, told, hands);
    Touched::Over(match pressed {
        Err(end) => end,
        Ok(_) if asks_first(look, hands) => Outcome::Said(ASKS.into()),
        Ok(_) => Outcome::Done(wanted.done().into()),
    })
}
