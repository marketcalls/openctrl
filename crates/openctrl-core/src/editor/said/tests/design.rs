//! The sentences that stand in `docs/design/pictures-and-videos.md` and in the plan.

use super::*;
use crate::editor::{Across, BubbleForm, Cover, Crop, Form, OwnStyle, Shift, Symbol, Use};

#[test]
fn examples_of_the_tools_for_parts_of_the_picture() {
    let strip = Order::CutOut {
        at: At::Between(Box::new(at("photo")), Box::new(at("price"))),
        across: Across::LeftToRight,
        edge: None,
        gap: 0.0,
    };
    check(
        &fresh(),
        vec![
            (
                "Move number 5 a little to the left",
                vec![Order::Move(number(5), Shift::Steps(Side::Left, 0.5))],
            ),
            (
                "Choose the part with the form",
                vec![Order::Area(Form::Box, at("form"))],
            ),
            (
                "Choose everything that is white",
                vec![Order::SameColor(Ok(color("white")), vec![])],
            ),
            (
                "Cut off everything below Book",
                vec![Order::Crop(Crop::Off(beyond(at("Book"), Side::Below)))],
            ),
            (
                "Take out the strip between the photo and the price",
                vec![strip],
            ),
            (
                "Use my red style",
                vec![Order::Style(OwnStyle::Use("red".into()))],
            ),
            (
                "Make the button blue",
                vec![Order::Fill(color("blue"), at("button"), vec![])],
            ),
            ("Erase the sun", vec![Order::Erase(at("sun"), vec![])]),
        ],
    );
}

#[test]
fn examples_of_the_tools_for_marks() {
    use Setting::{ColorsFromPicture, PicturesToo};
    let gray = vec![PicturesToo(false), ColorsFromPicture(false), ink("gray")];
    let white_text = vec![words("Our cabin"), ink("white"), Setting::Size(Steps(0.5))];
    let check_mark = vec![Setting::Symbol(Symbol::Check), ink("green")];
    let black = Setting::Cover(Cover::BlackOut);
    check(
        &fresh(),
        vec![
            (
                "Put a red arrow on Book",
                vec![put(Tool::Arrow, vec![ink("red")], at("Book"))],
            ),
            (
                "Draw a line under the price",
                vec![put(Tool::Line, vec![], beside(at("price"), Side::Below))],
            ),
            (
                "Underline the price by hand",
                vec![put(Tool::Pen, vec![], beside(at("price"), Side::Below))],
            ),
            (
                "Mark the two dates in yellow",
                vec![put(Tool::Marker, vec![ink("yellow")], at("two dates"))],
            ),
            (
                "Draw a circle around the cabin",
                vec![put(
                    Tool::Shape,
                    vec![Setting::Form(Form::Circle)],
                    at("cabin"),
                )],
            ),
            (
                "Put a green check next to the price",
                vec![put(
                    Tool::Symbol,
                    check_mark,
                    beside(at("price"), Side::Right),
                )],
            ),
            (
                "Write Our cabin in white, a little bigger",
                vec![put(Tool::Text, white_text, At::Free)],
            ),
            (
                "Put a bubble on Book that says free until Friday",
                vec![put(
                    Tool::Bubble,
                    vec![words("free until Friday")],
                    at("Book"),
                )],
            ),
            (
                "Number From, To, Your mail and Book",
                vec![put(
                    Tool::Steps,
                    vec![],
                    each(&["From", "To", "Your mail", "Book"]),
                )],
            ),
            (
                "Show the window of the cabin bigger",
                vec![put(Tool::Magnify, vec![], at("window of the cabin"))],
            ),
            (
                "Hide the mail address",
                vec![put(Tool::Hide, vec![black], At::Private)],
            ),
            (
                "Turn all words into gray bars",
                vec![put(Tool::Simplify, gray, At::Everything)],
            ),
        ],
    );
}

#[test]
fn the_sentence_that_the_plan_begins_with() {
    let it = beside(At::Mark(Which::Chosen), Side::Right);
    let all = vec![
        put(Tool::Arrow, vec![ink("red")], at("Save")),
        put(Tool::Text, vec![words("click here")], it),
        put(
            Tool::Hide,
            vec![Setting::Cover(Cover::BlackOut)],
            At::Private,
        ),
        Order::Use(Use::Copy),
    ];
    check(
        &fresh(),
        vec![
            (
                "Put a red arrow on Save. Write 'click here' next to it. Hide the mail address. Copy it.",
                all.clone(),
            ),
            (
                "put a red arrow on Save and write click here next to it and hide the mail address and copy it",
                all.clone(),
            ),
            (
                "put a red arrow on Save, write click here next to it, hide the mail address, copy it",
                all.clone(),
            ),
            (
                "Put a red arrow on Save, then write click here next to it, then hide the mail address and then copy it.",
                all.clone(),
            ),
            (
                "put a red arrow on Save write click here next to it hide the mail address copy it",
                all,
            ),
        ],
    );
}

#[test]
fn what_the_plan_says_about_marks() {
    check(
        &chosen(),
        vec![
            ("Make it blue", vec![it(vec![ink("blue")])]),
            (
                "Move it to Cancel",
                vec![Order::Move(Which::Chosen, Shift::To(at("Cancel")))],
            ),
            ("Delete the second one", vec![Order::Delete(number(2))]),
            (
                "a little higher",
                vec![Order::Move(Which::Chosen, Shift::Steps(Side::Above, 0.5))],
            ),
            ("bigger", vec![Order::Resize(Which::Chosen, Steps(1.0))]),
            ("back to the original", vec![Order::Original]),
            (
                "put a cloud bubble on Save that says hello",
                vec![put(
                    Tool::Bubble,
                    vec![Setting::Bubble(BubbleForm::Cloud), words("hello")],
                    at("Save"),
                )],
            ),
        ],
    );
}
