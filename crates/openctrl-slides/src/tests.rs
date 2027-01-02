//! Finished files, read again. What the real app says about them, no test can tell.

mod check;
mod looks;
pub mod reader;
pub(crate) mod samples;
mod shown;

use super::*;
use check::{Deck, check};
use openctrl_core::slides::look::{EMU, SHEET};
use openctrl_core::slides::{Column, Look, Number, Size};
use reader::{Node, Opened, open};
use samples::{ALL, ARABIC, ENGLISH, HINDI, RIVER};
use std::cell::RefCell;

fn river(name: &str) -> Option<PictureFile> {
    (name == RIVER).then(|| PictureFile {
        bytes: samples::river().unwrap(),
        about: String::new(),
    })
}

/// Every letter is as wide as the others here, so that the slides are the same on every computer.
pub fn made(presentation: &Presentation) -> Made {
    make(presentation, &Letters::none(), &river, &Signal::default()).unwrap()
}

fn read(made: &Made) -> Deck {
    let opened = open(&made.bytes).unwrap();
    check(&opened).unwrap_or_else(|faults| panic!("{faults:#?}"))
}

fn of_slides(slides: Vec<Slide>) -> Presentation {
    Presentation {
        name: "Test".into(),
        look: Look::Day,
        slides,
        ..Presentation::default()
    }
}

fn titled(title: &str) -> Slide {
    Slide {
        title: title.into(),
        ..Slide::default()
    }
}

fn with_points(points: &[String]) -> Slide {
    Slide {
        points: points.to_vec(),
        ..titled("Points")
    }
}

/// Every paragraph of a text, with its new lines.
fn paragraphs(node: &Node) -> Vec<String> {
    let text = |paragraph: &&Node| -> String {
        let children = paragraph.children.iter();
        let parts = children.filter_map(|it| match &*it.name {
            "a:br" => Some("\n"),
            _ => Some(&*it.child("a:t")?.text),
        });
        parts.collect()
    };
    node.named("a:p")
        .iter()
        .map(text)
        .filter(|it| !it.is_empty())
        .collect()
}

/// What stands on a slide above the foot, in the order in which it is read aloud.
fn seen(slide: &Node) -> Vec<String> {
    let is_foot = |shape: &Node| {
        let places = shape.named("p:ph");
        places
            .iter()
            .any(|it| matches!(it.get("type"), Some("ftr" | "sldNum")))
    };
    let shapes = slide.at(&["p:cSld", "p:spTree"]).unwrap().children.iter();
    shapes
        .filter(|it| !is_foot(it))
        .flat_map(paragraphs)
        .collect()
}

/// The same from the content, sorted, because heads of columns stand before all points.
fn said(slides: &[Slide]) -> Vec<String> {
    let mut slides = slides.to_vec();
    for slide in &mut slides {
        slide.notes.clear();
    }
    let texts = slides.iter_mut().flat_map(Slide::texts);
    sorted(
        texts
            .map(|it| it.clone())
            .filter(|it| !it.is_empty())
            .collect(),
    )
}

fn sorted(mut texts: Vec<String>) -> Vec<String> {
    texts.sort();
    texts
}

#[test]
fn every_layout_is_sound_in_every_language_and_color() {
    for texts in ALL {
        for look in Look::ALL {
            let presentation = texts.presentation(look);
            let made = made(&presentation);
            let deck = read(&made);
            let slides = deck.slides();
            assert_eq!(slides.len(), made.presentation.slides.len());
            for ((name, node), slide) in slides.iter().zip(&made.presentation.slides) {
                let found = sorted(seen(node));
                assert_eq!(found, said(std::slice::from_ref(slide)), "{name}");
            }
            let (colors, theme) = (look.colors(), &deck.nodes["ppt/theme/theme1.xml"]);
            for (name, color) in [
                ("a:dk1", colors.text),
                ("a:lt1", colors.ground),
                ("a:dk2", colors.quiet),
                ("a:lt2", colors.line),
                ("a:accent1", colors.strong),
            ] {
                let found = theme.named(name)[0].children[0].get("val");
                assert_eq!(found, Some(&*format!("{color:06X}")), "{look:?} {name}");
            }
            // All eight layouts, and each of them is used.
            let used: std::collections::BTreeSet<_> = slides
                .iter()
                .flat_map(|(name, _)| deck.linked(name, "slideLayout"))
                .collect();
            assert_eq!(used.len(), 8);
        }
    }
}

#[test]
fn nothing_is_lost_when_a_slide_becomes_two() {
    for texts in ALL {
        let mut presentation = texts.presentation(Look::Day);
        let slides = &mut presentation.slides;
        let long = slides.iter().position(|it| it.points.len() == 6).unwrap();
        for point in &mut slides[long].points {
            let twice = format!("{point} {point}");
            *point = twice
                .chars()
                .take(200)
                .collect::<String>()
                .trim()
                .to_owned();
        }
        let expected = slides[long].points.clone();
        let made = made(&presentation);
        assert_eq!(made.divided.len(), 1, "{}", texts.language);
        let Divided { slide, now } = made.divided[0].clone();
        assert_eq!((slide, *now.start()), (long + 1, long + 1));
        let parts = &made.presentation.slides[now.start() - 1..*now.end()];
        assert!(parts.len() > 1);
        assert!(parts.iter().all(|it| it.title == texts.long.0));
        let points: Vec<String> = parts.iter().flat_map(|it| it.points.clone()).collect();
        assert_eq!(points, expected);
        read(&made);
    }
}

#[test]
fn the_check_finds_what_is_wrong() {
    let made = made(&ENGLISH.presentation(Look::Day));
    let good = open(&made.bytes).unwrap();
    let (slide, theme) = ("ppt/slides/slide2.xml", "ppt/theme/theme1.xml");
    let links = "ppt/slides/_rels/slide2.xml.rels";
    for (part, from, to, fault) in [
        (
            theme,
            r#"<a:fontScheme name="openctrl">"#,
            "<a:fontScheme>",
            "a:fontScheme has no name",
        ),
        (
            theme,
            r#"<a:ea typeface=""/>"#,
            "",
            "lacks one of its three fonts",
        ),
        (slide, "</p:sp>", "", "is no XML"),
        (slide, "Where the dirt", "Where & the dirt", "is no XML"),
        (
            slide,
            r#"<p:cNvPr id="3""#,
            r#"<p:cNvPr id="2""#,
            "a number for a shape twice",
        ),
        (slide, r#"<p:ph idx="1"/>"#, r#"<p:ph idx="77"/>"#, "fills"),
        (slide, "<a:bodyPr/>", "", "a text consists of"),
        (
            "ppt/slides/slide6.xml",
            r#"<p:xfrm><a:off x=""#,
            r#"<p:xfrm><a:off x="9"#,
            "stands outside",
        ),
        ("ppt/slides/slide6.xml", "<a:tc>", "<a:tx>", "is no XML"),
        (
            "ppt/presentation.xml",
            r#"id="256""#,
            r#"id="255""#,
            "numbers for each slide",
        ),
        (
            "ppt/presentation.xml",
            r#"r:id="rId2""#,
            r#"r:id="rId99""#,
            "leads nowhere",
        ),
        (
            links,
            "slideLayout2.xml",
            "slideLayout9.xml",
            "which is not there",
        ),
        (
            links,
            "Target=",
            r#"TargetMode="External" Target="#,
            "leads to outside",
        ),
        (
            "[Content_Types].xml",
            "/ppt/slides/slide2.xml",
            "/ppt/slides/slide99.xml",
            "has no kind",
        ),
        (
            "ppt/notesMasters/_rels/notesMaster1.xml.rels",
            "theme2",
            "theme1",
            "share a theme",
        ),
    ] {
        let mut parts = good.parts.clone();
        let content = String::from_utf8(parts[part].clone()).unwrap();
        assert!(content.contains(from), "{part} has no {from}");
        parts.insert(part.into(), content.replacen(from, to, 1).into());
        let first = good.first.clone();
        let faults = check(&Opened { parts, first }).err().unwrap_or_default();
        let found = faults.iter().any(|it| it.contains(fault));
        assert!(found, "{fault}: {faults:#?}");
    }
    // Something in the middle of the file is another byte, and the end is missing.
    let mut bytes = made.bytes.clone();
    bytes[1000] ^= 1;
    assert!(open(&bytes).is_err());
    assert!(open(&made.bytes[..made.bytes.len() - 1]).is_err());
}

#[test]
fn any_number_of_slides_will_do() {
    let empty = made(&of_slides(Vec::new()));
    assert_eq!(read(&empty).slides().len(), 0);

    let one = made(&of_slides(vec![titled("One")]));
    assert_eq!(read(&one).slides().len(), 1);

    let number = |it: usize| with_points(&[format!("Point {it}")]);
    let many = made(&of_slides((1..=200).map(number).collect()));
    let deck = read(&many);
    let slides = deck.slides();
    assert_eq!(slides.len(), 200);
    for (number, (_, slide)) in (1..).zip(slides) {
        assert_eq!(
            seen(slide),
            ["Points".to_owned(), format!("Point {number}")]
        );
        let fields = slide.named("a:fld");
        assert_eq!(fields[0].get("type"), Some("slidenum"));
        assert_eq!(fields[0].child("a:t").unwrap().text, number.to_string());
    }
}

/// As much as the core allows, in letters that are as wide as a line is high, and without a single blank.
#[test]
fn the_longest_texts_have_room_too() {
    let line = "W".repeat(200);
    let (points, cell) = (vec![line.clone(); 8], "W".repeat(100));
    let full = |slide: Slide| Slide {
        title: line.clone(),
        under: line.clone(),
        notes: "W".repeat(3000),
        ..slide
    };
    let column = Column {
        title: line.clone(),
        points: points.clone(),
    };
    let slides = [
        full(Slide::default()),
        full(with_points(&points)),
        full(Slide {
            points,
            picture: Some(Picture::Kept(RIVER.into())),
            ..Slide::default()
        }),
        full(Slide {
            columns: vec![column; 3],
            ..Slide::default()
        }),
        full(Slide {
            number: Some(Number {
                value: "W".repeat(20),
                about: line.clone(),
            }),
            ..Slide::default()
        }),
        full(Slide {
            table: vec![vec![cell; 6]; 8],
            ..Slide::default()
        }),
    ];
    for letters in [Letters::none(), Letters::new()] {
        for size in [Size::Normal, Size::Larger, Size::Smaller] {
            let sized = |slide: &Slide| Slide {
                title_size: size,
                text_size: size,
                ..slide.clone()
            };
            let presentation = of_slides(slides.iter().map(sized).collect());
            let made = make(&presentation, &letters, &river, &Signal::default()).unwrap();
            let deck = read(&made);
            let found = deck.slides().into_iter().flat_map(|(_, it)| seen(it));
            let letters_of = |texts: Vec<String>| -> usize { texts.iter().map(String::len).sum() };
            assert!(letters_of(found.collect()) >= letters_of(said(&presentation.slides)));
        }
    }
}

#[test]
fn strange_signs_do_no_harm() {
    let strange = "<b>&amp; \"quote\" 'one' ]]> \u{0}\u{1}\u{b}\u{1b}\u{fffe} \u{1f469}\u{200d}\u{1f4bb} {x} $1 %s";
    let clean = "<b>&amp; \"quote\" 'one' ]]> \n \u{1f469}\u{200d}\u{1f4bb} {x} $1 %s";
    let slide = Slide {
        notes: strange.into(),
        picture: Some(Picture::Kept(RIVER.into())),
        ..titled(strange)
    };
    let table = Slide {
        table: vec![vec![strange.into(), String::new()]; 2],
        ..titled("\u{1}\u{2}")
    };
    let presentation = Presentation {
        name: strange.into(),
        ..of_slides(vec![slide, table])
    };
    let made = made(&presentation);
    let deck = read(&made);
    assert_eq!(seen(deck.slides()[0].1), [clean]);
    assert_eq!(seen(deck.slides()[1].1), [clean, clean]);
    let picture = deck.slides()[0].1.named("p:pic")[0];
    let about = picture.named("p:cNvPr")[0].get("descr").unwrap();
    assert_eq!(about, clean.replace('\n', " "));
    let title = &deck.nodes["docProps/core.xml"].children[0];
    assert_eq!(title.text, clean.replace('\n', " "));
}

#[test]
fn notes_stay_with_the_first_part_and_say_every_line() {
    let long = Slide {
        notes: "One.\n\nTwo & three.".into(),
        ..with_points(&vec!["a long point ".repeat(12).trim().to_owned(); 8])
    };
    let made = made(&of_slides(vec![long, titled("End")]));
    assert_eq!(made.divided.len(), 1);
    let deck = read(&made);
    let notes: Vec<_> = deck
        .slides()
        .iter()
        .map(|(name, _)| deck.linked(name, "notesSlide"))
        .collect();
    assert_eq!(notes.concat().len(), 1);
    let notes = &deck.nodes[notes[0][0]];
    assert_eq!(paragraphs(notes), ["One.", "Two & three."]);
    assert_eq!(
        notes.named("a:p").len(),
        3,
        "the empty line is there as well"
    );
}

/// What a screen reader, the outline and the sorting of slides in the app go by.
#[test]
fn everything_is_a_real_thing_of_the_app() {
    let made = made(&ENGLISH.presentation(Look::Night));
    let deck = read(&made);
    let places = |slide: &Node| -> Vec<String> {
        let places = slide.named("p:ph").into_iter();
        places
            .map(|it| it.get("type").unwrap_or("any").to_owned())
            .collect()
    };
    let slides: Vec<&Node> = deck.slides().into_iter().map(|(_, node)| node).collect();
    assert_eq!(places(slides[0]), ["ctrTitle", "subTitle"]);
    assert_eq!(places(slides[1]), ["title", "any", "ftr", "sldNum"]);
    assert_eq!(places(slides[2])[..3], ["title", "body", "body"]);
    assert_eq!(places(slides[5]), ["title", "tbl", "ftr", "sldNum"]);
    assert_eq!(places(slides[6]), ["title", "body", "pic", "ftr", "sldNum"]);
    let table = slides[5].named("a:tblPr")[0];
    assert_eq!(table.get("firstRow"), Some("1"));
    let picture = slides[6].named("p:pic")[0].named("p:cNvPr")[0];
    assert_eq!(picture.get("descr"), Some("The river above the village"));
    // The lines below heads are the only things outside of a place, and screen readers pass over them.
    for slide in &slides {
        let shapes = slide.named("p:sp").into_iter();
        for shape in shapes.filter(|it| it.named("p:ph").is_empty()) {
            assert_eq!(shape.named("adec:decorative")[0].get("val"), Some("1"));
        }
    }
}

#[test]
fn a_picture_is_there_once_and_is_asked_for_once() {
    let slide = |title| Slide {
        picture: Some(Picture::Kept(RIVER.into())),
        ..titled(title)
    };
    let asked = RefCell::new(0);
    let picture = |name: &str| {
        *asked.borrow_mut() += 1;
        river(name).map(|it| PictureFile {
            about: "A river\nwith trees".into(),
            ..it
        })
    };
    let presentation = of_slides(vec![slide("One"), slide("Two")]);
    let made = make(
        &presentation,
        &Letters::none(),
        &picture,
        &Signal::default(),
    )
    .unwrap();
    assert_eq!(*asked.borrow(), 1);
    let deck = read(&made);
    for (name, slide) in deck.slides() {
        assert_eq!(deck.linked(name, "image"), ["ppt/media/image1.png"]);
        let picture = slide.named("p:pic")[0];
        let about = picture.named("p:cNvPr")[0].get("descr");
        assert_eq!(about, Some("A river with trees"));
        // 800 by 600 in a place of 300 by 360: a part of the width goes, and nothing of the height.
        let cut = picture.named("a:srcRect")[0];
        assert_eq!(cut.get("l"), Some("18750"));
        assert_eq!(cut.get("t"), Some("0"));
    }
}

#[test]
fn stop_counts_between_two_slides() {
    let signal = Signal::default();
    // The pictures are read before the first slide is made.
    let picture = |name: &str| {
        signal.stop();
        river(name)
    };
    let slide = Slide {
        picture: Some(Picture::Kept(RIVER.into())),
        ..titled("One")
    };
    let halted = make(&of_slides(vec![slide]), &Letters::none(), &picture, &signal).err();
    assert_eq!(halted, Some(NotMade::Halted(Trouble::Stopped)));
    let paused = Signal::default();
    paused.pause();
    let halted = make(
        &of_slides(vec![titled("One")]),
        &Letters::none(),
        &river,
        &paused,
    )
    .err();
    assert_eq!(halted, Some(NotMade::Halted(Trouble::Paused)));
}

#[test]
fn what_cannot_be_made_says_which_slide_it_is() {
    let with = |picture: &str| Slide {
        picture: Some(Picture::Kept(picture.into())),
        ..titled("Picture")
    };
    let both = Slide {
        table: vec![vec!["a".into()], vec!["b".into()]],
        ..with_points(&["one".into()])
    };
    let one_column = Slide {
        columns: vec![Column {
            title: "Alone".into(),
            points: Vec::new(),
        }],
        ..titled("Columns")
    };
    let newest = Slide {
        picture: Some(Picture::Newest),
        ..titled("Newest")
    };
    let text = |_: &str| {
        Some(PictureFile {
            bytes: b"no picture".to_vec(),
            about: String::new(),
        })
    };
    let nothing = |_: &str| None;
    let error = |slide: Slide, picture: &dyn Fn(&str) -> Option<PictureFile>| {
        let presentation = of_slides(vec![titled("One"), slide]);
        let error = make(&presentation, &Letters::none(), picture, &Signal::default())
            .err()
            .unwrap();
        error.to_string()
    };
    for (slide, picture, says) in [
        (both, &nothing as &dyn Fn(&str) -> _, "points and a table"),
        (one_column, &nothing, "columns"),
        (with("gone"), &nothing, "picture cannot be read"),
        (with("text"), &text, "picture cannot be read"),
        (newest, &river, "picture cannot be read"),
    ] {
        let error = error(slide, picture);
        assert!(
            error.starts_with("Slide 2: ") && error.contains(says),
            "{error}"
        );
    }
}

/// A title that is nothing but a control character is no title, and nobody wants a slide without anything on it.
#[test]
fn a_slide_on_which_nobody_would_see_anything_is_refused() {
    for nothing in [
        "\u{7}",
        "\u{200b}\u{200b}",
        "\u{2060}\u{fe0f}\u{ad}",
        " \u{1}\n\u{feff} ",
    ] {
        let presentation = of_slides(vec![titled("One"), titled(nothing)]);
        let error = make(&presentation, &Letters::none(), &river, &Signal::default()).err();
        let error = error.map(|it| it.to_string()).unwrap_or_default();
        assert!(
            error.starts_with("Slide 2: there would be nothing"),
            "{nothing:?}: {error}"
        );
    }
    // Beside something else it only disappears.
    let slide = Slide {
        under: "\u{200b}".into(),
        columns: vec![
            Column::default(),
            Column {
                points: vec!["\u{7}".into()],
                ..Column::default()
            },
        ],
        ..titled("Two")
    };
    let made = made(&of_slides(vec![titled("One"), slide, titled("Three")]));
    assert_eq!(made.presentation.slides[1], titled("Two"));
    assert_eq!(seen(read(&made).slides()[1].1), ["Two"]);
}

#[test]
fn the_same_slides_give_the_same_file_without_a_person_or_a_time() {
    let presentation = HINDI.presentation(Look::Garden);
    let made = made(&presentation);
    assert_eq!(made.bytes, self::made(&presentation).bytes);
    let deck = read(&made);
    let about = &deck.nodes["docProps/core.xml"];
    let names: Vec<_> = about.children.iter().map(|it| &*it.name).collect();
    assert_eq!(names, ["dc:title"]);
    let app = &deck.nodes["docProps/app.xml"];
    let names: Vec<_> = app.children.iter().map(|it| &*it.name).collect();
    assert_eq!(names, ["Application", "Slides", "Notes"]);
}

/// The language decides how the app checks the spelling and how it reads the slides aloud.
#[test]
fn every_text_says_its_language_and_has_a_font_for_it() {
    for (texts, language, font) in [
        (ENGLISH, "en-US", "Arial"),
        (HINDI, "hi-IN", "Nirmala UI"),
        (samples::TAMIL, "ta-IN", "Nirmala UI"),
        (ARABIC, "ar-SA", "Arial"),
    ] {
        let made = made(&texts.presentation(Look::Day));
        let deck = read(&made);
        for (_, slide) in deck.slides() {
            for run in slide.named("a:r") {
                let text = &run.child("a:t").unwrap().text;
                let letters = text.chars().any(char::is_alphabetic);
                let is = run.child("a:rPr").unwrap().get("lang").unwrap();
                assert!(is == language || !letters, "{text}: {is}");
            }
        }
        let theme = &deck.nodes["ppt/theme/theme1.xml"];
        let fonts = theme.named("a:cs");
        assert!(fonts.iter().all(|it| it.get("typeface") == Some(font)));
    }
    // Two languages in one text: each has its own run, and only the one that the theme does not have names its font.
    let mixed = made(&of_slides(vec![titled("Water, जल, ماء")]));
    let deck = read(&mixed);
    let slide = deck.slides()[0].1;
    let runs: Vec<_> = slide
        .named("a:r")
        .iter()
        .map(|run| {
            let about = run.child("a:rPr").unwrap();
            let font = about.child("a:cs").and_then(|it| it.get("typeface"));
            (about.get("lang").unwrap(), font, about.get("spc"))
        })
        .collect();
    let (none, zero) = (None, Some("0"));
    assert_eq!(runs[0], ("en-US", none, zero));
    assert_eq!(runs[1].0, "hi-IN");
    assert_eq!(runs[2].0, "ar-SA");
    assert_eq!(
        (runs[1].2, runs[2].2),
        (zero, zero),
        "joined letters must not be torn"
    );
    assert!(runs[1].1.is_some() || runs[2].1.is_some());
}

/// For the next slide that somebody adds in the app.
#[test]
fn the_places_of_the_layouts_are_turned_around_as_well() {
    let boxes = |texts: &samples::Texts| -> Vec<Vec<[i64; 4]>> {
        let deck = read(&made(&texts.presentation(Look::Day)));
        let layouts = (1..=8).map(|nth| format!("ppt/slideLayouts/slideLayout{nth}.xml"));
        let parts = layouts.chain(["ppt/slideMasters/slideMaster1.xml".to_owned()]);
        let number = |it: &Node, key: &str| it.get(key).unwrap().parse().unwrap();
        let frame = |it: &Node| {
            let (begin, size) = (it.named("a:off")[0], it.named("a:ext")[0]);
            [
                number(begin, "x"),
                number(begin, "y"),
                number(size, "cx"),
                number(size, "cy"),
            ]
        };
        // The first one is the group around all of them.
        let frames = |part: String| {
            deck.nodes[&part]
                .named("a:xfrm")
                .into_iter()
                .skip(1)
                .map(frame)
                .collect()
        };
        parts.map(frames).collect()
    };
    let sheet = (SHEET.0 * EMU as f32) as i64;
    let turned = |[x, y, width, height]: [i64; 4]| [sheet - x - width, y, width, height];
    let (arabic, english) = (boxes(&ARABIC), boxes(&ENGLISH));
    for (nth, (arabic, english)) in (1..).zip(arabic.iter().zip(english)) {
        assert!(english.len() > 1, "{nth}");
        assert_eq!(
            *arabic,
            english.into_iter().map(turned).collect::<Vec<_>>(),
            "{nth}"
        );
    }
}

#[test]
fn what_is_read_from_the_right_is_turned_around() {
    let deck = read(&made(&ARABIC.presentation(Look::Day)));
    let of = |name: &str| &deck.nodes[name];
    assert_eq!(of("ppt/presentation.xml").get("rtl"), Some("1"));
    let master = of("ppt/slideMasters/slideMaster1.xml");
    let level = master.named("a:lvl1pPr");
    assert!(level.iter().all(|it| it.get("rtl") == Some("1")));
    let titles = master.named("p:titleStyle")[0].named("a:lvl1pPr");
    assert_eq!(titles[0].get("algn"), Some("r"));
    let slides = deck.slides();
    assert_eq!(slides[5].1.named("a:tblPr")[0].get("rtl"), Some("1"));
    // The picture is on the left.
    let picture = slides[6].1.named("p:pic")[0].named("a:off")[0];
    assert_eq!(picture.get("x"), Some("0"));

    // One sentence in English among them is read from the left.
    let mixed = Presentation {
        slides: vec![
            titled("تلوث المياه في القرى"),
            with_points(&["تلوث المياه".to_owned(), "Water".to_owned()]),
        ],
        ..of_slides(Vec::new())
    };
    let deck = read(&made(&mixed));
    let slide = deck.slides()[1].1;
    let sides: Vec<_> = slide
        .named("a:pPr")
        .iter()
        .map(|it| (it.get("rtl"), it.get("algn")))
        .collect();
    assert_eq!(
        sides,
        [(Some("0"), Some("l")); 3],
        "the title, the second point, and the name of the presentation"
    );
}
