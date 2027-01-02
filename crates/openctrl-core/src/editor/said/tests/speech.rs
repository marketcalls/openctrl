//! How people really say it, and what a model for speech makes of it.

use super::*;
use crate::editor::{Align, Cover, Form, Format, Spot, Symbol, Use};

#[test]
fn many_ways_to_say_the_same() {
    let arrow = || vec![put(Tool::Arrow, vec![ink("red")], at("Save"))];
    for text in [
        "Put a red arrow on Save",
        "put a red arrow on Save.",
        "Can you put a red arrow on Save, please?",
        "could you please put a red arrow on Save",
        "please put a red arrow on Save thank you",
        "okay now put a red arrow on Save",
        "draw a red arrow to Save",
        "Draw a red arrow pointing to Save",
        "add a red arrow at Save",
        "make a red arrow on Save",
        "set a red arrow on Save",
        "place a red arrow onto Save",
        "I want a red arrow on Save",
        "I want you to put a red arrow on Save",
        "give me a red arrow on Save",
        "um put a uh red arrow on Save",
        "put a red arrow on \"Save\"",
        "put an arrow on Save in red",
        "Put a red arrow, on Save",
        "put a red arrow. On Save.",
        "a red arrow on Save",
        "PUT A RED ARROW ON Save",
        "put red arrow on Save",
        "put a red arrow on the Save",
        "put a red arrow on Save for me",
    ] {
        assert_eq!(understand(text, &fresh()), Said::Orders(arrow()), "{text}");
    }
}

#[test]
fn british_and_american() {
    check(
        &fresh(),
        vec![
            (
                "choose the same colour as the button",
                vec![Order::SameColor(Err(at("button")), vec![])],
            ),
            (
                "put a grey box in the centre",
                vec![put(
                    Tool::Shape,
                    vec![Setting::Form(Form::Box), ink("gray")],
                    At::Spot(Spot::Middle),
                )],
            ),
            (
                "write hello, centred",
                vec![put(
                    Tool::Text,
                    vec![words("hello"), Setting::Align(Align::Center)],
                    At::Free,
                )],
            ),
            (
                "put a tick next to the price",
                vec![put(
                    Tool::Symbol,
                    vec![Setting::Symbol(Symbol::Check)],
                    beside(at("price"), Side::Right),
                )],
            ),
        ],
    );
}

/// Only where nothing else makes sense. "Hide the error" hides an error.
#[test]
fn words_that_were_heard_wrong() {
    let arrow = || vec![put(Tool::Arrow, vec![], at("Save"))];
    let black = |name| {
        vec![put(
            Tool::Hide,
            vec![Setting::Cover(Cover::BlackOut)],
            at(name),
        )]
    };
    check(
        &fresh(),
        vec![
            ("put an aero on Save", arrow()),
            ("put an error on Save", arrow()),
            ("put a row on Save", arrow()),
            (
                "put a red error on the error message",
                vec![put(Tool::Arrow, vec![ink("red")], at("error message"))],
            ),
            ("hide the error", black("error")),
            (
                "write error next to Save",
                vec![put(
                    Tool::Text,
                    vec![words("error")],
                    beside(at("Save"), Side::Right),
                )],
            ),
            ("high the name", black("name")),
            (
                "draw a cycle around the price",
                vec![put(
                    Tool::Shape,
                    vec![Setting::Form(Form::Circle)],
                    at("price"),
                )],
            ),
            ("on do that", vec![Order::Undo(1)]),
            (
                "high light the price",
                vec![put(Tool::Marker, vec![], at("price"))],
            ),
        ],
    );
}

#[test]
fn the_name_of_a_form_takes_the_tool_with_it() {
    let circle = vec![Setting::Form(Form::Circle)];
    check(
        &fresh(),
        vec![(
            "circle",
            vec![Order::LetGo, Order::Take(Tool::Shape), it(circle.clone())],
        )],
    );
    let drawing = Seen {
        tool: Tool::Shape,
        ..fresh()
    };
    check(&drawing, vec![("circle", vec![it(circle)])]);
}

#[test]
fn a_tool_by_its_name() {
    let take = |tool| vec![Order::Take(tool)];
    check(
        &marked(),
        vec![
            ("arrow", take(Tool::Arrow)),
            ("the arrow tool", take(Tool::Arrow)),
            ("take the pen", take(Tool::Pen)),
            ("give me the marker, please", take(Tool::Marker)),
            ("switch to text", take(Tool::Text)),
            ("same colour", take(Tool::SameColor)),
            (
                "Arrow. Copy.",
                vec![Order::Take(Tool::Arrow), Order::Use(Use::Copy)],
            ),
        ],
    );
}

/// Before anything is drawn, the tool in the hand can be set.
#[test]
fn what_the_next_mark_looks_like() {
    let pen = Seen {
        tool: Tool::Pen,
        ..fresh()
    };
    check(
        &pen,
        vec![
            ("make it red", vec![it(vec![ink("red")])]),
            (
                "make the pen thicker",
                vec![it(vec![Setting::Width(Steps(1.0))])],
            ),
            ("smooth", vec![it(vec![Setting::Smooth(true)])]),
            ("square tip", vec![it(vec![Setting::SquareTip(true)])]),
            ("round tip", vec![it(vec![Setting::SquareTip(false)])]),
        ],
    );
    let eraser = Seen {
        tool: Tool::Eraser,
        ..fresh()
    };
    check(
        &eraser,
        vec![
            ("wider", vec![it(vec![Setting::Width(Steps(1.0))])]),
            (
                "a softer edge",
                vec![it(vec![Setting::SoftEdge(Steps(1.0))])],
            ),
        ],
    );
}

/// Sentences that were misunderstood before, each in its own way.
#[test]
fn what_went_wrong_once() {
    use crate::editor::{Effect, EffectSetting as Is, FilterKind};
    let hide = |at| vec![put(Tool::Hide, vec![Setting::Cover(Cover::BlackOut)], at)];
    let light = |setting| vec![Order::Effect(Effect::LightAndColor, vec![setting])];
    check(
        &fresh(),
        vec![
            (
                "hide all email addresses and phone numbers",
                hide(At::Private),
            ),
            (
                "highlight the word total in green",
                vec![put(Tool::Marker, vec![ink("green")], at("total"))],
            ),
            ("increase the contrast", light(Is::Contrast(Steps(1.0)))),
            (
                "lower the brightness a little",
                light(Is::Brightness(Steps(-0.5))),
            ),
            (
                "add a drop shadow",
                vec![Order::Effect(Effect::Shadow, vec![])],
            ),
            (
                "make it 800 pixels wide",
                vec![Order::PictureSize(Some(800), None)],
            ),
            ("resize it to 50 percent", vec![Order::PicturePercent(50.0)]),
            (
                "remove the border and the shadow",
                vec![
                    Order::TakeOff(Effect::Border),
                    Order::TakeOff(Effect::Shadow),
                ],
            ),
            (
                "add a border of 10 pixels in black",
                vec![Order::Effect(
                    Effect::Border,
                    vec![Is::Width(To(10.0)), Is::Color(color("black"))],
                )],
            ),
            (
                "put a watermark with the word draft across it",
                vec![Order::Effect(
                    Effect::Watermark,
                    vec![Is::Words("draft".into())],
                )],
            ),
            ("zoom to 50", vec![Order::Zoom(Some(To(0.5)))]),
            ("bring the original back", vec![Order::Original]),
            (
                "save a copy as pdf",
                vec![Order::Use(Use::Save(Some(Format::Pdf)))],
            ),
            (
                "put an arrow on Save in red and make it blue",
                vec![
                    put(Tool::Arrow, vec![ink("red")], at("Save")),
                    it(vec![ink("blue")]),
                ],
            ),
            ("use the arrow", vec![Order::Take(Tool::Arrow)]),
            ("crop the picture", vec![Order::Take(Tool::Crop)]),
            ("use blue", vec![it(vec![ink("blue")])]),
            ("pick the color blue", vec![it(vec![ink("blue")])]),
            (
                "change the button to green",
                vec![Order::Fill(color("green"), at("button"), vec![])],
            ),
            (
                "make it look like a drawing",
                vec![Order::Effect(
                    Effect::Filter,
                    vec![Is::Filter(FilterKind::Pencil)],
                )],
            ),
        ],
    );
}

/// The same, with a mark that is chosen.
#[test]
fn what_went_wrong_with_a_mark() {
    use crate::editor::{Nth, OwnStyle};
    check(
        &chosen(),
        vec![
            ("make it red instead", vec![it(vec![ink("red")])]),
            (
                "make the line thicker",
                vec![it(vec![Setting::Width(Steps(1.0))])],
            ),
            (
                "make the line 3 points thick",
                vec![it(vec![Setting::Width(To(3.0))])],
            ),
            (
                "make it a darker red",
                vec![it(vec![ink("red"), Setting::Stronger(1.0)])],
            ),
            ("make the letters white", vec![it(vec![ink("white")])]),
            (
                "enlarge it a little",
                vec![Order::Resize(Which::Chosen, Steps(0.5))],
            ),
            (
                "shrink the arrow",
                vec![Order::Resize(
                    Which::Tool(Tool::Arrow, Nth::Only),
                    Steps(-1.0),
                )],
            ),
            (
                "scale it to 120 percent",
                vec![Order::Resize(Which::Chosen, To(120.0))],
            ),
            (
                "shrink it by 20 percent",
                vec![Order::Resize(Which::Chosen, To(80.0))],
            ),
            (
                "save this as my style warning",
                vec![Order::KeepStyle("warning".into())],
            ),
            (
                "give it my red style",
                vec![Order::Style(OwnStyle::Use("red".into()))],
            ),
            (
                "write see you at five",
                vec![put(Tool::Text, vec![words("see you at five")], At::Free)],
            ),
            (
                "draw a heart",
                vec![put(
                    Tool::Symbol,
                    vec![Setting::Symbol(Symbol::Heart)],
                    At::Free,
                )],
            ),
            (
                "one more arrow on Cancel",
                vec![put(Tool::Arrow, vec![], at("Cancel"))],
            ),
        ],
    );
}

#[test]
fn what_went_wrong_with_how_it_looks_and_where_it_is() {
    use crate::editor::{Nth, Shift};
    let moved = |which, shift| vec![Order::Move(which, shift)];
    check(
        &chosen(),
        vec![
            (
                "increase the width",
                vec![it(vec![Setting::Width(Steps(1.0))])],
            ),
            (
                "opacity 80 percent",
                vec![it(vec![Setting::SeeThrough(To(20.0))])],
            ),
            ("turn it by 45", vec![Order::Rotate(Which::Chosen, 45.0)]),
            (
                "number 2 to the left",
                moved(number(2), Shift::Steps(Side::Left, 1.0)),
            ),
            (
                "the arrow a bit higher",
                moved(
                    Which::Tool(Tool::Arrow, Nth::Only),
                    Shift::Steps(Side::Above, 0.5),
                ),
            ),
        ],
    );
}

/// It becomes a piece of its own before it can move.
#[test]
fn what_went_wrong_with_a_part() {
    use crate::editor::{Behind, Effect, EffectSetting as Is, Shift};
    let lifted = vec![
        Order::Lift(Behind::FilledIn),
        Order::Move(Which::Chosen, Shift::Steps(Side::Left, 1.0)),
    ];
    let light_here = Order::Effect(Effect::Spotlight, vec![Is::At(At::Free)]);
    check(
        &with_part(),
        vec![
            ("move it to the left", lifted),
            ("darken everything but this", vec![light_here.clone()]),
            ("put a spotlight on it", vec![light_here]),
        ],
    );
}
