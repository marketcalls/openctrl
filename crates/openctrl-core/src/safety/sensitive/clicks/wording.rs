//! What the person reads and hears. The title says what happens, the button has the verb, and the no belongs to the same verb.

use super::asked;
use crate::safety::Wording;
use crate::safety::case::*;
use crate::screen::Role;

const FILES: &str = "https://files.example.in/";

fn wording(case: &Case) -> Wording {
    asked(case).expect("it is asked").wording()
}

/// Whoever answers has to know what is deleted, and "yes, delete it" has to be a yes.
#[test]
fn the_sentence_of_the_dialog_stands_in_the_question() {
    for (language, text, yes, no) in [
        ("hi", "क्या आप यह फ़ाइल हटाना चाहते हैं?", "हाँ", "नहीं"),
        ("ta", "இந்தக் கோப்பை நீக்கவா?", "ஆம்", "இல்லை"),
        (
            "de",
            "Möchten Sie die Datei wirklich löschen?",
            "Ja",
            "Nein",
        ),
        ("fr", "Voulez-vous supprimer ce fichier ?", "Oui", "Non"),
        (
            "es",
            "¿Quieres eliminar este archivo?",
            "Aceptar",
            "Cancelar",
        ),
    ] {
        let case = button(yes).on(FILES).language(Some(language));
        let case = case.dialog(&[text, no, yes]);
        for case in [case.clone(), case.agent()] {
            let wording = wording(&case);
            assert_eq!(wording.title, "Delete this?", "{text}");
            assert_eq!(wording.yes, "Delete", "{text}");
            assert_eq!(wording.no, "Don\u{2019}t delete", "{text}");
            let about = &wording.about;
            assert!(about.contains(text), "{text}: {about}");
            let called = format!("\u{201c}{yes}\u{201d}");
            assert!(about.contains(&called), "{text}: {about}");
        }
    }
}

#[test]
fn a_button_that_nobody_can_read_has_the_verb_of_what_it_may_do() {
    let total = button("").on("https://shop.example.com/cart");
    let total = wording(&total.around(&["Your basket", "Total: $24.90"]));
    assert_eq!(total.title, "Pay $24.90 on shop.example.com?");
    assert_eq!(total.yes, "Pay");
    let chat = button("").app("Chat", "com.example.chat").titled("Mara");
    let chat = wording(&chat.fields(&[("Message", "See you at six")]));
    assert_eq!(chat.title, "Send this message to Mara?");
    assert_eq!(chat.yes, "Send");
    assert!(chat.about.contains("See you at six"), "{}", chat.about);
}

#[test]
fn a_price_in_another_language_is_paid() {
    for (language, name) in [
        ("hi", "₹499 का भुगतान करें"),
        ("ta", "₹499 செலுத்து"),
        ("hi", "₹499 चुकाएं"),
    ] {
        let case = button(name).on("https://www.example.in/pay");
        let wording = wording(&case.language(Some(language)));
        assert_eq!(wording.title, "Pay ₹499 on www.example.in?", "{name}");
        assert_eq!(wording.yes, "Pay", "{name}");
    }
}

#[test]
fn a_name_from_the_code_of_an_app_is_read_like_a_word() {
    let chat = |name: &str| {
        let case = button(name).app("Chat", "com.example.chat").titled("Mara");
        case.fields(&[("Message", "See you at six")])
    };
    for name in ["ic_send", "btn_send", "sendButton", "icon-send", "img_send"] {
        let wording = wording(&chat(name));
        assert_eq!(wording.title, "Send this message to Mara?", "{name}");
        assert_eq!(wording.yes, "Send", "{name}");
    }
    let delete = wording(&button("btn_delete"));
    assert_eq!(
        (delete.title.as_str(), delete.yes.as_str()),
        ("Delete?", "Delete")
    );
}

#[test]
fn the_sign_for_deleting_a_mail_says_which_mail() {
    let inbox = key("#", Role::Group, "Inbox").on("https://mail.example.com/inbox");
    let one = wording(&inbox.clone().selected(&["Lunch on Friday"]));
    assert_eq!(one.title, "Delete \u{201c}Lunch on Friday\u{201d}?");
    assert_eq!(one.yes, "Delete");
    let nobody_knows = wording(&inbox);
    assert_eq!(nobody_knows.title, "Delete what is selected?");
    assert_eq!(nobody_knows.no, "Don\u{2019}t delete");
}

#[test]
fn the_no_belongs_to_the_same_verb_as_the_yes() {
    let share = |name: &str| button(name).on("https://drive.example.com/");
    let chat = |name: &str| button(name).app("Chat", "com.example.chat");
    for (case, no) in [
        (share("Remove access"), "Don\u{2019}t remove"),
        (share("Remove"), "Don\u{2019}t remove"),
        (share("Subscribe"), "Don\u{2019}t subscribe"),
        (share("Sign up"), "Don\u{2019}t sign up"),
        (share("Erase all"), "Don\u{2019}t erase"),
        (share("Empty trash"), "Don\u{2019}t empty"),
        (share("Delete"), "Don\u{2019}t delete"),
        (share("Invite"), "Don\u{2019}t invite"),
        (share("Publish"), "Don\u{2019}t publish"),
        (share("Unlock Premium"), "Don\u{2019}t unlock"),
        (chat("Add participant"), "Don\u{2019}t add"),
        (chat("Exit group"), "Don\u{2019}t exit"),
        (chat("Block"), "Don\u{2019}t block"),
        (
            button("Open garage").app("Home", "com.apple.Home"),
            "Don\u{2019}t open",
        ),
    ] {
        let wording = wording(&case);
        assert_eq!(wording.no, no, "{}", wording.title);
    }
}

/// Ten names once more below themselves are twice as much to listen to.
#[test]
fn a_list_of_files_is_told_once() {
    let names: Vec<_> = (1..11).map(|it| format!("picture {it}.jpg")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let files = key("main backspace", Role::Row, names[0]);
    let files = files.app("Finder", "com.apple.finder").selected(&names);
    let wording = wording(&files.around(&names).means(&["File", "Move to Trash"]));
    assert!(wording.title.ends_with(": 10 items?"), "{}", wording.title);
    let times = wording.about.matches("picture 3.jpg").count();
    assert_eq!(times, 1, "{}", wording.about);
}

/// The dialog can be in English and its buttons in the language of the computer. "Press that?" says nothing about what is lost.
#[test]
fn a_dialog_in_english_says_what_a_button_in_another_language_does() {
    let gone = ["Delete all photos?", "This cannot be undone."];
    for name in [
        "Weiter",
        "\u{920}\u{940}\u{915}",
        "\u{3a9}\u{3bc}\u{3ad}\u{3b3}\u{3b1}",
    ] {
        let wording = wording(&button(name).dialog(&gone));
        assert_eq!(wording.title, "Delete this?", "{name}");
        assert_eq!(wording.yes, "Delete", "{name}");
        assert_eq!(wording.no, "Don\u{2019}t delete", "{name}");
        for text in [name, gone[0], "openctrl cannot read what this does"] {
            assert!(wording.about.contains(text), "{name}: {}", wording.about);
        }
    }
    // This one it can read, and the card does not say otherwise.
    let ok = wording(&button("OK").dialog(&gone));
    assert_eq!(ok.title, gone[0]);
    assert!(!ok.about.contains("cannot read"), "{}", ok.about);
}
