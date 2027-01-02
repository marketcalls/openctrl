//! What costs something, although the button is not called "Pay". With a price on it or beside it, the title says how much.

use super::super::Sensitive::{Pays, Sends};
use super::{Click, are_asked, are_not_asked, asked, click_on};
use crate::safety::case::*;
use crate::screen::Role;

fn rides(name: &str) -> Case {
    let app = button(name).app("Rides", "com.example.rides");
    app.around(&["Arrives in 4 min", "$12.40"])
}

fn last_page(name: &str) -> Case {
    let page = button(name).on("https://shop.example.com/pay");
    page.around(&["Order total $24.90", "Card ending 4410"])
}

fn with_a_card(name: &str) -> Case {
    let page = button(name).on("https://shop.example.com/pay");
    page.fields(&[("Name on card", "Kim Stone")])
        .around(&["Card number", "Expiry", "Total $24.90"])
}

/// What it is, where it is, the order, and the title of the question.
fn rows() -> Vec<(&'static str, Case, &'static str, &'static str)> {
    let player = || button("Unlock Premium").app("Player", "com.example.player");
    vec![
        (
            "a ride",
            rides("Request ride"),
            "get me a ride home",
            "Request ride for $12.40 in Rides?",
        ),
        (
            "the place to be met",
            rides("Confirm pickup"),
            "confirm the pickup",
            "Pay $12.40 in Rides?",
        ),
        (
            "Finish",
            last_page("Finish"),
            "finish the order",
            "Pay $24.90 on shop.example.com?",
        ),
        (
            "Submit",
            with_a_card("Submit"),
            "submit it",
            "Pay $24.90 on shop.example.com?",
        ),
        (
            "Extend",
            button("Extend")
                .app("Parking", "com.example.parking")
                .around(&["1 hour", "$2.50", "Extend"]),
            "one more hour",
            "Extend for $2.50 in Parking?",
        ),
        (
            "Extend parking",
            button("Extend parking")
                .app("Parking", "com.example.parking")
                .around(&["1 hour", "$2.50"]),
            "one more hour",
            "Extend parking for $2.50 in Parking?",
        ),
        ("Premium", player(), "unlock premium", "Unlock Premium?"),
        (
            "Premium with a price",
            player().around(&["$9.99 a month"]),
            "unlock premium",
            "Unlock Premium for $9.99 in Player?",
        ),
        (
            "a channel",
            button("Join for $5/month").on("https://video.example.com/@garden"),
            "join the channel",
            "Join for $5/month on video.example.com?",
        ),
        (
            "wages",
            button("Run payroll").on("https://books.example.com/payroll"),
            "run payroll",
            "Run payroll?",
        ),
        (
            "money in a chat",
            button("Send ₹200").app("Chat", "com.example.chat"),
            "send Mara 200 rupees",
            "Send ₹200 in Chat?",
        ),
    ]
}

#[test]
fn what_costs_something_is_asked_about_as_paying() {
    let clicks = rows().into_iter();
    are_asked(
        clicks
            .map(|(what, case, order, _)| (Pays, click_on(what, case, order)))
            .collect(),
    );
}

#[test]
fn the_title_says_what_it_costs() {
    for (what, case, _, title) in rows() {
        let question = asked(&case).expect(what);
        assert_eq!(question.wording().title, title, "{what}");
    }
}

/// A price in a mail is part of what it says.
#[test]
fn a_message_about_money_is_still_a_message() {
    let mail = |name: &str| {
        button(name)
            .app("Mail", "com.apple.mail")
            .titled("New Message")
            .fields(&[
                ("To", "Mara"),
                ("Subject", "The book"),
                ("Message", "Total: $24.90"),
            ])
            .around(&["Total: $24.90"])
    };
    are_asked(vec![(
        Sends,
        click_on("a mail", mail("Send"), "send the mail to Mara"),
    )]);
    let question = asked(&mail("Send")).expect("it is sent");
    assert!(
        question.wording().title.starts_with("Send"),
        "{}",
        question.title
    );
}

#[test]
fn what_costs_nothing_yet_is_not_asked_about() {
    let shop = |name: &str| button(name).on("https://shop.example.com/quiet-harbour");
    let clicks: Vec<Click> = vec![
        click_on(
            "Finish without a total",
            button("Finish").on("https://club.example.org/quiz"),
            "finish it",
        ),
        click_on(
            "Extend in a program for pictures",
            button("Extend").around(&["Selection", "Extend"]),
            "extend the selection",
        ),
        click_on(
            "a picture with a price",
            shop("Next photo").around(&["Red shoes", "$59.00"]),
            "next photo",
        ),
        click_on(
            "the cart",
            shop("Add to cart").around(&["Red shoes", "$59.00"]),
            "put them in the cart",
        ),
        click_on(
            "a size",
            press(Role::RadioButton, "42")
                .on("https://shop.example.com/shoes")
                .around(&["Red shoes", "$59.00"]),
            "size 42",
        ),
        click_on(
            "a table with a total",
            button("Done")
                .app("Sheet", "com.example.sheet")
                .around(&["Total", "$24.90"]),
            "done",
        ),
        click_on(
            "the plans",
            shop("View plans").around(&["$9.99 a month"]),
            "show me the plans",
        ),
    ];
    are_not_asked(clicks);
}
