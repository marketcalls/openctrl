//! What stands on a part of the picture goes with it, and another picture brings its own words. Otherwise "hide the price" covers an
//! empty place, and "hide everything private" leaves the address of the other picture open.

use super::*;
use openctrl_core::editor::{Behind, Form, Shift, Turn};

const MAIL: &str = concat!("anna", "@", "example.org");
const OTHER_MAIL: &str = concat!("ravi", "@", "example.org");

fn word(name: &str, first: bool, area: Area) -> Thing {
    thing(name, ThingKind::Word { first }, area)
}

/// 200 by 100 pixels with "Write to" and an address below each other.
fn letter(mail: &str) -> Vec<Thing> {
    vec![
        word("Write", true, area(10.0, 10.0, 40.0, 10.0)),
        word("to", false, area(55.0, 10.0, 12.0, 10.0)),
        word(mail, true, area(10.0, 30.0, 120.0, 10.0)),
    ]
}

fn neighbor(things: Option<Vec<Thing>>) -> Neighbor {
    Neighbor {
        picture: Arc::new(Pixmap::new(200, 100).unwrap()),
        scale: 1.0,
        things: things.map(Into::into),
    }
}

/// One with an address, and another picture with another address beside it.
fn two_letters(scale: f32) -> Editor {
    let things = letter(MAIL).into_iter().map(|it| Thing {
        area: at_scale(it.area, scale),
        ..it
    });
    let side = |points: f32| (points * scale) as u32;
    let sheet = sheet(side(200.0), side(100.0), scale, things.collect());
    let mut editor = Editor::new(sheet, letters());
    let done = editor.add_picture(neighbor(Some(letter(OTHER_MAIL))));
    assert!(matches!(done, Done::Changed(_)));
    editor
}

fn lift(editor: &mut Editor, at: At) {
    does(editor, Order::Area(Form::Box, at));
    does(editor, Order::Lift(Behind::FilledIn));
}

fn hidden(editor: &Editor, number: usize) -> Vec<Area> {
    match &mark(editor, number).kind {
        Kind::Hide(areas) => areas.clone(),
        other => panic!("{other:?}"),
    }
}

fn lies_in(place: &Area, cover: &Area) -> bool {
    let cover = cover.grown(0.1);
    place.x >= cover.x
        && place.y >= cover.y
        && place.right() <= cover.right()
        && place.bottom() <= cover.bottom()
}

/// All that anybody could take out of it: the words, and what an AI gets.
fn told(editor: &Editor) -> String {
    let names = editor.readable().into_iter().map(|it| it.name);
    format!("{} {}", editor.sheet().words(), names.collect::<String>())
}

fn place_of(editor: &Editor, name: &str) -> Area {
    let all = editor.readable().into_iter();
    let all: Vec<_> = all.filter(|it| it.name == name).collect();
    assert_eq!(all.len(), 1, "{all:?}");
    all[0].area
}

#[test]
fn everything_private_is_hidden_in_the_other_picture_too() {
    for scale in SCALES {
        let mut editor = two_letters(scale);
        assert!(told(&editor).contains(OTHER_MAIL));
        let piece = bounds(&editor, 1);
        does(&mut editor, put(Tool::Hide, At::Private));
        let covers = editor.sheet().marks[1..]
            .iter()
            .flat_map(|mark| mark.hides());
        let covers: Vec<Area> = covers.collect();
        let of_this = at_scale(area(10.0, 30.0, 120.0, 10.0), scale);
        let of_the_other = Area {
            x: piece.x + of_this.x,
            ..of_this
        };
        for place in [of_this, of_the_other] {
            assert!(
                covers.iter().any(|it| lies_in(&place, it)),
                "{place:?} {covers:?}"
            );
        }
        assert!(!told(&editor).contains('@'));
        does(&mut editor, Order::Undo(1));
        // By its name as well, and only that one.
        does(&mut editor, put(Tool::Hide, named(OTHER_MAIL)));
        assert!(!told(&editor).contains(OTHER_MAIL));
        assert!(told(&editor).contains(MAIL));
    }
}

/// Nobody says that it is done, so nothing that was said after it happens either, such as sending it.
#[test]
fn nobody_hides_by_name_what_openctrl_could_not_read() {
    let mut editor = Editor::new(sheet(200, 100, 1.0, letter(MAIL)), letters());
    editor.add_picture(neighbor(None));
    for at in [At::Private, named("the mail address"), named("Write")] {
        let why = refuses(&mut editor, put(Tool::Hide, at));
        assert!(why.contains("cannot read"), "{why}");
    }
    // Everything else is as always, and so is a place that somebody shows.
    does(&mut editor, put(Tool::Arrow, named("Write")));
    does(
        &mut editor,
        put(Tool::Hide, At::Area(area(230.0, 0.0, 90.0, 50.0))),
    );
    let mut editor = Editor::new(sheet(200, 100, 1.0, letter(MAIL)), letters());
    editor.add_picture(neighbor(Some(Vec::new())));
    does(&mut editor, put(Tool::Hide, At::Private));
}

#[test]
fn what_stands_on_a_part_goes_with_it() {
    for scale in SCALES {
        let mut editor = page(scale);
        lift(&mut editor, named("Price 20"));
        let away = (300.0 * scale, 200.0 * scale);
        does(
            &mut editor,
            Order::Move(Which::Chosen, Shift::By(300.0, 200.0)),
        );
        let moved_to = bounds(&editor, 1);
        // A part has whole pixels.
        let there = place_of(&editor, "Price 20");
        assert!(lies_in(&there, &moved_to) && lies_in(&moved_to, &there.grown(1.0)));
        assert!((moved_to.x - PRICE.x * scale - away.0).abs() < 2.0);
        does(&mut editor, put(Tool::Hide, named("the price")));
        let [cover] = hidden(&editor, 2)[..] else {
            panic!("more than one");
        };
        assert!(lies_in(&moved_to, &cover), "{moved_to:?} {cover:?}");
        assert!(!told(&editor).contains("Price"));
        does(&mut editor, Order::Undo(3));
        same_area(&place_of(&editor, "Price 20"), &at_scale(PRICE, scale));
    }
}

#[test]
fn it_stays_right_when_the_part_is_changed() {
    let changed = |order: Order| {
        let mut editor = page(1.0);
        lift(&mut editor, At::Area(PRICE.grown(20.0)));
        does(&mut editor, order);
        let price = place_of(&editor, "Price 20");
        let center = bounds(&editor, 1).center();
        assert!((price.center().x - center.x).abs() < 1.0, "{price:?}");
        assert!((price.center().y - center.y).abs() < 1.0, "{price:?}");
        (price.width, price.height)
    };
    let one = Which::Numbers(vec![1]);
    let near = |size: (f32, f32), other: (f32, f32)| {
        (size.0 - other.0).abs() < 1.0 && (size.1 - other.1).abs() < 1.0
    };
    let twice = changed(Order::Resize(
        one.clone(),
        openctrl_core::editor::Amount::To(200.0),
    ));
    assert!(near(twice, (180.0, 40.0)), "{twice:?}");
    let upright = changed(Order::Rotate(one.clone(), 90.0));
    assert!(near(upright, (20.0, 90.0)), "{upright:?}");
    let turned = changed(Order::TurnPicture(Turn::Right));
    assert!(near(turned, (20.0, 90.0)), "{turned:?}");
}

/// Mirrored, what was at its left end is at its right end.
#[test]
fn words_on_a_part_are_mirrored_with_it() {
    for (turn, at) in [
        (Turn::MirrorAcross, area(200.0 - 130.0, 30.0, 120.0, 10.0)),
        (Turn::MirrorDown, area(10.0, 60.0, 120.0, 10.0)),
    ] {
        let mut editor = two_letters(1.0);
        does(&mut editor, Order::TurnPicture(turn));
        let piece = bounds(&editor, 1);
        let place = place_of(&editor, OTHER_MAIL);
        let on_it = area(
            place.x - piece.x,
            place.y - piece.y,
            place.width,
            place.height,
        );
        same_area(&on_it, &at);
    }
}

/// It is in no pixel of the part, so it is not in its words either, and the title stays as it is for everybody else.
#[test]
fn what_is_hidden_does_not_go_with_a_part() {
    let mut editor = page(1.0);
    let mut sheet = editor.sheet().clone();
    sheet.about = Arc::new(About {
        title: "Price list".into(),
        ..About::default()
    });
    editor = Editor::new(sheet, letters());
    does(&mut editor, put(Tool::Hide, named("Price 20")));
    lift(&mut editor, At::Area(PRICE.grown(20.0)));
    does(
        &mut editor,
        Order::Move(Which::Chosen, Shift::By(300.0, 200.0)),
    );
    assert!(!told(&editor).contains("Price"));
    assert_eq!(editor.sheet().title(), "");
}

/// A cover below a part covers nothing of it, and one above it does.
#[test]
fn only_what_lies_above_a_part_hides_its_words() {
    let mut editor = two_letters(1.0);
    let piece = bounds(&editor, 1);
    does(&mut editor, put(Tool::Hide, At::Area(piece)));
    assert!(!told(&editor).contains(OTHER_MAIL));
    let down = openctrl_core::editor::Layer::Back;
    does(&mut editor, Order::Layer(Which::Numbers(vec![2]), down));
    assert!(told(&editor).contains(OTHER_MAIL));
}

/// "4711" is not one word more of the line above, neither on the part nor where it was.
#[test]
fn what_is_left_of_a_line_is_still_a_line() {
    let things = vec![
        word("Dear", true, area(10.0, 10.0, 40.0, 10.0)),
        word("Mara", false, area(60.0, 10.0, 40.0, 10.0)),
        word("The", true, area(10.0, 30.0, 40.0, 10.0)),
        word("cabin", false, area(60.0, 30.0, 40.0, 10.0)),
    ];
    let mut editor = Editor::new(sheet(200, 100, 1.0, things), letters());
    lift(&mut editor, At::Area(area(5.0, 5.0, 50.0, 40.0)));
    assert_eq!(editor.sheet().words(), "Mara\ncabin\nDear\nThe");
    does(&mut editor, Order::Delete(Which::Numbers(vec![1])));
    assert_eq!(editor.sheet().words(), "Mara\ncabin");
}

/// The part of a paragraph that was told as one text can be the one with the address.
#[test]
fn a_part_of_a_long_text_may_have_what_is_private_in_it() {
    let text = format!("Dear Ravi, the cabin is free in June. Write to {MAIL} soon.");
    let place = area(10.0, 10.0, 180.0, 80.0);
    let things = vec![thing(&text, ThingKind::Text, place)];
    let mut editor = Editor::new(sheet(200, 200, 1.0, things), letters());
    lift(&mut editor, At::Area(area(10.0, 50.0, 180.0, 12.0)));
    does(
        &mut editor,
        Order::Move(Which::Chosen, Shift::By(0.0, 100.0)),
    );
    let part = bounds(&editor, 1);
    does(&mut editor, put(Tool::Hide, At::Private));
    assert!(!told(&editor).contains('@'));
    let covers = editor.sheet().marks[1..]
        .iter()
        .flat_map(|mark| mark.hides());
    let covers: Vec<Area> = covers.collect();
    assert!(
        covers.iter().any(|it| lies_in(&part, it)),
        "{part:?} {covers:?}"
    );
}

/// The eraser and the color go onto the picture below, so they never say that they have done it to something on a part.
#[test]
fn what_is_erased_is_gone_and_nothing_below_a_part_is() {
    let mut editor = page(1.0);
    does(&mut editor, Order::Erase(named("Price 20"), Vec::new()));
    assert!(!told(&editor).contains("Price"));
    refuses(&mut editor, put(Tool::Arrow, named("Price 20")));
    does(&mut editor, Order::Undo(1));
    assert!(told(&editor).contains("Price"));

    let mut editor = two_letters(1.0);
    refuses(&mut editor, Order::Erase(named(OTHER_MAIL), Vec::new()));
    refuses(
        &mut editor,
        Order::Fill(Color::BLUE, named(OTHER_MAIL), Vec::new()),
    );
}
