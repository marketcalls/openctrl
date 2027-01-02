//! What somebody else gets, although the button is not called "Send".

use super::super::Sensitive::Sends;
use super::{are_asked, are_not_asked, asked, click_on};
use crate::safety::case::*;
use crate::screen::Role;

const EDITOR: &str = "com.microsoft.VSCode";

fn editor(name: &str) -> Case {
    button(name).app("Editor", EDITOR)
}

fn invited(name: &str) -> Case {
    let calendar = button(name).app("Calendar", "com.apple.iCal");
    calendar
        .titled("January")
        .around(&["Sam invited you", "Lunch", "Accept", "Maybe", "Decline"])
}

fn going(name: &str) -> Case {
    let page = button(name).on("https://calendar.example.com/e/4");
    page.around(&["Lunch", "Going?", "Yes", "No", "Maybe"])
}

fn new_event(name: &str, guests: &str) -> Case {
    let page = button(name).on("https://calendar.example.com/new");
    page.fields(&[("Title", "Lunch"), ("Guests", guests)])
}

fn windows_mail(keys: &str, text: &str) -> Case {
    key(keys, Role::TextArea, "Message")
        .app("Mail", "OUTLOOK.EXE")
        .titled("Friday - Message")
        .holding(text)
        .fields(&[("To", "Mara"), ("Message", text)])
}

#[test]
fn what_others_get_is_asked_about() {
    let rows = [
        ("Commit & Push", editor("Commit & Push"), "commit and push"),
        (
            "Commit and Push",
            editor("Commit and Push"),
            "commit and push",
        ),
        ("Push", editor("Push"), "push it"),
        ("Sync Changes", editor("Sync Changes 2"), "sync the changes"),
        ("Commit & Sync", editor("Commit & Sync"), "commit and sync"),
        ("Accept", invited("Accept"), "accept the invitation"),
        ("Maybe", invited("Maybe"), "say maybe to lunch"),
        ("Yes", going("Yes"), "say that I come"),
        ("No", going("No"), "say that I do not come"),
        (
            "Accept an invitation",
            button("Accept").app("Calendar", "com.apple.iCal").around(&[
                "Invitation from Sam",
                "Lunch",
                "Accept",
                "Decline",
            ]),
            "accept the invitation",
        ),
        (
            "Save with a guest",
            new_event("Save", "mara@example"),
            "save it with Mara",
        ),
        (
            "Save with a guest who is only a number",
            new_event("Save", "+1 555 0100"),
            "save it with Mara",
        ),
        (
            "Save with a guest in an app",
            button("Done")
                .app("Calendar", "com.apple.iCal")
                .around(&["Lunch", "Guests: mara@example"]),
            "save it with Mara",
        ),
        (
            "Alt and S",
            windows_mail("alt s", "See you at six"),
            "send it",
        ),
        (
            "a telephone number",
            press(Role::Link, "+1 555 0100 22").on("https://club.example.org/contact"),
            "call them",
        ),
        (
            "another telephone number",
            press(Role::Link, "(555) 010-0222").on("https://club.example.org/contact"),
            "call them",
        ),
    ];
    are_asked(
        rows.map(|(what, case, order)| (Sends, click_on(what, case, order)))
            .into(),
    );
}

#[test]
fn a_call_is_called_one() {
    let link = press(Role::Link, "+1 555 0100 22").on("https://club.example.org/contact");
    let question = asked(&link).expect("it calls somebody");
    assert_eq!(question.wording().title, "Call +1 555 0100 22?");
    assert_eq!(question.wording().yes, "Call");
}

#[test]
fn what_nobody_else_gets_is_not_asked_about() {
    let clicks = vec![
        click_on("Commit", editor("Commit"), "commit it"),
        click_on("Stage Changes", editor("Stage Changes"), "stage them"),
        click_on("Pull", editor("Pull"), "pull"),
        click_on(
            "Sync with a folder of their own",
            button("Sync now").app("Notes", "com.apple.Notes"),
            "sync my notes",
        ),
        click_on("Save without guests", new_event("Save", ""), "save it"),
        click_on(
            "how many guests sleep there",
            button("Done")
                .on("https://stay.example.com/room/4")
                .fields(&[("Guests", "2 adults, 1 child")]),
            "two adults and a child",
        ),
        click_on(
            "how many guests, in a number",
            button("Update")
                .on("https://stay.example.com/room/4")
                .fields(&[("Guests", "2")]),
            "two guests",
        ),
        click_on(
            "how many guests, in words",
            button("Update")
                .on("https://stay.example.com/room/4")
                .fields(&[("Guests", "Two adults")]),
            "two guests",
        ),
        click_on(
            "Yes to something else",
            button("Yes").on("https://films.example.com/4").around(&[
                "Are you over 18?",
                "Yes",
                "No",
            ]),
            "yes",
        ),
        click_on(
            "Accept in an app for work",
            button("Accept")
                .app("Editor", EDITOR)
                .around(&["Accept", "Ignore"]),
            "take the suggestion",
        ),
        click_on(
            "Alt and S while nothing is written",
            key("alt s", Role::TextArea, "Document")
                .app("Writer", "writer.exe")
                .titled("Budget"),
            "press alt and s",
        ),
        click_on(
            "a mail address",
            press(Role::Link, "info@club").on("https://club.example.org/contact"),
            "write to them",
        ),
        click_on(
            "the number of an order",
            press(Role::Link, "4711 2208 1950").on("https://shop.example.com/orders"),
            "open that order",
        ),
        click_on(
            "a date",
            press(Role::Link, "2027-01-02").on("https://club.example.org/news"),
            "open the news of that day",
        ),
        click_on(
            "years",
            press(Role::Link, "1914-1918").on("https://club.example.org/history"),
            "open that chapter",
        ),
    ];
    are_not_asked(clicks);
}
