use super::super::{list, read, read_step, what_is_wrong, why_not};
use super::*;
use crate::ai::Step;
use crate::slides::{LONGEST_CELL, LONGEST_NUMBER, MOST_SLIDES, Presentation};

fn make(slides: Value) -> Value {
    json!({"do": "make_slides", "name": "Water", "slides": slides})
}

fn change(changes: Value) -> Value {
    json!({"do": "change_slides", "changes": changes})
}

#[track_caller]
fn order(step: &Value) -> Order {
    match read_step(step) {
        Some(Step::Slides(order)) => order,
        _ => panic!("{:?}", why_not(step)),
    }
}

/// The one slide of a step with this content.
#[track_caller]
fn slide_of(content: Value) -> Slide {
    let Order::Make(mut portion) = order(&make(json!([content]))) else {
        panic!("another step");
    };
    assert_eq!(portion.slides.len(), 1);
    portion.slides.remove(0)
}

fn full() -> Value {
    json!({
        "title": "t",
        "under": "u",
        "points": ["p", "q"],
        "picture": "newest",
        "notes": "n",
        "title_size": "larger",
        "text_size": "smaller",
    })
}

#[test]
fn a_whole_slide_is_understood() {
    let expected = Slide {
        title: "t".into(),
        under: "u".into(),
        points: vec!["p".into(), "q".into()],
        picture: Some(Picture::Newest),
        notes: "n".into(),
        title_size: Size::Larger,
        text_size: Size::Smaller,
        ..Slide::default()
    };
    assert!(slide_of(full()) == expected);
    let columns = slide_of(json!({
        "columns": [{"title": "a", "points": ["b"]}, {"title": "c", "points": []}],
    }));
    assert!(columns.columns[0].points == ["b"] && columns.columns[1].title == "c");
    let number = slide_of(json!({"number": {"value": "71 %", "about": "of the earth"}})).number;
    assert!(number.is_some_and(|it| it.value == "71 %" && it.about == "of the earth"));
    let table = slide_of(json!({"table": [["River", "Length"], ["Ganges", "2,525"]]})).table;
    assert_eq!(table, [["River", "Length"], ["Ganges", "2,525"]]);
}

#[test]
fn a_presentation_has_a_name_and_perhaps_a_look_an_app_and_more_to_come() {
    let step = json!({"do": "make_slides", "name": " Water \n pollution ", "slides": [{"title": "a"}], "look": "garden",
        "app": "Example", "more": true});
    let Order::Make(portion) = order(&step) else {
        panic!("another step");
    };
    assert_eq!(portion.name, "Water pollution");
    assert_eq!(portion.look, Some(Look::Garden));
    assert_eq!(portion.app.as_deref(), Some("Example"));
    assert!(portion.more);
    // Some models give every part, and leave empty or null what they do not mean.
    let step = json!({"do": "make_slides", "name": "a", "slides": [{"title": "a", "under": null}], "look": "", "app": "",
        "more": null});
    let Order::Make(portion) = order(&step) else {
        panic!("another step");
    };
    assert!(portion.look.is_none() && portion.app.is_none() && !portion.more);
    for name in [json!(null), json!(""), json!("Water")] {
        let Order::Read { name: read } = order(&json!({"do": "read_slides", "name": name})) else {
            panic!("another step");
        };
        assert_eq!(read.as_deref(), name.as_str().filter(|it| !it.is_empty()));
    }
}

/// The file gets its ending from openctrl.
#[test]
fn the_ending_in_a_name_is_left_out() {
    for (said, name) in [
        ("Water pollution.pptx", Some("Water pollution")),
        ("Budget.PPTX", Some("Budget")),
        ("Water.pptx.pptx", Some("Water")),
        (" Notes.ppt ", Some("Notes")),
        ("Version 2.0", Some("Version 2.0")),
        ("How to open a .pptx", Some("How to open a .pptx")),
        (".pptx", None),
    ] {
        let Order::Change(changes) = order(
            &json!({"do": "change_slides", "name": said, "save_as": said,
            "changes": [{"slide": 1, "what": "remove"}]}),
        ) else {
            panic!("another step");
        };
        assert_eq!(changes.name.as_deref(), name, "{said}");
        assert_eq!(changes.save_as.as_deref(), name, "{said}");
    }
}

/// The person sees no line in a title that is not there, and the AI cannot hide one. Joiners stay, because some scripts need them.
#[test]
fn a_text_is_taken_as_it_is_seen() {
    let slide = slide_of(json!({
        "title": " One\ntwo\u{200b}  three ",
        "points": ["a", "", " ", "क्\u{200d}ष"],
        "notes": "\nFirst  this.\r\n\nThen that. ",
    }));
    assert_eq!(slide.title, "One two three");
    assert_eq!(slide.points, ["a", "क्\u{200d}ष"]);
    assert_eq!(slide.notes, "First this.\n\nThen that.");
    // A number in a table is often no text, and an empty cell often nothing at all.
    let slide = slide_of(json!({"table": [["a", "b", "c"], [71, 2.5, null]]}));
    assert_eq!(slide.table[1], ["71", "2.5", ""]);
}

#[test]
fn what_is_empty_takes_something_away() {
    let empty = json!({
        "title": "", "under": "", "points": [], "columns": [], "number": {"value": "", "about": ""}, "table": [], "picture": "none",
        "notes": "", "title_size": "normal", "text_size": "",
    });
    let changes = json!([{"slide": 1, "what": "change", "with": empty}]);
    let Order::Change(Changes { name, mut all, .. }) = order(&change(changes)) else {
        panic!("another step");
    };
    assert_eq!(name, None);
    let Some(Change::Edit { slide: 1, with }) = all.pop() else {
        panic!("another change");
    };
    assert_eq!(with.len(), 10);
    let was = slide_of(full());
    assert!(was.with(with) == Slide::default());
    // What is not there stays.
    for nothing in [json!({"points": null, "title": "x"}), json!({"title": "x"})] {
        let changes = json!([{"slide": 1, "what": "change", "with": nothing}]);
        let Order::Change(changes) = order(&change(changes)) else {
            panic!("another step");
        };
        assert!(matches!(&changes.all[..], [Change::Edit { with, .. }] if with.len() == 1));
    }
}

#[test]
fn every_kind_of_change_is_understood() {
    let step = change(json!([
        {"slide": 3, "what": "change", "with": {"title_size": "larger"}},
        {"slide": 0, "what": "add_after", "with": {"title": "a"}},
        {"slide": 4, "what": "remove", "with": {}, "to": null},
        {"slide": 5, "what": "move_after", "to": 0},
    ]));
    let Order::Change(changes) = order(&step) else {
        panic!("another step");
    };
    let title = vec![Field::TitleSize(Size::Larger)];
    let new = Box::new(slide_of(json!({"title": "a"})));
    let expected = [
        Change::Edit {
            slide: 3,
            with: title,
        },
        Change::AddAfter { slide: 0, new },
        Change::Remove { slide: 4 },
        Change::MoveAfter { slide: 5, to: 0 },
    ];
    assert!(changes.all == expected);
}

/// By voice and over MCP it is the same sentence, and it names the slide and what to do.
#[track_caller]
fn refused(cases: &[(Value, &str)]) {
    for (step, says) in cases {
        assert!(read_step(step).is_none(), "{step}");
        let why = why_not(step).unwrap();
        assert!(why.contains(says), "{says}\n{why}");
        let mut numbered = step.clone();
        numbered["n"] = json!(3);
        assert!(read(3, &numbered.to_string()).is_none());
        let why_too = what_is_wrong(3, &numbered.to_string());
        assert!(why_too.contains(&why), "{why}\n{why_too}");
    }
}

#[test]
fn an_ai_hears_what_is_wrong_with_a_presentation() {
    let long = "a".repeat(201);
    let many = vec![json!({"title": "a"}); 11];
    refused(&[
        (
            json!({"do": "make_slides", "slides": [{"title": "a"}]}),
            "\"make_slides\" needs \"name\"",
        ),
        (
            json!({"do": "make_slides", "name": "a"}),
            "\"make_slides\" needs \"slides\"",
        ),
        (
            json!({"do": "make_slides", "name": long, "slides": [{"title": "a"}]}),
            "\"name\" has 201 letters, and at most 100 fit",
        ),
        (
            json!({"do": "make_slides", "name": "a", "slides": [{"title": "a"}], "look": "blue"}),
            "\"look\" has to be day, night, garden.",
        ),
        (
            json!({"do": "make_slides", "name": "a", "slides": [{"title": "a"}], "more": "yes"}),
            "\"more\" has to be true or false.",
        ),
        (
            json!({"do": "make_slides", "name": "a", "slides": [{"title": "a"}], "theme": "x"}),
            "\"make_slides\" has no \"theme\".",
        ),
        (make(json!([])), "1 to 10 slides, and here it is 0"),
        (
            make(json!(many)),
            "here it is 11. For more, set \"more\" to true",
        ),
        (make(json!("a")), "\"slides\" has to be a list."),
        (
            make(json!([{"title": "a"}, {"title": long}])),
            "Slide 2 of this step: the title has 201 letters, and at most 200 fit.",
        ),
        (
            make(json!([{}])),
            "Slide 1 of this step: there would be nothing to see on it.",
        ),
        (
            json!({"do": "read_slides", "name": 7.5, "slide": 2}),
            "\"read_slides\" has no \"slide\".",
        ),
    ]);
    // Only these three have such limits, and about a step that is understood there is nothing to say.
    assert_eq!(why_not(&json!({"do": "press"})), None);
    let again = what_is_wrong(4, &json!({"n": 3, "do": "read_slides"}).to_string());
    assert!(again.contains("Its \"n\" has to be 4."), "{again}");
}

/// Only the list of an AI that is asked by voice has numbers. Whoever hears no reason sends the very same step again.
#[test]
fn a_number_where_none_belongs_is_told() {
    for (step, name) in [
        (make(json!([{"title": "a"}])), "make_slides"),
        (
            change(json!([{"slide": 1, "what": "remove"}])),
            "change_slides",
        ),
        (json!({"do": "read_slides"}), "read_slides"),
    ] {
        let mut numbered = step.clone();
        numbered["n"] = json!(1);
        assert!(read_step(&step).is_some() && read_step(&numbered).is_none());
        assert!(read(1, &numbered.to_string()).is_some());
        let why = why_not(&numbered).unwrap();
        assert_eq!(why, format!("\"{name}\" has no \"n\"."));
    }
}

#[test]
fn an_ai_hears_what_is_wrong_with_a_slide() {
    refused(&[
        (
            make(json!(["a"])),
            "Slide 1 of this step: a slide has to be an object",
        ),
        (
            make(json!([{"title": "a", "layout": "x"}])),
            "a slide has no \"layout\".",
        ),
        (
            make(json!([{"title": ["a"]}])),
            "\"title\" has to be a text.",
        ),
        (
            make(json!([{"points": "a"}])),
            "\"points\" has to be a list.",
        ),
        (
            make(json!([{"points": [["a"]]}])),
            "a point has to be a text.",
        ),
        (
            make(json!([{"points": vec!["a"; 9]}])),
            "9 points in one list, and at most 8 fit",
        ),
        (
            make(json!([{"points": ["a"], "table": [["a"], ["b"]]}])),
            "there would be points and a table.",
        ),
        (
            make(json!([{"table": [["a", "b"], ["c"]]}])),
            "row 2 of the table has 1 cells",
        ),
        (
            make(json!([{"table": ["a"]}])),
            "a row of the table has to be a list.",
        ),
        (
            make(json!([{"number": "71"}])),
            "the number has to be an object with its parts.",
        ),
        (
            make(json!([{"number": {"about": "a"}}])),
            "the number needs \"value\"",
        ),
        (
            make(json!([{"columns": [{"title": "a", "points": []}]}])),
            "a slide has 2 or 3 columns, and here it is 1.",
        ),
        (
            make(json!([{"columns": [{"head": "a"}]}])),
            "a column has no \"head\".",
        ),
        (
            make(json!([{"title": "a", "picture": "sea.png"}])),
            "\"picture\" can only be \"newest\"",
        ),
        (
            make(json!([{"title": "a", "title_size": "huge"}])),
            "\"title_size\" has to be smaller, normal, larger.",
        ),
    ]);
}

#[test]
fn an_ai_hears_what_is_wrong_with_a_change() {
    let with = |with: Value| {
        change(
            json!([{"slide": 1, "what": "remove"}, {"slide": 2, "what": "change", "with": with}]),
        )
    };
    refused(&[
        (
            json!({"do": "change_slides"}),
            "\"change_slides\" needs \"changes\".",
        ),
        (change(json!([])), "at least one change"),
        (
            with(json!({})),
            "Change 2 of this step: \"change\" needs \"with\"",
        ),
        (
            with(json!({"notes": "a".repeat(3_001)})),
            "Change 2 of this step: the notes have 3001 letters",
        ),
        (
            change(json!([{"what": "remove"}])),
            "Change 1 of this step: it needs \"slide\"",
        ),
        (
            change(json!([{"slide": -1, "what": "remove"}])),
            "\"slide\" has to be a whole number",
        ),
        (
            change(json!([{"slide": 1, "what": "delete"}])),
            "\"what\" has to be change, add_after, remove, move_after.",
        ),
        (change(json!([{"slide": 1}])), "\"what\" has to be change"),
        (
            change(json!([{"slide": 1, "what": "move_after"}])),
            "\"move_after\" needs \"to\"",
        ),
        (
            change(json!([{"slide": 1, "what": "remove", "to": 2}])),
            "only \"move_after\" has \"to\".",
        ),
        (
            change(json!([{"slide": 1, "what": "remove", "with": {"title": "a"}}])),
            "only \"change\" and \"add_after\" have \"with\".",
        ),
        (
            change(json!([{"slide": 1, "what": "add_after", "with": {"notes": "a"}}])),
            "nothing to see",
        ),
        (
            change(json!([{"slide": 1, "what": "remove", "why": "a"}])),
            "it has no \"why\".",
        ),
    ]);
}

/// The person sees how far it is only if new slides come in portions, whichever step brings them.
#[test]
fn one_step_adds_no_more_slides_than_one_makes() {
    let add = json!({"slide": 1, "what": "add_after", "with": {"title": "a"}});
    let remove = |it: usize| json!({"slide": it, "what": "remove"});
    let adds = |many: usize| vec![add.clone(); many];
    let mut with_others = adds(MOST_AT_ONCE);
    with_others.extend((1..=150).map(remove));
    order(&change(json!(with_others)));
    with_others.push(add.clone());
    let all: Vec<_> = (1..=MOST_SLIDES + 1).map(remove).collect();
    refused(&[
        (
            change(json!(adds(11))),
            "One step adds at most 10 slides, and here it is 11. Send the others in another step.",
        ),
        (change(json!(with_others)), "here it is 11"),
        (
            change(json!(all)),
            "One step makes at most 200 changes, and here it is 201.",
        ),
    ]);
}

/// Whoever only learns them from a refusal has lost a round.
#[test]
fn every_limit_stands_in_the_description() {
    let steps = list(false, false, true);
    let steps = steps["items"]["anyOf"].as_array().unwrap();
    let steps = steps.iter().filter(|it| it.to_string().contains("slides"));
    let told: String = steps.map(Value::to_string).collect();
    for limit in [
        "At most 10 slides in one step",
        "up to 200",
        "at most 200 letters",
        "At most 8.",
        "2 or 3.",
        "At most 8 rows of 6 cells",
        "at most 3000 letters",
        "At most one of points, columns, number and table",
        "At most 10 of add_after in one step",
    ] {
        assert!(told.contains(limit), "{limit}");
    }
    assert_eq!(
        (MOST_AT_ONCE, MOST_SLIDES),
        (10, 200),
        "they stand in the text as well"
    );
    // So long that nobody reaches them by accident
    assert_eq!((LONGEST_NAME, LONGEST_CELL, LONGEST_NUMBER), (100, 100, 20));
    println!("{} letters with every request", told.chars().count());
    println!(
        "{} letters for one slide",
        slide(true, true).to_string().chars().count()
    );
}

/// What was hidden from the AI is put in there, so a text that is missing in the list would show a placeholder.
#[test]
fn every_text_that_the_ai_wrote_can_be_filled_in() {
    let slide = |n: usize| {
        let text = |it: usize| format!("text{n}_{it}");
        json!([
            {"title": text(1), "under": text(2), "points": [text(3), text(4)], "notes": text(5)},
            {"title": text(6), "columns": [{"title": text(7), "points": [text(8)]}, {"title": text(9), "points": []}]},
            {"title": text(10), "number": {"value": text(11), "about": text(12)}},
            {"title": text(13), "table": [[text(14), text(15)], [text(16), text(17)]]},
        ])
    };
    let of = |step: &Value| {
        let mut order = order(step);
        let texts = order.texts().into_iter().map(|it| it.clone());
        let mut texts: Vec<_> = texts.filter(|it| !it.is_empty()).collect();
        for text in order.texts() {
            *text = text.replace("text", "filled");
        }
        assert!(order.texts().iter().all(|it| !it.contains("text")));
        texts.sort();
        texts
    };
    let count = |step: &Value| step.to_string().matches("text").count();
    let mut made = make(slide(1));
    made["name"] = json!("text");
    made["app"] = json!("text");
    let all = slide(2);
    let changed = |it: usize, what: &str| json!({"slide": 1, "what": what, "with": all[it]});
    let changed: Vec<_> = (0..4)
        .flat_map(|it| [changed(it, "change"), changed(it, "add_after")])
        .collect();
    let mut changed = change(json!(changed));
    changed["name"] = json!("text");
    let read = json!({"do": "read_slides", "name": "text"});
    for step in [made, changed, read] {
        assert_eq!(of(&step).len(), count(&step), "{step}");
    }
}

/// An AI that has just read the slides writes them in the same way.
#[test]
fn what_is_kept_can_be_written_again() {
    for content in [
        json!({"title": "t", "under": "u", "points": ["p"], "notes": "a\nb", "text_size": "larger"}),
        json!({"title": "t", "columns": [{"title": "a", "points": ["b"]}, {"title": "c", "points": ["d"]}]}),
        json!({"title": "t", "number": {"value": "71 %", "about": "a"}}),
        json!({"title": "t", "table": [["a", "b"], ["c", ""]]}),
        json!({"title": "t", "picture": "newest"}),
    ] {
        let slide = slide_of(content.clone());
        assert_eq!(serde_json::to_value(&slide).unwrap(), content);
        let order = order(&make(json!([content])));
        let Order::Make(portion) = order else {
            panic!("another step");
        };
        assert!(Presentation::new(portion).slides == [slide]);
    }
}
