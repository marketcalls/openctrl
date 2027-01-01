//! Several orders in one breath, and texts, of which nobody hears where they end.

use super::*;
use crate::editor::{Cover, Crop, Form, Format, LineUp, Shift, Spot, Turn, Use};

fn text(text: &str, at: At) -> Order {
    put(Tool::Text, vec![words(text)], at)
}

fn hide(at: At) -> Order {
    put(Tool::Hide, vec![Setting::Cover(Cover::BlackOut)], at)
}

#[test]
fn one_after_the_other() {
    let arrow = || put(Tool::Arrow, vec![], at("Save"));
    let save = Order::Use(Use::SaveAs("invoice march".into(), Some(Format::Pdf)));
    check(
        &fresh(),
        vec![
            (
                "put an arrow on Save and make it blue",
                vec![put(Tool::Arrow, vec![ink("blue")], at("Save"))],
            ),
            (
                "Put an arrow on Save. Make it a little thicker and dashed.",
                vec![put(
                    Tool::Arrow,
                    vec![
                        Setting::Width(Steps(0.5)),
                        Setting::Line(crate::editor::Dashes::Dashes),
                    ],
                    at("Save"),
                )],
            ),
            (
                "put an arrow on Save, a box around Cancel and a circle around Book",
                vec![
                    arrow(),
                    put(Tool::Shape, vec![Setting::Form(Form::Box)], at("Cancel")),
                    put(Tool::Shape, vec![Setting::Form(Form::Circle)], at("Book")),
                ],
            ),
            (
                "crop to the form and turn it to the right",
                vec![
                    Order::Crop(Crop::To(at("form"))),
                    Order::TurnPicture(Turn::Right),
                ],
            ),
            (
                "hide the name and the phone number, then save it as invoice march as a pdf",
                vec![hide(At::Each(vec![at("name"), At::Private])), save],
            ),
            (
                "choose the part with the sun and erase it",
                vec![
                    Order::Area(Form::Box, at("sun")),
                    Order::TakeOut(crate::editor::Behind::FilledIn),
                ],
            ),
            (
                "put arrows on Save and Cancel and line them up on the left",
                vec![
                    put(Tool::Arrow, vec![], each(&["Save", "Cancel"])),
                    Order::LineUp(Which::Chosen, LineUp::Left),
                ],
            ),
            (
                "put a box around the form, make the edge red and the inside yellow",
                vec![
                    put(Tool::Shape, vec![Setting::Form(Form::Box)], at("form")),
                    it(vec![
                        Setting::Edge(Some(color("red"))),
                        Setting::Inside(Some(color("yellow"))),
                    ]),
                ],
            ),
            (
                "undo that, and copy it please",
                vec![Order::Undo(1), Order::Use(Use::Copy)],
            ),
        ],
    );
}

#[test]
fn a_text_stays_as_it_was_said() {
    let beside_save = || beside(at("Save"), Side::Right);
    check(
        &fresh(),
        vec![
            (
                "write 'Salt and pepper'",
                vec![text("Salt and pepper", At::Free)],
            ),
            (
                "write salt and pepper",
                vec![text("salt and pepper", At::Free)],
            ),
            (
                "write salt and pepper next to Save",
                vec![text("salt and pepper", beside_save())],
            ),
            (
                "write \"Copy it and close\" next to Save and copy it",
                vec![
                    text("Copy it and close", beside_save()),
                    Order::Use(Use::Copy),
                ],
            ),
            (
                "write click here next to save",
                vec![text("click here", beside(at("save"), Side::Right))],
            ),
            (
                "write our cabin in white a little bigger",
                vec![put(
                    Tool::Text,
                    vec![words("our cabin"), ink("white"), Setting::Size(Steps(0.5))],
                    At::Free,
                )],
            ),
            (
                "write Save and close",
                vec![text("Save and close", At::Free)],
            ),
            (
                "write stop, look, listen",
                vec![text("stop, look, listen", At::Free)],
            ),
            (
                "write Don't press this!",
                vec![text("Don't press this!", At::Free)],
            ),
            ("write red", vec![text("red", At::Free)]),
            ("write click on Save", vec![text("click on Save", At::Free)]),
            ("write thank you", vec![text("thank you", At::Free)]),
            ("write do it now", vec![text("do it now", At::Free)]),
            ("write hello please", vec![text("hello", At::Free)]),
            ("Write hello. Thank you.", vec![text("hello", At::Free)]),
            ("write how are you?", vec![text("how are you?", At::Free)]),
            ("write please knock", vec![text("please knock", At::Free)]),
            ("write hello.", vec![text("hello", At::Free)]),
            (
                "write I am on the way",
                vec![text("I am on the way", At::Free)],
            ),
            (
                "write From me to you",
                vec![text("From me to you", At::Free)],
            ),
            (
                "write hello to the right of Save",
                vec![text("hello", beside_save())],
            ),
            (
                "write hello, then copy it",
                vec![text("hello", At::Free), Order::Use(Use::Copy)],
            ),
            (
                "Write hello. Undo.",
                vec![text("hello", At::Free), Order::Undo(1)],
            ),
            (
                "write sale on Friday on Save",
                vec![text("sale on Friday", at("Save"))],
            ),
            (
                "write sit next to me below Save",
                vec![text("sit next to me", beside(at("Save"), Side::Below))],
            ),
            (
                "write 50% off at the top",
                vec![text("50% off", At::Spot(Spot::Top))],
            ),
        ],
    );
}

#[test]
fn a_text_ends_where_it_was_meant_to() {
    let beside_save = || beside(at("Save"), Side::Right);
    check(
        &fresh(),
        vec![
            (
                "write quote red and blue unquote on Save",
                vec![text("red and blue", at("Save"))],
            ),
            (
                "put the words click here next to Save",
                vec![text("click here", beside_save())],
            ),
            (
                "put a bubble on Save that says red and blue, in green",
                vec![put(
                    Tool::Bubble,
                    vec![words("red and blue"), ink("green")],
                    at("Save"),
                )],
            ),
            ("type Our   cabin", vec![text("Our   cabin", At::Free)]),
        ],
    );
}

#[test]
fn names_stay_as_they_were_said() {
    check(
        &marked(),
        vec![
            (
                "put an arrow on \"Terms and Conditions\"",
                vec![put(Tool::Arrow, vec![], at("Terms and Conditions"))],
            ),
            (
                "put a box around Add to cart",
                vec![put(
                    Tool::Shape,
                    vec![Setting::Form(Form::Box)],
                    at("Add to cart"),
                )],
            ),
            ("hide Sign in", vec![hide(at("Sign in"))]),
            (
                "hide \u{201c}Copy it\u{201d} and copy it",
                vec![hide(at("Copy it")), Order::Use(Use::Copy)],
            ),
            (
                "move number 2 to Check-in",
                vec![Order::Move(number(2), Shift::To(at("Check-in")))],
            ),
            ("hide 10:30", vec![hide(at("10:30"))]),
            (
                "hide Müller & Söhne",
                vec![hide(each(&["Müller", "Söhne"]))],
            ),
            (
                "put an arrow on பெயர்",
                vec![put(Tool::Arrow, vec![], at("பெயர்"))],
            ),
        ],
    );
}

/// "Close" can be the second button. Closing the editor for it would be worse than asking somebody.
#[test]
fn a_single_word_behind_a_name_can_be_a_name() {
    check_said(
        &fresh(),
        &Said::ForTheAi,
        "put an arrow on Save and Close|put an arrow on save and close|put an arrow on Save, Close|hide undo and redo|\
         put an arrow on Copy and Save|hide the Save and Close|move to Save and Print",
    );
    let hide = |name| put(Tool::Hide, vec![Setting::Cover(Cover::BlackOut)], at(name));
    check(
        &fresh(),
        vec![
            (
                "put an arrow on Save and close it",
                vec![put(Tool::Arrow, vec![], at("Save")), Order::Use(Use::Close)],
            ),
            (
                "hide the name and copy",
                vec![hide("name"), Order::Use(Use::Copy)],
            ),
            (
                "Hide the name. Close.",
                vec![hide("name"), Order::Use(Use::Close)],
            ),
            ("hide the word top", vec![hide("top")]),
            (
                "number a, b, c and d",
                vec![put(Tool::Steps, vec![], each(&["a", "b", "c", "d"]))],
            ),
        ],
    );
}

/// Where it is in doubt whether there are one or two orders, somebody else looks at it.
#[test]
fn a_doubt_is_no_order() {
    check_said(
        &fresh(),
        &Said::ForTheAi,
        "write hello and then explain the picture|write Before on the left and After on the right|\
         make the button red and the roof green|magnify Save in a round lens|use my name as a watermark|make it square|\
         write click here and copy it|write in white|write next to Save|put a red arrow on|\
         put an arrow on Terms and Conditions|put a box around the name and the price|\
         put an arrow on Save and foo the bar|put an arrow on the button below the form",
    );
}
