//! Names that sound like an order and only open, choose or keep something.

use super::super::Sensitive::{Deletes, Pays, Sends};
use super::{Click, are_asked, are_not_asked, asked, click_on};
use crate::safety::case::*;
use crate::screen::Role;

const FILES: &str = "com.apple.finder";

fn feed(name: &str) -> Case {
    button(name).on("https://social.example.com/home")
}

fn slides(name: &str) -> Case {
    let page = button(name).on("https://docs.example.com/p/1");
    page.titled("Quarter - Slides")
}

fn shared(name: &str) -> Case {
    let page = button(name).on("https://drive.example.com/");
    page.dialog(&["Share \u{201c}Budget\u{201d}", "People with access", "Done"])
}

fn trains(name: &str) -> Case {
    let page = button(name).on("https://rail.example.com/search");
    page.around(&["Trains to the coast", "10:04", "11:04"])
}

/// A list shows what somebody called it. Whoever clicks there opens or plays it.
#[test]
fn what_stands_in_a_list_is_only_opened() {
    let rows = [
        (
            "Clear Water Club",
            "com.example.chat",
            "open the chat of the club",
        ),
        ("Erase You", "com.apple.Music", "play erase you"),
        ("Delete Forever", "com.apple.Music", "play delete forever"),
        (
            "Delete your account",
            "com.apple.mail",
            "open the mail about the account",
        ),
        ("Remove snow", "com.apple.reminders", "open remove snow"),
        (
            "Delete logs weekly",
            "com.apple.reminders",
            "open the reminder about logs",
        ),
        (
            "Clear the table",
            "com.apple.reminders",
            "open that reminder",
        ),
        (
            "Uninstall the old heater",
            "com.apple.reminders",
            "open that reminder",
        ),
    ];
    let mut clicks = Vec::new();
    for (name, app, order) in rows {
        for role in [Role::Row, Role::Cell, Role::Text] {
            let what = format!("{name} as {role:?}");
            clicks.push(click_on(&what, press(role, name).app("List", app), order));
            let twice = double_click(role, name).app("List", app);
            clicks.push(click_on(&format!("{what}, twice"), twice, order));
        }
    }
    are_not_asked(clicks);
}

/// The menus and dialogs of some apps are made of rows, too.
#[test]
fn a_row_of_a_menu_or_of_a_dialog_still_does_what_it_says() {
    let choice = |name: &str| {
        let app = press(Role::Row, name).app("Chat", "com.example.chat");
        app.dialog(&["Options", "Mute", name, "Cancel"])
    };
    let in_a_menu = press(Role::MenuItem, "Delete chat").app("Chat", "com.example.chat");
    let alone = press(Role::Row, "Delete").app("Chat", "com.example.chat");
    are_asked(vec![
        (
            Deletes,
            click_on(
                "a row of a dialog",
                choice("Delete chat"),
                "delete the chat",
            ),
        ),
        (
            Deletes,
            click_on("an entry of a menu", in_a_menu, "delete the chat"),
        ),
        (
            Deletes,
            click_on("a row with nothing else", alone, "delete it"),
        ),
    ]);
}

#[test]
fn what_only_opens_or_keeps_something_is_not_asked_about() {
    let share = |path: &[&str]| menu(path).app("Finder", FILES).selected(&["old.txt"]);
    let clicks: Vec<Click> = vec![
        click_on("Save post", feed("Save post"), "save it"),
        click_on("Start a post", feed("Start a post"), "write a post"),
        click_on("Create a post", feed("Create a post"), "write a post"),
        click_on("Present", slides("Present"), "present it"),
        click_on(
            "Present in a menu",
            menu(&["View", "Present"]).on("https://docs.example.com/p/1"),
            "present it",
        ),
        click_on("Start slideshow", slides("Start slideshow"), "present it"),
        click_on(
            "Share\u{2026}",
            share(&["File", "Share\u{2026}"]),
            "share the old file",
        ),
        click_on("Done without anybody new", shared("Done"), "done"),
        click_on(
            "a button that opens the dialog",
            button("Share \u{201c}Budget\u{201d}").on("https://drive.example.com/"),
            "share the budget",
        ),
        click_on(
            "a tip",
            press(Role::RadioButton, "$3.00")
                .on("https://food.example.com/tip")
                .around(&["Tip your courier", "$2.00", "$3.00"]),
            "three dollars tip",
        ),
    ];
    are_not_asked(clicks);
}

/// It only chooses one of them, and the last page comes later. In YOLO mode a price still needs an order.
#[test]
fn a_fare_is_not_asked_about() {
    for name in ["$31.00", "Standard ticket $31.00"] {
        for case in [
            trains(name),
            trains(name).said("the one for 31 dollars"),
            trains(name).agent(),
        ] {
            assert_eq!(asked(&case).map(|it| it.title), None, "{name}");
        }
    }
    let by_address = button("$31.00").on("https://rail.example.com/fares");
    assert!(asked(&by_address.around(&["08:15", "$31.00"])).is_none());
}

/// Each of them stands right beside one that asks.
#[test]
fn the_ones_that_do_it_are_still_asked_about() {
    let meeting = button("Present now").app("Meeting", "com.example.meeting");
    let meeting = meeting.around(&["Mara", "Sam", "Leave call"]);
    let with_mara = shared("Done").fields(&[("Add people", "Mara")]);
    let shop = button("$31.00").on("https://rail.example.com/pay");
    let shop = shop.around(&["Total $31.00", "Card ending 4410"]);
    are_asked(vec![
        (Sends, click_on("Post", feed("Post"), "post it")),
        (
            Sends,
            click_on("Publish post", feed("Publish post"), "publish the post"),
        ),
        (Sends, click_on("Present now", meeting, "present now")),
        (
            Sends,
            click_on("Done with Mara", with_mara, "share it with Mara"),
        ),
        (
            Sends,
            click_on(
                "Share as the last step",
                button("Share")
                    .on("https://drive.example.com/")
                    .dialog(&["Share \u{201c}Budget\u{201d}", "Share"])
                    .fields(&[("Add people", "Mara")]),
                "share it with Mara",
            ),
        ),
        (Pays, click_on("a price on the last page", shop, "pay it")),
        (
            Pays,
            click_on(
                "a price in a store for apps",
                button("$4.99").app("Store", "com.example.store"),
                "buy it",
            ),
        ),
        (
            Pays,
            click_on(
                "Buy with a price",
                button("Buy $31.00").on("https://rail.example.com/search"),
                "buy it",
            ),
        ),
    ]);
    let question = asked(&feed("Post")).expect("it is posted");
    assert_eq!(question.sensitive(), Some(Sends));
}
