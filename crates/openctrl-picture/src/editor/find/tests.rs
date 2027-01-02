use super::*;

const PICTURE: Area = Area {
    x: 0.0,
    y: 0.0,
    width: 800.0,
    height: 600.0,
};

fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

fn thing(name: &str, kind: ThingKind, area: Area) -> Thing {
    Thing {
        name: name.into(),
        kind,
        area,
    }
}

fn button(name: &str, x: f32, y: f32) -> Thing {
    thing(name, ThingKind::Control, area(x, y, 80.0, 24.0))
}

/// A line of recognized words. Each letter is 10 wide and 20 high.
fn line(text: &str, x: f32, y: f32) -> Vec<Thing> {
    let mut at = x;
    let mut words = Vec::new();
    for word in text.split(' ') {
        let width = word.chars().count() as f32 * 10.0;
        let first = words.is_empty();
        words.push(thing(
            word,
            ThingKind::Word { first },
            area(at, y, width, 20.0),
        ));
        at += width + 10.0;
    }
    words
}

fn found(said: &str, things: &[Thing]) -> Vec<String> {
    let found = named(said, things, &PICTURE);
    found.into_iter().map(|one| one.name).collect()
}

#[test]
fn the_whole_name_counts_more_than_its_beginning() {
    let things = [button("Save as…", 10.0, 10.0), button("Save", 200.0, 10.0)];
    assert_eq!(found("save", &things), ["Save"]);
    assert_eq!(found("Save as", &things), ["Save as…"]);
    assert_eq!(found("the save button", &things), ["Save"]);
    assert_eq!(found("delete", &things), [""; 0]);
}

#[test]
fn the_beginning_is_enough() {
    let things = [
        button("Your mail address", 10.0, 10.0),
        button("Book", 10.0, 50.0),
    ];
    assert_eq!(found("your mail", &things), ["Your mail address"]);
    assert_eq!(found("mail address", &things), ["Your mail address"]);
    // Inside of a word is no beginning.
    assert_eq!(found("you", &things), [""; 0]);
}

#[test]
fn a_button_and_the_words_on_it_are_found_once() {
    let on_it = area(20.0, 14.0, 40.0, 16.0);
    let things = [
        thing("Save", ThingKind::Text, on_it),
        button("Save", 10.0, 10.0),
        thing("Save", ThingKind::Word { first: true }, on_it),
    ];
    let found = named("save", &things, &PICTURE);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].area, things[1].area);
}

#[test]
fn two_of_the_same_are_both_found_as_a_person_reads() {
    let things = [
        button("Save", 300.0, 304.0),
        button("Save", 10.0, 300.0),
        button("Save", 500.0, 20.0),
    ];
    let found = named("save", &things, &PICTURE);
    let places: Vec<f32> = found.iter().map(|one| one.area.x).collect();
    assert_eq!(places, [500.0, 10.0, 300.0]);
}

#[test]
fn recognized_words_that_follow_each_other_are_one_place() {
    let mut things = line("Please pay the total amount now", 10.0, 10.0);
    things.extend(line("The total is below", 10.0, 40.0));
    let found = named("total amount", &things, &PICTURE);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "total amount");
    assert_eq!(found[0].area, area(160.0, 10.0, 120.0, 20.0));
    assert_eq!(named("total", &things, &PICTURE).len(), 2);
}

#[test]
fn a_name_goes_on_in_the_next_line() {
    let mut things = line("We sent the delivery", 10.0, 10.0);
    things.extend(line("note yesterday", 10.0, 34.0));
    let found = named("delivery note", &things, &PICTURE);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].lines.len(), 2);
    assert!(found[0].area.height > 40.0);
}

#[test]
fn what_was_heard_a_little_wrong_is_found_last() {
    let things = [button("Cancel", 10.0, 10.0), button("Checkout", 10.0, 50.0)];
    assert_eq!(found("cansel", &things), ["Cancel"]);
    assert_eq!(found("check out", &things), ["Checkout"]);
    let words = line("Your invoice number", 10.0, 10.0);
    assert_eq!(found("invoise", &words), ["invoice"]);
    let both = [button("Cancel", 10.0, 10.0), button("Cansel", 10.0, 50.0)];
    assert_eq!(found("cansel", &both), ["Cansel"]);
}

#[test]
fn indian_scripts_are_found() {
    let things = [button("रद्द करें", 10.0, 10.0), button("सहेजें", 10.0, 50.0)];
    assert_eq!(found("सहेजें", &things), ["सहेजें"]);
    assert_eq!(found("रद्द", &things), ["रद्द करें"]);
}

#[test]
fn what_lies_outside_or_has_no_name_is_never_found() {
    let things = [
        button("Save", 900.0, 10.0),
        button("Save", -200.0, 10.0),
        button("", 10.0, 10.0),
        button("…", 10.0, 50.0),
    ];
    assert_eq!(found("save", &things), [""; 0]);
    assert_eq!(found("", &things), [""; 0]);
    assert_eq!(found("…", &things), [""; 0]);
}

#[test]
fn only_what_the_picture_shows_of_it_counts() {
    let found = named("save", &[button("Save", 760.0, 10.0)], &PICTURE);
    assert_eq!(found[0].area, area(760.0, 10.0, 40.0, 24.0));
}

#[test]
fn a_long_text_has_its_lines() {
    let text = "a word of text ".repeat(20);
    let things = [thing(&text, ThingKind::Text, area(0.0, 0.0, 400.0, 100.0))];
    let found = &named(&text, &things, &PICTURE)[0];
    assert!((4..=7).contains(&found.lines.len()), "{:?}", found.lines);
    let short = [thing("Total", ThingKind::Text, area(0.0, 0.0, 400.0, 20.0))];
    assert_eq!(named("total", &short, &PICTURE)[0].lines.len(), 1);
}

/// Speech to text writes what was said in the letters of that language, and the window shows it in others.
#[test]
fn a_name_is_found_by_its_sound_in_other_letters() {
    let things = [
        button("Save", 10.0, 10.0),
        button("Cancel", 200.0, 10.0),
        button("Download report", 10.0, 50.0),
        button("सेटिंग", 200.0, 50.0),
    ];
    for (said, name) in [
        ("सेव", "Save"),
        ("सेव बटन", "Save"),
        ("சேவ்", "Save"),
        ("சேவ் பட்டன்", "Save"),
        ("कैंसिल", "Cancel"),
        ("கேன்சல்", "Cancel"),
        ("डाउनलोड", "Download report"),
        ("डाउनलोड रिपोर्ट", "Download report"),
        ("setting", "सेटिंग"),
    ] {
        assert_eq!(found(said, &things), [name], "{said}");
    }
    for said in ["प्रिंट", "पानी", "एक", "அச்சிடு", "sofa", "seven"]
    {
        assert_eq!(found(said, &things), [""; 0], "{said}");
    }
    // In what is written on the picture, and the person says which one is meant.
    let words = line("Price list and price tag", 10.0, 90.0);
    assert_eq!(found("प्राइस", &words).len(), 2);
    // What stands there in the same letters counts first.
    let both = [button("Save", 10.0, 10.0), button("सेव", 200.0, 10.0)];
    assert_eq!(found("सेव", &both), ["सेव"]);
}
