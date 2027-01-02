use super::*;
use serde_json::json;
use std::collections::HashSet;

fn slide(title: &str) -> Slide {
    Slide {
        title: title.into(),
        ..Slide::default()
    }
}

fn presentation(titles: &[&str]) -> Presentation {
    Presentation {
        name: "Water".into(),
        look: Look::Night,
        slides: titles.iter().map(|it| slide(it)).collect(),
        ..Presentation::default()
    }
}

fn add(slide: usize, title: &str) -> Change {
    let new = Box::new(self::slide(title));
    Change::AddAfter { slide, new }
}

fn edit(slide: usize, with: impl IntoIterator<Item = Field>) -> Change {
    let with = with.into_iter().collect();
    Change::Edit { slide, with }
}

fn remove(slide: usize) -> Change {
    Change::Remove { slide }
}

fn after(slide: usize, to: usize) -> Change {
    Change::MoveAfter { slide, to }
}

/// The titles afterwards, parted by spaces.
fn titles(presentation: &Presentation) -> String {
    let titles: Vec<_> = presentation.slides.iter().map(|it| &*it.title).collect();
    titles.join(" ")
}

#[track_caller]
fn becomes(changes: &[Change], expected: &str) {
    let changed = presentation(&["1", "2", "3", "4", "5"]).changed(changes);
    assert_eq!(titles(&changed.unwrap()), expected);
}

#[track_caller]
fn is_refused(changes: &[Change], why: &str) {
    let before = presentation(&["1", "2", "3"]);
    assert_eq!(before.changed(changes).unwrap_err(), why);
    assert_eq!(titles(&before), "1 2 3");
}

#[test]
fn a_slide_is_changed_added_taken_out_and_moved() {
    becomes(&[edit(3, [Field::Title("x".into())])], "1 2 x 4 5");
    becomes(&[add(2, "a")], "1 2 a 3 4 5");
    becomes(&[add(0, "a")], "a 1 2 3 4 5");
    becomes(&[add(5, "a")], "1 2 3 4 5 a");
    becomes(&[remove(1), remove(5)], "2 3 4");
    becomes(&[after(5, 1)], "1 5 2 3 4");
    becomes(&[after(1, 5)], "2 3 4 5 1");
    becomes(&[after(3, 0)], "3 1 2 4 5");
    becomes(&[after(3, 3)], "1 2 3 4 5");
    becomes(&[after(3, 2)], "1 2 3 4 5");
    becomes(&[], "1 2 3 4 5");
}

/// Nobody who writes such a list has to count along.
#[test]
fn a_number_is_always_the_one_from_before_the_list() {
    becomes(&[remove(1), remove(2), remove(3)], "4 5");
    becomes(&[add(1, "a"), remove(3)], "1 a 2 4 5");
    becomes(
        &[after(5, 0), edit(5, [Field::Title("x".into())])],
        "x 1 2 3 4",
    );
    becomes(&[after(1, 4), add(1, "a"), remove(4)], "2 3 1 a 5");
    // One takes the place of another.
    becomes(&[remove(4), add(4, "a")], "1 2 3 a 5");
    becomes(&[remove(4), after(1, 4)], "2 3 1 5");
}

#[test]
fn what_comes_to_the_same_place_stands_in_the_order_of_the_list() {
    becomes(&[add(2, "a"), add(2, "b"), add(2, "c")], "1 2 a b c 3 4 5");
    becomes(&[add(0, "a"), add(0, "b")], "a b 1 2 3 4 5");
    becomes(&[after(5, 2), add(2, "a")], "1 2 5 a 3 4");
    // What belongs behind 5 goes there, and the next one behind both.
    becomes(&[after(5, 2), add(5, "a"), add(2, "b")], "1 2 5 a b 3 4");
    // Each behind the other: the last one counts.
    becomes(&[after(2, 1), after(1, 2)], "2 1 3 4 5");
    becomes(&[after(5, 2), after(2, 5)], "1 5 2 3 4");
    becomes(
        &[after(3, 1), add(1, "a"), after(4, 3), after(1, 4)],
        "3 4 1 a 2 5",
    );
}

/// What was put behind a slide goes along with it, so it does not matter which of the two stands first in the list.
#[test]
fn two_changes_mean_the_same_in_both_orders() {
    becomes(&[add(2, "x"), after(2, 5)], "1 3 4 5 2 x");
    becomes(&[after(2, 5), add(2, "x")], "1 3 4 5 2 x");
    becomes(&[after(4, 3), after(5, 4), after(3, 0)], "3 4 5 1 2");
    let before = presentation(&["1", "2", "3", "4", "5"]);
    // To the same place they come in the order of the list, one slide moves to the last place that it was given, and of two slides
    // that go behind each other one has to go first.
    let is_clear = |one: &Change, other: &Change| match (one, other) {
        (Change::AddAfter { slide: one, .. }, Change::AddAfter { slide: other, .. }) => {
            one != other
        }
        (Change::AddAfter { slide, .. }, Change::MoveAfter { to, .. })
        | (Change::MoveAfter { to, .. }, Change::AddAfter { slide, .. }) => slide != to,
        (
            Change::MoveAfter { slide: one, to },
            Change::MoveAfter {
                slide: other,
                to: others,
            },
        ) => one != other && to != others && !(one == others && other == to),
        _ => true,
    };
    let mut all: Vec<_> = (0..=5).map(|it| add(it, "x")).collect();
    all.extend((1..=5).map(remove));
    all.extend((1..=5).flat_map(|it| (0..=5).map(move |to| after(it, to))));
    for one in &all {
        for other in all.iter().filter(|other| is_clear(one, other)) {
            let first = before.changed(&[one.clone(), other.clone()]);
            let second = before.changed(&[other.clone(), one.clone()]);
            if let (Ok(first), Ok(second)) = (first, second) {
                assert_eq!(titles(&first), titles(&second));
            }
        }
    }
}

/// What the last change has moved stands behind its new neighbor, with nothing between them but what the same list has put there.
fn stands_right_behind(now: &Presentation, list: &[Change]) -> bool {
    let Some((Change::MoveAfter { slide, to }, before)) = list.split_last() else {
        return true;
    };
    let place = |number: usize| {
        let title = number.to_string();
        now.slides.iter().position(|it| it.title == title)
    };
    let first = match (to, place(*to)) {
        (0, _) => 0,
        (_, Some(at)) => at + 1,
        (_, None) => return true, // it was taken out
    };
    let is_put = |it: &Slide| {
        let moved = |change: &Change| matches!(change, Change::MoveAfter { slide, .. } if slide.to_string() == it.title);
        it.title == "new" || before.iter().any(moved)
    };
    let at = place(*slide).unwrap();
    slide == to || first <= at && now.slides[first..at].iter().all(is_put)
}

/// Every list of three changes on three slides.
#[test]
fn nothing_is_lost_and_nothing_comes_twice() {
    let mut all: Vec<_> = (0..=3).map(|it| add(it, "new")).collect();
    all.extend((1..=3).map(remove));
    all.extend((1..=3).flat_map(|it| (0..=3).map(move |to| after(it, to))));
    let before = presentation(&["1", "2", "3"]);
    let mut refused = 0;
    for first in &all {
        for second in &all {
            for third in &all {
                let list = [first.clone(), second.clone(), third.clone()];
                let count = |is: fn(&Change) -> bool| list.iter().filter(|it| is(it)).count();
                let added = count(|it| matches!(it, Change::AddAfter { .. }));
                let removed = count(|it| matches!(it, Change::Remove { .. }));
                let Ok(now) = before.changed(&list) else {
                    refused += 1;
                    continue;
                };
                let old: Vec<_> = now.slides.iter().filter(|it| it.title != "new").collect();
                let different: HashSet<_> = old.iter().map(|it| &it.title).collect();
                assert_eq!(different.len(), old.len());
                assert_eq!(old.len(), 3 - removed);
                assert_eq!(now.slides.len(), old.len() + added);
                assert!(stands_right_behind(&now, &list), "{}", titles(&now));
            }
        }
    }
    assert!(refused > 0 && refused < all.len().pow(3) / 2, "{refused}");
}

#[test]
fn an_empty_field_goes_away_and_the_others_stay() {
    let full = Slide {
        under: "below".into(),
        points: vec!["one".into(), "two".into()],
        notes: "say this".into(),
        picture: Some(Picture::Newest),
        title_size: Size::Larger,
        ..slide("title")
    };
    let before = Presentation {
        slides: vec![full.clone()],
        ..presentation(&[])
    };
    let now = before.changed(&[edit(
        1,
        [
            Field::Under(String::new()),
            Field::Points(vec![]),
            Field::Picture(None),
        ],
    )]);
    let expected = Slide {
        notes: "say this".into(),
        title_size: Size::Larger,
        ..slide("title")
    };
    assert!(now.unwrap().slides == [expected]);
    // A table instead of the points, in any order
    let table = Field::Table(vec![vec!["a".into()], vec!["b".into()]]);
    let away = [Field::Points(vec![]), Field::Picture(None)];
    for changes in [
        vec![edit(1, away.clone()), edit(1, [table.clone()])],
        vec![edit(1, [table.clone()]), edit(1, away)],
    ] {
        let now = before.changed(&changes).unwrap();
        assert!(now.slides[0].points.is_empty() && now.slides[0].table.len() == 2);
    }
}

#[test]
fn a_list_that_cannot_be_done_changes_nothing() {
    let missing = "Slide 12 does not exist, there are 3.";
    for change in [
        edit(12, [Field::Title("x".into())]),
        add(12, "a"),
        remove(12),
        after(12, 1),
        after(1, 12),
    ] {
        is_refused(&[remove(2), change], missing);
    }
    let one = presentation(&["1"]).changed(&[remove(2)]);
    assert_eq!(one.unwrap_err(), "Slide 2 does not exist, there is 1.");
    let none = "There is no slide 0. The first one has the number 1.";
    for change in [edit(0, []), remove(0), after(0, 2)] {
        is_refused(&[change], none);
    }
    let gone = "Slide 2 was taken out earlier in this step, so nothing more can be done with it.";
    for change in [edit(2, []), remove(2), after(2, 1)] {
        is_refused(&[remove(2), change], gone);
    }
    is_refused(
        &[remove(1), remove(2), remove(3)],
        "Nothing would be left of it. A presentation needs at least one slide.",
    );
    is_refused(
        &[edit(3, [Field::Title(String::new())])],
        "Slide 3: there would be nothing to see on it. Give it at least a title.",
    );
}

#[test]
fn a_presentation_grows_in_portions_up_to_its_limit() {
    let portion = |many: usize, look| Portion {
        name: "Water".into(),
        slides: vec![slide("x"); many],
        look,
        ..Portion::default()
    };
    let mut now = Presentation::new(portion(10, Some(Look::Garden)));
    for _ in 0..19 {
        now = now.goes_on(portion(10, None)).unwrap();
    }
    assert_eq!((now.slides.len(), now.look), (200, Look::Garden));
    let why = now.goes_on(portion(5, None)).unwrap_err();
    assert!(why.contains("205") && why.contains("at most 200"), "{why}");
    let why = now.changed(&[add(7, "a")]).unwrap_err();
    assert!(why.contains("201"), "{why}");
    // One more is fine if another one goes.
    assert!(now.changed(&[add(7, "a"), remove(8)]).is_ok());
    let other = Presentation::new(portion(1, None));
    assert_eq!(other.look, Look::Day);
    let other = other.goes_on(portion(1, Some(Look::Night))).unwrap();
    assert_eq!((other.slides.len(), other.look), (2, Look::Night));
}

fn letters(many: usize) -> String {
    "ä".repeat(many)
}

fn table(rows: usize, cells: usize) -> Vec<Vec<String>> {
    vec![vec![letters(100); cells]; rows]
}

#[test]
fn what_just_fits_is_fine() {
    let points = || vec![letters(200); 8];
    let column = || Column {
        title: letters(200),
        points: points(),
    };
    for field in [
        Field::Title(letters(200)),
        Field::Under(letters(200)),
        Field::Points(points()),
        Field::Columns(vec![column(), column()]),
        Field::Columns(vec![column(), column(), column()]),
        Field::Number(Some(Number {
            value: letters(20),
            about: letters(200),
        })),
        Field::Table(table(8, 6)),
        Field::Table(table(2, 1)),
        Field::Notes(letters(3_000)),
        Field::Columns(vec![]),
        Field::Table(vec![]),
        Field::Number(None),
        Field::Picture(Some(Picture::Newest)),
        Field::TextSize(Size::Larger),
    ] {
        assert_eq!(field.fits(), Ok(()));
    }
}

/// The AI hears what is too much, how much fits, and what it can do.
#[test]
fn what_is_too_much_is_refused_with_its_limit() {
    let column = |points: usize| Column {
        title: letters(3),
        points: vec![letters(3); points],
    };
    let mut crooked = table(3, 4);
    crooked[1].pop();
    for (field, says) in [
        (Field::Title(letters(201)), vec!["the title", "201", "200"]),
        (
            Field::Under(letters(300)),
            vec!["below the title", "300", "200"],
        ),
        (
            Field::Points(vec![letters(1); 9]),
            vec!["9 points", "at most 8", "another slide"],
        ),
        (
            Field::Points(vec![letters(1), letters(260)]),
            vec!["point 2", "260", "200", "shorter"],
        ),
        (
            Field::Columns(vec![column(1)]),
            vec!["2 or 3 columns", "it is 1"],
        ),
        (
            Field::Columns(vec![column(1); 4]),
            vec!["2 or 3 columns", "it is 4"],
        ),
        (
            Field::Columns(vec![column(1), column(9)]),
            vec!["9 points", "at most 8"],
        ),
        (
            Field::Number(Some(Number {
                value: letters(21),
                about: letters(1),
            })),
            vec!["big number", "21", "20"],
        ),
        (
            Field::Number(Some(Number {
                value: letters(1),
                about: letters(201),
            })),
            vec!["beside the number", "201"],
        ),
        (
            Field::Table(table(9, 2)),
            vec!["9 rows", "8 rows", "Divide"],
        ),
        (Field::Table(table(3, 7)), vec!["7 columns", "6 columns"]),
        (Field::Table(table(1, 3)), vec!["only its head"]),
        (Field::Table(crooked), vec!["row 2", "3 cells", "has 4"]),
        (
            Field::Table(vec![vec![letters(101)], vec![letters(1)]]),
            vec!["a cell", "101", "100"],
        ),
        (Field::Notes(letters(3_001)), vec!["notes", "3001", "3000"]),
    ] {
        let why = field.fits().unwrap_err();
        for it in says {
            assert!(why.contains(it), "{it}: {why}");
        }
        assert!(why.ends_with('.'), "{why}");
    }
}

#[test]
fn only_what_has_room_together_stands_on_one_slide() {
    let points = || Field::Points(vec!["a".into()]);
    let table = || Field::Table(vec![vec!["a".into()], vec!["b".into()]]);
    let column = || Column {
        title: "a".into(),
        points: vec![],
    };
    let columns = || Field::Columns(vec![Column::default(), column()]);
    let number = || {
        Field::Number(Some(Number {
            value: "1".into(),
            about: String::new(),
        }))
    };
    let picture = || Field::Picture(Some(Picture::Newest));
    let title = || Field::Title("a".into());
    for fields in [
        vec![title()],
        vec![points()],
        vec![picture()],
        vec![Field::Under("a".into())],
        vec![title(), points(), picture()],
        vec![title(), table()],
        vec![title(), columns()],
        vec![number()],
    ] {
        assert_eq!(Slide::default().with(fields).goes_together(), Ok(()));
    }
    for (fields, says) in [
        (vec![points(), table()], ["points and a table", "Only one"]),
        (
            vec![columns(), number()],
            ["columns and a big number", "Only one"],
        ),
        (
            vec![picture(), table()],
            ["a picture and a table", "of its own"],
        ),
        (
            vec![picture(), number()],
            ["a picture and a big number", "own"],
        ),
        (vec![], ["nothing to see", "a title"]),
        (
            vec![Field::Notes("a".into())],
            ["nothing to see", "a title"],
        ),
    ] {
        let why = Slide::default().with(fields).goes_together().unwrap_err();
        assert!(says.iter().all(|it| why.contains(it)), "{says:?}: {why}");
    }
}

/// Such a slide would stay empty, and the next change would be refused because of it.
#[test]
fn what_has_no_letters_is_not_there() {
    let blank = || vec![String::new(), " ".into()];
    let table = || Field::Table(vec![blank(), blank()]);
    let columns = || {
        let column = Column {
            title: " ".into(),
            points: blank(),
        };
        Field::Columns(vec![column, Column::default()])
    };
    let number = || Field::Number(Some(Number::default()));
    for field in [
        Field::Title(" \n".into()),
        Field::Under(" ".into()),
        Field::Points(blank()),
        columns(),
        number(),
        table(),
    ] {
        let why = Slide::default().with([field]).goes_together().unwrap_err();
        assert!(why.contains("nothing to see"), "{why}");
    }
    let points = Field::Points(vec!["a".into()]);
    for empty in [columns(), number(), table()] {
        let slide = Slide::default().with([points.clone(), empty]);
        assert_eq!(slide.goes_together(), Ok(()));
    }
    let why = Field::Table(vec![vec![], vec![]]).fits().unwrap_err();
    assert!(why.contains("no cell"), "{why}");
}

/// With the same names as in the steps, and the next version of openctrl can read it.
#[test]
fn a_presentation_is_kept_as_plain_text() {
    let mut full = presentation(&["1", "2"]);
    full.slides[0] = Slide {
        points: vec!["a".into()],
        picture: Some(Picture::Kept("blue".into())),
        text_size: Size::Smaller,
        ..slide("1")
    };
    full.slides[1].number = Some(Number {
        value: "71 %".into(),
        about: "of the earth".into(),
    });
    let written = serde_json::to_value(&full).unwrap();
    let expected = json!({
        "name": "Water",
        "look": "night",
        "slides": [
            {"title": "1", "points": ["a"], "picture": {"kept": "blue"}, "text_size": "smaller"},
            {"title": "2", "number": {"value": "71 %", "about": "of the earth"}},
        ],
    });
    assert_eq!(written, expected);
    assert!(serde_json::from_value::<Presentation>(written).unwrap() == full);
    // An older one without a field, and one with a field from a later version
    let other = json!({"name": "a", "slides": [{"title": "b", "sound": 7}]});
    let other: Presentation = serde_json::from_value(other).unwrap();
    assert_eq!((titles(&other).as_str(), other.look), ("b", Look::Day));
}

/// A part of a longer slide is as small as the others. It stays like that until somebody changes what was found for it.
#[test]
fn a_part_of_a_longer_slide_keeps_its_size_until_it_gets_another_content() {
    let text = Setting {
        step: -2,
        form: Form::Tight,
    };
    let part = Slide {
        points: vec!["a".into()],
        taken: Some(Taken {
            title: Some(-1),
            text: Some(text),
            widths: vec![140.0, 420.5],
        }),
        ..slide("1")
    };
    let now = |field: Field| {
        let taken = part.clone().with([field]).taken.expect("it stays a part");
        let step = taken.text.map(|it| it.step);
        (taken.title, step, taken.widths.is_empty())
    };
    assert_eq!(now(Field::Notes("b".into())), (Some(-1), Some(-2), false));
    assert_eq!(now(Field::Under("b".into())), (Some(-1), Some(-2), false));
    assert_eq!(now(Field::Title("b".into())), (None, Some(-2), false));
    assert_eq!(now(Field::Points(vec![])), (Some(-1), None, true));
    assert_eq!(now(Field::Table(vec![])), (Some(-1), None, true));
    // Smaller than what everybody sees, and not than what it would be alone.
    let smaller = Field::TextSize(Size::Smaller);
    assert_eq!(now(smaller.clone()), (Some(-1), Some(-3), true));
    let larger = Field::TitleSize(Size::Larger);
    assert_eq!(now(larger), (Some(0), Some(-2), false));
    let and_back = [smaller, Field::TextSize(Size::Normal)];
    let taken = part.clone().with(and_back).taken;
    assert_eq!(taken.and_then(|it| it.text), Some(text));

    let written = serde_json::to_value(&part).unwrap();
    let expected =
        json!({"title": -1, "text": {"step": -2, "form": "tight"}, "widths": [140.0, 420.5]});
    assert_eq!(written["taken"], expected);
    assert!(serde_json::from_value::<Slide>(written).unwrap() == part);
}

#[test]
fn the_ai_hears_what_became_several_slides() {
    let told = |slide, now| Divided { slide, now }.to_string();
    assert_eq!(
        told(4, 4..=5),
        "Slide 4 was too long and became slides 4 and 5."
    );
    assert_eq!(
        told(7, 8..=10),
        "Slide 7 was too long and became slides 8 to 10."
    );
}

/// What is printed for a developer may end in a log.
#[test]
fn nothing_of_the_content_is_printed() {
    let full = presentation(&["private"]);
    let portion = Portion {
        name: "private".into(),
        slides: full.slides.clone(),
        ..Portion::default()
    };
    let change = Order::Change(Changes {
        name: Some("private".into()),
        all: vec![add(1, "private")],
        save_as: Some("private".into()),
        stays_closed: false,
    });
    let read = Order::Read {
        name: Some("private".into()),
    };
    let printed = format!(
        "{full:?} {:?} {:?} {change:?} {read:?}",
        full.slides,
        Order::Make(portion)
    );
    assert!(!printed.contains("private"), "{printed}");
}
