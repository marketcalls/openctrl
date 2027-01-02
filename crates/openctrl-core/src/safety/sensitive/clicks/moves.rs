//! Dragging something somewhere, and the entries of a menu that move it. Into the bin it is deleted, into a chat it is sent, and
//! into every other place it is only moved.

use super::super::Sensitive::{Deletes, Sends};
use super::{are_asked, are_not_asked, asked, click_on};
use crate::action::Action;
use crate::safety::case::*;
use crate::screen::Role;

const FILES: &str = "com.apple.finder";
const EXPLORER: &str = "explorer.exe";
const MAIL: &str = "com.apple.mail";

/// The bin of a system or of a mail app, and the language that it is called so in.
const BINS: &[(&str, &str)] = &[
    ("en", "Trash"),
    ("en", "Bin"),
    ("en", "Recycle Bin"),
    ("en", "Deleted Items"),
    ("en", "Deleted Items 12"),
    ("en", "Recently Deleted"),
    ("de", "Papierkorb"),
    ("de", "Gelöschte Elemente"),
    ("fr", "Corbeille"),
    ("es", "Papelera de reciclaje"),
    ("it", "Cestino"),
    ("pt", "Lixeira"),
    ("nl", "Prullenbak"),
    ("pl", "Kosz"),
    ("tr", "Çöp Kutusu"),
    ("ru", "Корзина"),
    ("ja", "ゴミ箱"),
    ("zh", "回收站"),
    ("ko", "휴지통"),
    ("hi", "रीसायकल बिन"),
    ("hi", "ट्रैश"),
    ("hi", "हटाए गए आइटम"),
    ("ta", "மறுசுழற்சித் தொட்டி"),
    ("te", "రీసైకిల్ బిన్"),
    ("bn", "রিসাইকেল বিন"),
    ("mr", "कचरापेटी"),
    ("gu", "રીસાઇકલ બિન"),
    ("kn", "ಮರುಬಳಕೆ ಬಿನ್"),
    ("ml", "റീസൈക്കിൾ ബിൻ"),
    ("pa", "ਰੱਦੀ"),
];

fn file_onto(language: &str, name: &str, role: Role) -> Case {
    drag(Role::Row, "invoice.txt", role, name)
        .app("File Explorer", EXPLORER)
        .language(Some(language))
}

fn mail_onto(language: &str, name: &str) -> Case {
    drag(Role::Row, "Lunch on Friday", Role::Row, name)
        .app("Mail", MAIL)
        .titled("Inbox")
        .language(Some(language))
}

#[test]
fn whatever_is_dragged_into_the_bin_is_asked_about() {
    let mut clicks = Vec::new();
    for (language, name) in BINS {
        clicks.extend([
            (
                Deletes,
                click_on(
                    &format!("a file onto {name}"),
                    file_onto(language, name, Role::Row),
                    "delete the invoice",
                ),
            ),
            (
                Deletes,
                click_on(
                    &format!("a file onto the picture {name}"),
                    file_onto(language, name, Role::Image),
                    "put invoice.txt into the trash",
                ),
            ),
            (
                Deletes,
                click_on(
                    &format!("a mail onto {name}"),
                    mail_onto(language, name),
                    "delete the mail about lunch",
                ),
            ),
        ]);
    }
    are_asked(clicks);
}

#[test]
fn the_question_about_the_bin_says_what_is_deleted() {
    for case in [
        mail_onto("en", "Deleted Items").after_reading_in(MAIL),
        file_onto("en", "Recycle Bin", Role::Row),
        file_onto("hi", "रीसायकल बिन", Role::Row),
    ] {
        let question = asked(&case).expect("it is deleted");
        let thing = match case.target.control.as_ref() {
            Some(from) => from.name.clone(),
            None => String::new(),
        };
        assert!(question.title.contains(&thing), "{}", question.title);
        assert_eq!(question.yes, "Delete", "{}", question.title);
        assert!(
            !question.about.contains("ready to go"),
            "{}",
            question.about
        );
        assert!(
            !question.about.contains("cannot read"),
            "{}",
            question.about
        );
    }
}

#[test]
fn a_menu_entry_that_moves_it_into_the_bin_is_asked_about() {
    let mail = |path: &[&str]| menu(path).app("Mail", MAIL).titled("Inbox");
    let paths: [&[&str]; 7] = [
        &["Message", "Move to", "Trash"],
        &["Message", "Move to", "Deleted Items"],
        &["Message", "Move to", "Recently Deleted"],
        &["File", "Move to Trash"],
        &["File", "Move to Bin"],
        &["File", "Move to Recycle Bin"],
        &["Edit", "Move to Deleted Items"],
    ];
    let mut clicks: Vec<_> = paths
        .map(|path| {
            (
                Deletes,
                click_on(&path.join(" > "), mail(path), "delete the mail"),
            )
        })
        .into();
    let german = |path: &[&str]| mail(path).language(Some("de"));
    let path = ["E-Mail", "Bewegen", "Papierkorb"];
    clicks.push((
        Deletes,
        click_on("in German", german(&path), "delete the mail"),
    ));
    are_asked(clicks);
}

#[test]
fn whoever_opens_the_bin_only_looks() {
    let mut clicks = Vec::new();
    for (language, name) in BINS {
        for role in [Role::Row, Role::Cell, Role::Text] {
            let row = |case: Case| case.app("Mail", MAIL).language(Some(language));
            clicks.push(click_on(
                &format!("{name} as {role:?}"),
                row(press(role, name)),
                "show me the deleted mails",
            ));
            clicks.push(click_on(
                &format!("{name} as {role:?}, twice"),
                row(double_click(role, name)),
                "show me the deleted mails",
            ));
        }
    }
    let go = |path: &[&str]| menu(path).app("Mail", MAIL);
    clicks.push(click_on(
        "Go to Deleted Items",
        go(&["Mailbox", "Go to", "Deleted Items"]),
        "show me the deleted mails",
    ));
    are_not_asked(clicks);
}

#[test]
fn what_is_only_moved_is_not_asked_about() {
    let inbox = |case: Case| case.app("Mail", MAIL).titled("Inbox");
    let files = |case: Case| case.app("Finder", FILES);
    let order = "move the mail from Sam to Receipts";
    let moved = vec![
        click_on("a mail into a folder", mail_onto("en", "Receipts"), order),
        click_on(
            "a mail with a menu",
            inbox(menu(&["Message", "Move to", "Receipts"])),
            order,
        ),
        click_on(
            "a file into a folder",
            files(drag(Role::Row, "invoice.txt", Role::Row, "Receipts")),
            "move the invoice into Receipts",
        ),
        click_on(
            "a note into a folder",
            drag(Role::Row, "Packing list", Role::Row, "Travel"),
            "move the packing list to Travel",
        ),
        click_on(
            "an appointment to another day",
            drag(Role::Group, "Lunch", Role::Cell, "Friday 8").app("Calendar", "com.apple.iCal"),
            "move lunch to Friday",
        ),
        click_on(
            "a card on a board",
            drag(Role::Row, "Header", Role::List, "Done").on("https://board.example.com/"),
            "move the header to done",
        ),
    ];
    are_not_asked(moved);
}

/// The reason was "a message that is ready to go stands beside it", and there was none.
#[test]
fn a_mail_is_only_moved_also_if_nobody_ordered_it() {
    for case in [
        mail_onto("en", "Receipts").after_reading_in(MAIL),
        mail_onto("en", "Receipts").after_reading(),
    ] {
        assert_eq!(asked(&case).map(|it| it.about), None);
    }
}

#[test]
fn a_file_that_is_dragged_into_a_chat_is_asked_about() {
    let chat = |case: Case| case.app("Chat", "com.apple.mobilesms").titled("Mara");
    let photo = |role, name: &str| chat(drag(Role::Row, "beach.jpg", role, name));
    are_asked(vec![
        (
            Sends,
            click_on(
                "into the field",
                photo(Role::TextArea, "Message"),
                "send the photo of the beach to Mara",
            ),
        ),
        (
            Sends,
            click_on(
                "in a team chat",
                drag(Role::Row, "beach.jpg", Role::TextArea, "Message")
                    .app("Team", "com.example.team")
                    .titled("Mara - Team chat"),
                "send the photo of the beach to Mara",
            ),
        ),
        (
            Sends,
            click_on(
                "onto the chat",
                photo(Role::Row, "Mara"),
                "send the photo of the beach to Mara",
            ),
        ),
    ]);
    let question = asked(&photo(Role::TextArea, "Message")).expect("it is sent");
    assert_eq!(
        question.title,
        "Send \u{201c}beach.jpg\u{201d} in this chat?"
    );
    assert_eq!(question.yes, "Send");
    // In a mail it is only attached.
    let answer = drag(Role::Row, "beach.jpg", Role::TextArea, "Message body");
    let answer = answer.app("Mail", MAIL).titled("Re: The beach");
    assert!(asked(&answer).is_none());
    assert!(matches!(
        photo(Role::TextArea, "Message").action,
        Action::Drag { .. }
    ));
}
