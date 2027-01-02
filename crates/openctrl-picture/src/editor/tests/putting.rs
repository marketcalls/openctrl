//! Where new marks go.

use super::*;
use openctrl_core::editor::{BubbleForm, Cover, Form};

const MARKS: [Tool; 12] = [
    Tool::Arrow,
    Tool::Line,
    Tool::Pen,
    Tool::Marker,
    Tool::Shape,
    Tool::Symbol,
    Tool::Text,
    Tool::Bubble,
    Tool::Steps,
    Tool::Magnify,
    Tool::Hide,
    Tool::Simplify,
];

#[test]
fn an_arrow_on_save_ends_at_its_edge() {
    for scale in SCALES {
        let mut editor = page(scale);
        assert_eq!(
            does(&mut editor, put(Tool::Arrow, named("save"))),
            "Arrow on Save"
        );
        let (from, to) = ends(mark(&editor, 1));
        let save = at_scale(SAVE, scale);
        assert!(
            to_area(&save, to) < 0.01 && !save.grown(-0.1).has(to),
            "{to:?}"
        );
        assert!(to_area(&save, from) > 20.0 * scale);
        all_inside(&editor);
    }
}

#[test]
fn an_arrow_comes_from_the_side_that_was_said() {
    let mut editor = page(1.0);
    let at = At::Beside(Box::new(named("Save")), Side::Left);
    assert_eq!(does(&mut editor, put(Tool::Arrow, at)), "Arrow beside Save");
    let (from, to) = ends(mark(&editor, 1));
    assert!(near(to.x, SAVE.x) && from.x < to.x && near(from.y, to.y));
}

#[test]
fn an_arrow_from_one_to_the_other_covers_neither() {
    let mut editor = page(1.0);
    let at = At::FromTo(Box::new(named("Price 20")), Box::new(named("Save")));
    assert_eq!(
        does(&mut editor, put(Tool::Arrow, at)),
        "Arrow from Price 20 to Save"
    );
    let (from, to) = ends(mark(&editor, 1));
    assert!(to_area(&PRICE, from) < 0.1 && to_area(&SAVE, to) < 0.1);
    assert!(!PRICE.grown(-0.1).has(from) && !SAVE.grown(-0.1).has(to));
}

#[test]
fn a_curved_arrow_is_pulled_to_a_place_in_the_picture() {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put_with(Tool::Arrow, named("Save"), vec![Setting::Curved(true)]),
    );
    let Kind::Arrow { bend, .. } = mark(&editor, 1).kind else {
        panic!("no arrow");
    };
    assert!(editor.picture().has(bend.unwrap()));
    does(&mut editor, set(Which::Chosen, Setting::Curved(false)));
    assert!(matches!(
        mark(&editor, 1).kind,
        Kind::Arrow { bend: None, .. }
    ));
}

#[test]
fn words_beside_something_do_not_cover_it_or_each_other() {
    for scale in SCALES {
        let mut editor = page(scale);
        does(&mut editor, put(Tool::Arrow, named("Save")));
        let beside = || At::Beside(Box::new(named("Save")), Side::Right);
        does(&mut editor, put_with(Tool::Text, beside(), words("Here")));
        does(
            &mut editor,
            put_with(Tool::Text, named("Save"), words("There")),
        );
        does(&mut editor, put(Tool::Symbol, named("Save")));
        let save = at_scale(SAVE, scale);
        for number in 2..=4 {
            let area = bounds(&editor, number);
            assert!(
                area.shared_with(&save).is_none(),
                "{scale} {number}: {area:?}"
            );
        }
        assert!(
            bounds(&editor, 2)
                .shared_with(&bounds(&editor, 3))
                .is_none()
        );
        all_inside(&editor);
    }
}

#[test]
fn words_after_an_arrow_stand_where_it_begins() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Arrow, named("Save")));
    let (from, _) = ends(mark(&editor, 1));
    does(
        &mut editor,
        put_with(Tool::Text, At::Free, words("Click here")),
    );
    assert!(to_area(&bounds(&editor, 2), from) < 20.0);
    let beside = At::Beside(Box::new(At::Mark(Which::Numbers(vec![1]))), Side::Left);
    does(&mut editor, put_with(Tool::Text, beside, words("Or here")));
    assert!(to_area(&bounds(&editor, 3), from) < 20.0);
    assert!(
        bounds(&editor, 3)
            .shared_with(&bounds(&editor, 2))
            .is_none()
    );
}

#[test]
fn a_bubble_points_to_the_edge_of_what_it_is_about() {
    let mut editor = page(1.0);
    does(
        &mut editor,
        put_with(Tool::Bubble, named("Save"), words("free until Friday")),
    );
    let Kind::Bubble { area, tip } = mark(&editor, 1).kind else {
        panic!("no bubble");
    };
    assert!(area.shared_with(&SAVE).is_none());
    assert!(to_area(&SAVE, tip) < 0.1);
    let small = area;
    does(
        &mut editor,
        set(
            Which::Chosen,
            Setting::Words("free until Friday, ".repeat(9)),
        ),
    );
    let Kind::Bubble { area, tip: after } = mark(&editor, 1).kind else {
        panic!("no bubble");
    };
    assert_eq!(after, tip);
    assert!(area.width * area.height >= small.width * small.height);
    all_inside(&editor);
}

/// Otherwise a bubble grows while it is drawn, over what the editor left free, and its frame is not where one sees it.
#[test]
fn a_bubble_is_drawn_as_large_as_the_editor_made_it() {
    for scale in SCALES {
        for form in BubbleForm::ALL {
            for said in ["No", "free until Friday", &"free until Friday, ".repeat(7)] {
                let mut editor = page(scale);
                let mut settings = words(said);
                settings.push(Setting::Bubble(form));
                does(&mut editor, put_with(Tool::Bubble, named("Save"), settings));
                let mark = mark(&editor, 1);
                let Kind::Bubble { area, .. } = mark.kind else {
                    panic!("no bubble");
                };
                let drawn = letters().area_of(mark, scale).unwrap();
                let more = (drawn.width - area.width).max(drawn.height - area.height);
                assert!(more < 0.1, "{form:?} at {scale}: {area:?}, drawn {drawn:?}");
            }
        }
    }
}

#[test]
fn a_box_goes_around_with_a_little_room() {
    for form in [Form::Box, Form::Circle, Form::Diamond] {
        let mut editor = page(1.0);
        does(
            &mut editor,
            put_with(Tool::Shape, named("Save"), vec![Setting::Form(form)]),
        );
        let area = bounds(&editor, 1);
        assert_eq!(area.with(&SAVE), area, "{form:?}");
        assert!(area.width > SAVE.width + 5.0 && area.width < SAVE.width * 2.5);
    }
}

#[test]
fn a_box_at_the_edge_ends_where_the_picture_ends() {
    let things = vec![thing(
        "Menu",
        ThingKind::Control,
        area(0.0, 0.0, 60.0, 20.0),
    )];
    let mut editor = Editor::new(sheet(200, 100, 1.0, things), letters());
    let form = vec![Setting::Form(Form::Box)];
    does(&mut editor, put_with(Tool::Shape, named("Menu"), form));
    same_area(&bounds(&editor, 1), &area(0.0, 0.0, 66.0, 26.0));
}

#[test]
fn a_marker_follows_each_line_of_text() {
    let word =
        |name: &str, first, x, y| thing(name, ThingKind::Word { first }, area(x, y, 60.0, 20.0));
    let things = vec![
        word("our", true, 10.0, 10.0),
        word("delivery", false, 80.0, 10.0),
        word("note", true, 10.0, 34.0),
        word("came", false, 80.0, 34.0),
    ];
    let mut editor = Editor::new(sheet(400, 200, 2.0, things), letters());
    does(&mut editor, put(Tool::Marker, named("delivery note")));
    let Kind::Marker(strokes) = &mark(&editor, 1).kind else {
        panic!("no marker");
    };
    assert_eq!(strokes.len(), 2);
    assert_eq!(strokes[0], [point(80.0, 20.0), point(140.0, 20.0)]);
    assert_eq!(strokes[1], [point(10.0, 44.0), point(70.0, 44.0)]);
    // As high as the line, in points.
    assert!(near(mark(&editor, 1).style.width, 10.0));
}

#[test]
fn hiding_covers_all_of_it_and_a_little_more() {
    for scale in SCALES {
        let mut editor = page(scale);
        assert_eq!(
            does(&mut editor, put(Tool::Hide, named("Price 20"))),
            "Hidden"
        );
        let price = at_scale(PRICE, scale);
        let hidden = bounds(&editor, 1);
        assert_eq!(hidden.with(&price.grown(scale)), hidden);
        assert_eq!(mark(&editor, 1).style.cover, Cover::BlackOut);
    }
}

#[test]
fn hiding_the_mail_address_means_the_address_and_not_its_label() {
    let mail = concat!("anna", "@", "example.org");
    let things = vec![
        thing(
            "Mail address",
            ThingKind::Text,
            area(10.0, 10.0, 90.0, 20.0),
        ),
        thing(mail, ThingKind::Text, area(110.0, 10.0, 120.0, 20.0)),
        thing("Send", ThingKind::Control, area(10.0, 50.0, 60.0, 20.0)),
    ];
    let mut editor = Editor::new(sheet(400, 200, 1.0, things), letters());
    let words = does(&mut editor, put(Tool::Hide, named("the mail address")));
    assert!(!words.contains('@'));
    assert!(bounds(&editor, 1).x > 100.0);
    does(&mut editor, Order::Undo(1));
    does(&mut editor, put(Tool::Hide, At::Private));
    assert_eq!(count(&editor), 1);
    assert!(editor.list()[0].name == "Black out");
    // An arrow can point to the words.
    does(&mut editor, put(Tool::Arrow, named("the mail address")));
    assert!(ends(mark(&editor, 2)).1.x < 101.0);
}

/// The window tells one place for it, and the recognition saw it a little further to the right.
#[test]
fn hiding_covers_all_places_where_it_was_seen() {
    let mail = concat!("anna", "@", "example.org");
    let (told, seen) = (area(10.0, 10.0, 100.0, 20.0), area(30.0, 14.0, 110.0, 20.0));
    for at in [At::Private, named("the mail address"), named(mail)] {
        let things = vec![
            thing(mail, ThingKind::Text, told),
            thing(mail, ThingKind::Word { first: true }, seen),
        ];
        let mut editor = Editor::new(sheet(400, 200, 1.0, things), letters());
        does(&mut editor, put(Tool::Hide, at));
        assert_eq!(count(&editor), 1);
        let hidden = bounds(&editor, 1);
        assert_eq!(hidden.with(&told).with(&seen), hidden);
    }
}

/// "Nothing looks private" would be taken for a promise.
#[test]
fn nobody_hears_that_nothing_is_private_in_a_picture_that_was_not_read() {
    const WHY: &str = "Windows has no text recognition.";
    let mut editor = page(1.0);
    let mut unread = editor.now.sheet.clone();
    unread.about = Arc::new(About {
        unread: Some(WHY.into()),
        ..About::default()
    });
    unread = {
        let text = unread.as_text(&mut |_| "ground".into());
        Sheet::read(&text, &mut |_| Some(unread.ground.clone())).unwrap()
    };
    editor = Editor::new(unread, letters());
    for at in [At::Private, named("the mail address"), named("Mara")] {
        let says = refuses(&mut editor, put(Tool::Hide, at));
        assert!(
            says.contains("could not read") && says.ends_with(WHY),
            "{says}"
        );
    }
    // What the window itself told is there.
    does(&mut editor, put(Tool::Hide, named("Price 20")));
    does(&mut editor, put(Tool::Hide, At::Spot(Spot::TopRight)));
}

#[test]
fn nothing_private_is_said_and_not_guessed() {
    refuses(&mut page(1.0), put(Tool::Hide, At::Private));
    refuses(&mut page(1.0), put(Tool::Hide, At::Free));
}

#[test]
fn blur_is_warned_about_once() {
    let mut editor = page(1.0);
    let blur = |name| put_with(Tool::Hide, named(name), vec![Setting::Cover(Cover::Blur)]);
    assert!(does(&mut editor, blur("Save")).contains("read again"));
    assert!(!does(&mut editor, blur("Cancel")).contains("read again"));
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Hide, named("Save")));
    let squares = set(Which::Chosen, Setting::Cover(Cover::Squares));
    assert!(does(&mut editor, squares).contains("read again"));
}

#[test]
fn steps_count_on_by_themselves_and_cover_no_name() {
    for scale in SCALES {
        let mut editor = page(scale);
        let all = At::Each(vec![named("Price 20"), named("Save")]);
        assert_eq!(does(&mut editor, put(Tool::Steps, all)), "Steps 1 to 2");
        assert_eq!(
            does(&mut editor, put(Tool::Steps, named("Cancel"))),
            "Step 3 on Cancel"
        );
        let things = [PRICE, SAVE, CANCEL];
        for (number, thing) in (1..).zip(things) {
            let Kind::Step(center) = mark(&editor, number).kind else {
                panic!("no step");
            };
            assert_eq!(mark(&editor, number).style.number as usize, number);
            assert!(to_area(&at_scale(thing, scale), center) >= 14.9 * scale);
        }
        all_inside(&editor);
    }
}

#[test]
fn a_number_goes_on_from_where_somebody_wants() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Steps, named("Save")));
    does(&mut editor, set(Which::Chosen, Setting::Number(7)));
    does(&mut editor, put(Tool::Steps, named("Cancel")));
    assert_eq!(mark(&editor, 2).style.number, 8);
    does(&mut editor, Order::Undo(1));
    does(&mut editor, put(Tool::Steps, named("Cancel")));
    assert_eq!(mark(&editor, 2).style.number, 8);
    does(
        &mut editor,
        put_with(
            Tool::Steps,
            named("Price 20"),
            vec![Setting::Number(u32::MAX)],
        ),
    );
    does(&mut editor, put(Tool::Steps, At::Spot(Spot::Top)));
}

#[test]
fn a_magnifier_shows_it_bigger_beside_it() {
    for scale in SCALES {
        let mut editor = page(scale);
        does(&mut editor, put(Tool::Magnify, named("Save")));
        let Kind::Magnify { from, at } = mark(&editor, 1).kind else {
            panic!("no magnifier");
        };
        assert_eq!(from.with(&at_scale(SAVE, scale)), from);
        assert!(from.shared_with(&at).is_none());
        assert!(near(at.width / from.width, mark(&editor, 1).style.bigger));
        all_inside(&editor);
    }
    // All of the picture cannot be shown bigger beside itself.
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Magnify, At::Everything));
    all_inside(&editor);
}

#[test]
fn words_become_bars_and_pictures_boxes() {
    let things = vec![
        thing("Our cabin", ThingKind::Text, area(10.0, 10.0, 90.0, 20.0)),
        thing("", ThingKind::Image, area(10.0, 40.0, 90.0, 60.0)),
        thing("Book", ThingKind::Control, area(10.0, 120.0, 90.0, 30.0)),
        thing("", ThingKind::Control, area(10.0, 160.0, 90.0, 30.0)),
    ];
    let mut editor = Editor::new(sheet(400, 200, 1.0, things), letters());
    does(&mut editor, put(Tool::Simplify, At::Free));
    let Kind::Simplify { words, pictures } = &mark(&editor, 1).kind else {
        panic!("no bars");
    };
    assert_eq!((words.len(), pictures.len()), (2, 1));
    let without = put_with(
        Tool::Simplify,
        At::Everything,
        vec![Setting::PicturesToo(false)],
    );
    does(&mut editor, without);
    assert!(
        matches!(&mark(&editor, 2).kind, Kind::Simplify { pictures, .. } if pictures.is_empty())
    );
    refuses(&mut empty(), put(Tool::Simplify, At::Everything));
}

#[test]
fn a_line_lies_under_the_price() {
    for tool in [Tool::Line, Tool::Pen] {
        let mut editor = page(1.0);
        let at = At::Beside(Box::new(named("Price 20")), Side::Below);
        does(&mut editor, put(tool, at));
        let area = bounds(&editor, 1);
        assert!(area.y >= PRICE.bottom() && area.y < PRICE.bottom() + 8.0);
        assert!(near(area.width, PRICE.width));
    }
}

#[test]
fn words_that_do_not_fit_get_smaller_and_break() {
    let long = words(&"a very long sentence ".repeat(40));
    for (width, height) in [(300, 200), (60, 40), (2000, 20)] {
        let mut editor = Editor::new(sheet(width, height, 1.0, Vec::new()), letters());
        for tool in [Tool::Text, Tool::Bubble] {
            does(&mut editor, put_with(tool, At::Free, long.clone()));
        }
        for number in 1..=2 {
            let area = bounds(&editor, number);
            // So many words have no room in a tiny picture, not even in the smallest letters. Then one sees a part of them.
            let is_tiny = width.min(height) < 100;
            assert!(area.shared_with(&editor.picture()).is_some());
            assert!(is_tiny || is_inside(&editor, &area), "{area:?}");
            assert!(mark(&editor, number).style.size >= 6.0);
        }
    }
    let huge = words(&"a".repeat(1_000_000));
    refuses(&mut page(1.0), put_with(Tool::Text, At::Free, huge));
}

#[test]
fn words_that_nobody_said_can_still_be_seen() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Text, At::Free));
    assert!(!mark(&editor, 1).style.words.is_empty());
}

/// Every tool, every kind of place, every scale and odd sizes of a picture.
#[test]
fn nothing_ever_lands_outside_of_the_picture() {
    let corners = |width: f32, height: f32| {
        vec![
            thing(
                "One",
                ThingKind::Control,
                area(0.0, 0.0, width * 0.1, height * 0.1),
            ),
            thing(
                "Two",
                ThingKind::Text,
                area(width * 0.9, height * 0.9, width * 0.1, height * 0.1),
            ),
            thing(
                "Wide",
                ThingKind::Control,
                area(-50.0, height * 0.5, width + 100.0, 30.0),
            ),
            thing("All", ThingKind::Image, area(0.0, 0.0, width, height)),
        ]
    };
    let mut places = vec![
        At::Free,
        At::Everything,
        At::Point(point(-1e9, 1e9)),
        At::Area(area(-20.0, -20.0, 1e9, 1e9)),
        At::Area(area(5.0, 5.0, 0.0, 0.0)),
        At::Stroke(vec![point(-5.0, -5.0), point(1e7, 3.0)]),
        At::Between(Box::new(named("One")), Box::new(named("Two"))),
        At::FromTo(Box::new(named("One")), Box::new(named("Two"))),
        At::Beyond(Box::new(named("One")), Side::Below),
        At::Each(vec![named("One"), named("Two"), At::Spot(Spot::Middle)]),
    ];
    for name in ["One", "Two", "Wide", "All"] {
        places.push(named(name));
        for side in [Side::Left, Side::Right, Side::Above, Side::Below] {
            places.push(At::Beside(Box::new(named(name)), side));
        }
    }
    use Spot::*;
    let spots = [
        TopLeft,
        Top,
        TopRight,
        Left,
        Middle,
        Right,
        BottomLeft,
        Bottom,
        BottomRight,
    ];
    places.extend(spots.map(At::Spot));
    for (width, height) in [(800.0, 600.0), (150.0, 1000.0), (90.0, 90.0)] {
        for scale in SCALES {
            for tool in MARKS {
                for at in &places {
                    let things = corners(width, height);
                    let sheet = sheet(width as u32, height as u32, scale, things);
                    let mut editor = Editor::new(sheet, letters());
                    editor.carry_out(&put_with(tool, at.clone(), words("Hi")));
                    all_inside(&editor);
                }
            }
        }
    }
}

#[test]
fn a_tiny_picture_breaks_nothing() {
    for (width, height) in [(1, 1), (3, 200), (200, 2)] {
        for tool in Tool::ALL {
            for at in [At::Free, At::Everything, At::Point(point(0.0, 0.0))] {
                let mut editor = Editor::new(sheet(width, height, 2.0, Vec::new()), letters());
                editor.carry_out(&put_with(tool, at, words("Hi")));
                for number in 1..=count(&editor) {
                    let area = bounds(&editor, number).grown(0.5);
                    assert!(area.shared_with(&editor.picture()).is_some(), "{tool:?}");
                }
            }
        }
    }
}

#[test]
fn tools_that_leave_no_mark_do_what_they_are_for() {
    let mut editor = page(1.0);
    does(&mut editor, put(Tool::Area, named("Save")));
    assert_eq!(editor.chosen_part().len(), 1);
    assert_eq!(count(&editor), 0);
    refuses(&mut editor, put(Tool::MyStyles, At::Free));
}
