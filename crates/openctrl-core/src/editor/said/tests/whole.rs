//! The size of the picture, turning it, zooming, taking back, and what happens with the finished one.

use super::*;
use crate::editor::{Format, OwnStyle, Turn, Use, is_only_for_a_picture};

#[test]
fn size_and_canvas() {
    let canvas = |width, height, color| {
        vec![Order::Canvas {
            width,
            height,
            color,
        }]
    };
    check(
        &fresh(),
        vec![
            ("trim the edges", vec![Order::TrimEdges]),
            ("trim empty edges", vec![Order::TrimEdges]),
            ("cut off the empty edges", vec![Order::TrimEdges]),
            (
                "make the picture 800 pixels wide",
                vec![Order::PictureSize(Some(800), None)],
            ),
            (
                "make the picture 800 by 600",
                vec![Order::PictureSize(Some(800), Some(600))],
            ),
            (
                "resize the picture to 600 high",
                vec![Order::PictureSize(None, Some(600))],
            ),
            (
                "make the picture twelve hundred pixels wide",
                vec![Order::PictureSize(Some(1200), None)],
            ),
            (
                "make the picture half as big",
                vec![Order::PicturePercent(50.0)],
            ),
            (
                "make the picture 10 percent smaller",
                vec![Order::PicturePercent(90.0)],
            ),
            (
                "scale the picture to 75 percent",
                vec![Order::PicturePercent(75.0)],
            ),
            (
                "make the picture twice as big",
                vec![Order::PicturePercent(200.0)],
            ),
            (
                "make the canvas 1200 by 800",
                canvas(Some(1200), Some(800), None),
            ),
            (
                "make the canvas 1200 wide and white",
                canvas(Some(1200), None, Some(color("white"))),
            ),
            (
                "make the canvas blue",
                canvas(None, None, Some(color("blue"))),
            ),
            ("add another picture", vec![Order::AddPicture(None)]),
            (
                "put picture 3 next to this one",
                vec![Order::AddPicture(Some(3))],
            ),
            ("add picture number four", vec![Order::AddPicture(Some(4))]),
        ],
    );
}

#[test]
fn turning_and_mirroring() {
    let turn = |turn| vec![Order::TurnPicture(turn)];
    check(
        &fresh(),
        vec![
            ("turn the picture to the right", turn(Turn::Right)),
            ("turn it left", turn(Turn::Left)),
            ("rotate the picture clockwise", turn(Turn::Right)),
            ("turn the picture by 5 degrees", turn(Turn::Degrees(5.0))),
            (
                "turn the picture 12.5 degrees to the left",
                turn(Turn::Degrees(-12.5)),
            ),
            ("turn the picture upside down", turn(Turn::Degrees(180.0))),
            ("mirror the picture", turn(Turn::MirrorAcross)),
            ("mirror it left and right", turn(Turn::MirrorAcross)),
            ("mirror top and bottom", turn(Turn::MirrorDown)),
            ("flip the picture vertically", turn(Turn::MirrorDown)),
        ],
    );
    // With a mark that is chosen, the picture has to be named.
    check(
        &chosen(),
        vec![("turn the picture to the right", turn(Turn::Right))],
    );
}

#[test]
fn seeing_and_taking_back() {
    let zoom = |amount| vec![Order::Zoom(amount)];
    check(
        &marked(),
        vec![
            ("zoom in", zoom(Some(Steps(1.0)))),
            ("zoom out a bit", zoom(Some(Steps(-0.5)))),
            ("zoom in a lot", zoom(Some(Steps(2.0)))),
            ("zoom to 200 percent", zoom(Some(To(2.0)))),
            ("actual size", zoom(Some(To(1.0)))),
            ("normal size", zoom(Some(To(1.0)))),
            ("back to normal size", zoom(Some(To(1.0)))),
            ("go back to the normal size", zoom(Some(To(1.0)))),
            ("normal size again", zoom(Some(To(1.0)))),
            ("reset the zoom", zoom(Some(To(1.0)))),
            ("show the whole picture", zoom(None)),
            ("fit it to the window", zoom(None)),
            ("show the grid", vec![Order::Grid(true)]),
            ("hide the grid", vec![Order::Grid(false)]),
            ("turn the grid off", vec![Order::Grid(false)]),
            ("grid on", vec![Order::Grid(true)]),
            ("turn on snapping", vec![Order::Snap(true)]),
            ("snapping off", vec![Order::Snap(false)]),
            ("no snapping", vec![Order::Snap(false)]),
            ("undo", vec![Order::Undo(1)]),
            ("Undo that.", vec![Order::Undo(1)]),
            ("take that back", vec![Order::Undo(1)]),
            ("undo twice", vec![Order::Undo(2)]),
            ("undo the last three things", vec![Order::Undo(3)]),
            ("go back two steps", vec![Order::Undo(2)]),
            ("redo", vec![Order::Redo(1)]),
            ("redo it", vec![Order::Redo(1)]),
            ("back to the original", vec![Order::Original]),
            ("start over", vec![Order::Original]),
            ("undo everything", vec![Order::Original]),
        ],
    );
}

/// Only then, because at any other time "do it again" means the last order, and "bring it back" can be about anything.
#[test]
fn what_was_taken_back_comes_again_in_any_words() {
    let taken_back = Seen {
        can_redo: true,
        ..marked()
    };
    let again = "do it again|bring it back|I want it back|इसे वापस लाओ|திரும்ப கொண்டு வா";
    let expected = again.split('|').map(|text| (text, vec![Order::Redo(1)]));
    check(&taken_back, expected.collect());
    for text in again.split('|') {
        let said = understand(text, &marked());
        assert_ne!(said, Said::Orders(vec![Order::Redo(1)]), "{text}");
    }
}

#[test]
fn several_numbers_stay_several() {
    let three = Order::Delete(Which::Numbers(vec![1, 2, 3]));
    check(&chosen(), vec![("delete numbers 1, 2 and 3", vec![three])]);
}

#[test]
fn using_the_picture() {
    let used = |it| vec![Order::Use(it)];
    let named = |name: &str, format| vec![Order::Use(Use::SaveAs(name.into(), format))];
    check(
        &chosen(),
        vec![
            ("copy", used(Use::Copy)),
            ("copy it", used(Use::Copy)),
            ("copy the picture to the clipboard", used(Use::Copy)),
            ("copy the text", used(Use::CopyWords)),
            ("take the words", used(Use::CopyWords)),
            ("save", used(Use::Save(None))),
            ("save it", used(Use::Save(None))),
            ("save it as a pdf", used(Use::Save(Some(Format::Pdf)))),
            (
                "save the picture as jpeg",
                used(Use::Save(Some(Format::Jpeg))),
            ),
            ("save as png", used(Use::Save(Some(Format::Png)))),
            ("save it as invoice march", named("invoice march", None)),
            (
                "save it as invoice march as a pdf",
                named("invoice march", Some(Format::Pdf)),
            ),
            (
                "save it as a pdf called Invoice March",
                named("Invoice March", Some(Format::Pdf)),
            ),
            (
                "save it under the name salt and pepper",
                named("salt and pepper", None),
            ),
            (
                "save it as invoice.pdf",
                named("invoice", Some(Format::Pdf)),
            ),
            ("save it as style guide", named("style guide", None)),
            (
                "save it as invoice and close",
                vec![
                    Order::Use(Use::SaveAs("invoice".into(), None)),
                    Order::Use(Use::Close),
                ],
            ),
            ("print it", used(Use::Print)),
            ("insert it", used(Use::Insert)),
            ("put it into the app", used(Use::Insert)),
            ("close", used(Use::Close)),
            ("close the editor", used(Use::Close)),
        ],
    );
}

#[test]
fn own_styles() {
    let style = |it| vec![Order::Style(it)];
    check(
        &chosen(),
        vec![
            (
                "use the big warning style",
                style(OwnStyle::Use("Big warning".into())),
            ),
            (
                "use the style called red",
                style(OwnStyle::Use("red".into())),
            ),
            ("red style", style(OwnStyle::Use("red".into()))),
            ("use my green style", style(OwnStyle::Use("green".into()))),
            (
                "keep this as my soft style",
                vec![Order::KeepStyle("soft".into())],
            ),
            (
                "save this style as Soft blue",
                vec![Order::KeepStyle("Soft blue".into())],
            ),
            (
                "call this style warning",
                vec![Order::KeepStyle("warning".into())],
            ),
            (
                "rename my red style to warning",
                style(OwnStyle::Rename("red".into(), "warning".into())),
            ),
            ("forget my red style", style(OwnStyle::Forget("red".into()))),
            (
                "delete the big warning style",
                style(OwnStyle::Forget("Big warning".into())),
            ),
        ],
    );
}

/// Then it is for the picture that is open, although another app is in front of it.
#[test]
fn only_a_picture_is_made_blurry() {
    for text in [
        "blur my name",
        "please blur the mail address and the phone number",
        "pixelate the face",
        "मेरा नाम ब्लर करो",
    ] {
        assert!(is_only_for_a_picture(text), "{text}");
    }
    for text in [
        "hide my name",
        "crop it",
        "write that it is a blur",
        "why is it a blur",
        "delete the first line",
        "make the title bigger",
        "मेरा नाम मिटाओ",
    ] {
        assert!(!is_only_for_a_picture(text), "{text}");
    }
}
