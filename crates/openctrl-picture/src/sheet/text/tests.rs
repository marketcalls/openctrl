use super::*;
use crate::draw::samples::{area, at, colorful, every_kind, letters, paper, styled};
use crate::mark::{MarkId, Shadow, Style};
use crate::sheet::{
    Background, Border, Caption, Curl, Edges, Filter, Light, Replaced, Slant, Spotlight, ThingKind,
    Watermark, WholeShadow,
};
use crate::testing::{Beside, comes_back};
use crate::{Editor, Painter};
use openctrl_core::editor::{
    Align, Behind, BubbleForm, Color, Corner, Count, Cover, Dashes, Direction, EdgeForm,
    FilterKind, Form, Side, Sides, Symbol, Tip, Tool,
};

/// Everything that can be on one at the same time.
fn full() -> Sheet {
    let mut marks = every_kind(300.0, 200.0);
    marks[1].turned = 12.5;
    marks[2].group = Some(4);
    marks[3].group = Some(4);
    marks[4].fixed = true;
    marks.reverse();
    let thing = |name: &str, kind| Thing {
        name: name.into(),
        kind,
        area: area(10.25, 20.0, 60.5, 14.0),
    };
    Sheet {
        ground: Arc::new(colorful(300, 200, 7)),
        scale: 1.25,
        things: Arc::new([
            thing("Save", ThingKind::Control),
            thing("सहेजें \"now\"\n\\", ThingKind::Text),
            thing("", ThingKind::Image),
            thing("Total", ThingKind::Word { first: true }),
            thing("4200", ThingKind::Word { first: false }),
        ]),
        marks: marks.into_iter().map(Arc::new).collect(),
        whole: whole(),
        about: Arc::new(About {
            app: "Browser".into(),
            title: "Our cabin".into(),
            taken: [2027, 6, 12, 10, 42, 7],
            unread: None,
        }),
    }
}

fn whole() -> Whole {
    Whole {
        shadow: Some(WholeShadow::default()),
        border: Some(Border::default()),
        edges: Some(Edges {
            form: EdgeForm::Zigzag,
            sides: Sides::Bottom,
            size: 9.0,
        }),
        caption: Some(Caption {
            words: "The lake in June".into(),
            ..Caption::default()
        }),
        slant: Some(Slant {
            to: Side::Left,
            much: 0.3,
        }),
        curl: Some(Curl {
            corner: Corner::TopLeft,
            size: 0.2,
        }),
        light: Some(Light {
            brightness: 0.1,
            contrast: -0.2,
            colorful: 0.7,
            tone: -1.0,
        }),
        filter: Some(Filter {
            kind: FilterKind::Pencil,
            strength: 0.5,
        }),
        replaced: Some(Replaced {
            only_in: Some(area(1.0, 2.0, 3.0, 4.0)),
            ..Replaced::default()
        }),
        spotlight: Some(Spotlight {
            area: area(40.0, 50.0, 60.0, 70.0),
            ..Spotlight::default()
        }),
        watermark: Some(Watermark {
            picture: Some(SharedPicture(Arc::new(paper(20, 10, Color::GREEN)))),
            ..Watermark::default()
        }),
        background: Some(Background::default()),
    }
}

#[test]
fn every_mark_and_every_effect_comes_back() {
    let sheet = full();
    // Nobody adds a tool or an effect and forgets this test.
    let has = |tool| sheet.marks.iter().any(|mark| mark.kind.tool() == tool);
    let tools = Tool::ALL.into_iter();
    let missing: Vec<_> = tools
        .filter(|it| (it.leaves_a_mark() || *it == Tool::Area) && !has(*it))
        .collect();
    assert_eq!(missing, []);
    let Whole {
        shadow: Some(_),
        border: Some(_),
        edges: Some(_),
        caption: Some(_),
        slant: Some(_),
        curl: Some(_),
        light: Some(_),
        filter: Some(_),
        replaced: Some(_),
        spotlight: Some(_),
        watermark: Some(_),
        background: Some(_),
    } = &sheet.whole
    else {
        panic!("one is missing");
    };
    comes_back(&sheet);
    let empty = Sheet {
        marks: Vec::new(),
        whole: Whole::default(),
        things: Arc::new([]),
        ..sheet
    };
    comes_back(&empty);
}

/// A style that differs from the usual one in everything.
fn odd_style() -> Style {
    Style {
        color: Color(1, 2, 3),
        inside: Some(Color(4, 5, 6)),
        edge: Some(Color(255, 0, 128)),
        edge_width: 1.1,
        width: 0.3,
        line: Dashes::Dots,
        start: Tip::Dot,
        end: Tip::Flat,
        start_size: 7.7,
        end_size: 1e-7,
        see_through: 0.333_333_34,
        curved: true,
        smooth: false,
        square_tip: true,
        follows_text: false,
        shadow: Some(Shadow {
            direction: Direction::Around,
            color: Color::BLUE,
            soft: 16_777_216.0,
            distance: f32::MIN_POSITIVE,
        }),
        form: Form::Drop,
        bubble: BubbleForm::ArrowBox,
        grows: false,
        symbol: Symbol::Own("Our sign".into()),
        words: "a\u{0}b\r\n\u{1f642} \u{202e}x".into(),
        font: Some("A font".into()),
        bold: true,
        italic: true,
        underlined: true,
        align: Align::Right,
        size: 99.9,
        line_space: 0.8,
        count: Count::Capitals,
        number: u32::MAX,
        number_color: Color(9, 9, 9),
        bigger: 3.25,
        cover: Cover::Squares,
        strength: 1.0 / 3.0,
        alike: 100.0,
        everywhere: true,
        behind: Behind::Empty,
        soft_edge: -0.0,
        colors_from_picture: false,
        pictures_too: false,
    }
}

#[test]
fn every_setting_comes_back_to_the_last_bit() {
    let mut sheet = full();
    sheet.marks = vec![Arc::new(Mark {
        id: MarkId(u32::MAX),
        kind: Kind::Pen(vec![at(0.1, 1.0 / 3.0), at(-1_234.567_9, 65_500.004)]),
        style: odd_style(),
        turned: 359.999_97,
        group: Some(u32::MAX),
        fixed: true,
    })];
    comes_back(&sheet);
    for symbol in [Symbol::Check, Symbol::ThumbDown] {
        sheet.marks = vec![Arc::new(styled(1, Kind::Step(at(1.0, 1.0)), |style| {
            style.symbol = symbol;
        }))];
        comes_back(&sheet);
    }
}

/// So an old file can always be read. If this test fails, see the top of `text.rs`. It uses nothing that the design can change, such as
/// the usual style of a tool.
#[test]
fn a_text_of_this_version_stays_as_it_is() {
    let arrow = Kind::Arrow {
        from: at(1.5, 2.0),
        to: at(30.0, 40.0),
        bend: None,
    };
    let piece = Kind::Piece {
        pixels: Arc::new(paper(4, 3, Color::BLUE)),
        area: area(5.0, 6.0, 4.0, 3.0),
        things: Some(Arc::new([Thing {
            name: "Lake".into(),
            kind: ThingKind::Word { first: true },
            area: area(0.5, 1.0, 3.0, 1.5),
        }])),
    };
    let mark = |id, kind, group| {
        Arc::new(Mark {
            id: MarkId(id),
            kind,
            style: odd_style(),
            turned: 0.0,
            group,
            fixed: false,
        })
    };
    let sheet = Sheet {
        marks: vec![mark(3, arrow, None), mark(7, piece, Some(1))],
        whole: Whole {
            watermark: Some(Watermark {
                words: "Draft".into(),
                picture: whole().watermark.and_then(|it| it.picture),
                corner: Corner::BottomRight,
                see_through: 0.25,
                size: 18.0,
            }),
            light: whole().light,
            ..Whole::default()
        },
        things: full().things[3..].into(),
        ..full()
    };
    assert_eq!(
        comes_back(&sheet),
        include_str!("tests/two.json").trim_end()
    );
}

/// Nobody knows then what stands on a part, and that is not the same as no words.
#[test]
fn a_text_of_the_first_version_can_still_be_read() {
    let mut beside = Beside::default();
    beside.write(&full());
    let sheet = beside.read(include_str!("tests/one.json")).unwrap();
    assert!(matches!(
        sheet.marks[1].kind,
        Kind::Piece { things: None, .. }
    ));
    assert!(sheet.has_an_unread_part());
    comes_back(&sheet);
}

#[test]
fn a_text_that_was_cut_off_anywhere_is_an_error() {
    let mut beside = Beside::default();
    let text = beside.write(&full());
    for end in (0..text.len()).filter(|end| text.is_char_boundary(*end)) {
        assert_eq!(beside.read(&text[..end]).err(), Some(NotRead::Broken));
    }
}

/// Whatever happens to it: it is an error, or a sheet that can be drawn and edited.
#[test]
fn a_damaged_text_never_ends_the_app() {
    let mut beside = Beside::default();
    let mut sheet = full();
    sheet.ground = Arc::new(colorful(60, 40, 7));
    sheet.marks.retain(|mark| mark.id.0 % 2 == 0);
    let text = beside.write(&sheet).into_bytes();
    let mut dice = crate::draw::samples::Dice(5);
    let mut read = 0;
    for _ in 0..3_000 {
        let mut damaged = text.clone();
        for _ in 0..=dice.below(2) {
            let place = dice.below(text.len() as u32) as usize;
            damaged[place] = b"0123456789.,-:e\"[]{} nt\xc3"[dice.below(24) as usize];
        }
        let Ok(damaged) = String::from_utf8(damaged) else {
            continue;
        };
        if let Ok(sheet) = beside.read(&damaged) {
            read += 1;
            if read % 8 == 0 {
                let editor = Editor::new(sheet, letters());
                editor.readable();
                Painter::new(letters()).draw(editor.sheet(), 1.0);
            }
        }
    }
    assert!(read > 100, "{read} of them could still be read");
}

#[test]
fn what_is_wrong_is_found() {
    let mut beside = Beside::default();
    let text = beside.write(&full());
    for (from, to) in [
        ("\"ground\":\"p1\"", "\"ground\":\"p99\""),
        ("\"ground\":\"p1\"", "\"ground\":\"../p3\""),
        ("\"pixels\":\"p2\"", "\"pixels\":null"),
        ("\"watermark\":\"p3\"", "\"watermark\":\"p98\""),
        ("\"scale\":1.25", "\"scale\":0"),
        ("\"scale\":1.25", "\"scale\":-1.25"),
        ("\"scale\":1.25", "\"scale\":1e300"),
        ("\"turned\":12.5", "\"turned\":1e39"),
        ("\"turned\":12.5", "\"turned\":null"),
        ("\"id\":2", "\"id\":3"),
        ("\"fixed\":true", "\"fixed\":true,\"glows\":true"),
        ("\"openctrl_picture\":2", "\"openctrl_picture\":\"2\""),
        ("\"openctrl_picture\":2,", ""),
    ] {
        let wrong = text.replacen(from, to, 1);
        assert_ne!(wrong, text, "{from}");
        assert_eq!(beside.read(&wrong).err(), Some(NotRead::Broken), "{to}");
    }
    for nothing in ["", " ", "{}", "[]", "null", "a picture"] {
        assert_eq!(beside.read(nothing).err(), Some(NotRead::Broken));
    }
    let long = format!("{}{text}", " ".repeat(LONGEST));
    assert_eq!(beside.read(&long).err(), Some(NotRead::Broken));
}

/// It would lose what it does not know with the next change.
#[test]
fn an_older_openctrl_leaves_a_newer_text_alone() {
    let mut beside = Beside::default();
    let text = beside.write(&full());
    let newer = text.replacen("\"openctrl_picture\":2", "\"openctrl_picture\":3", 1);
    let newer = newer.replacen("\"fixed\":true", "\"fixed\":true,\"glows\":true", 1);
    assert_eq!(beside.read(&newer).err(), Some(NotRead::Newer));
}

#[test]
fn a_number_that_is_none_costs_only_what_it_belongs_to() {
    let mut sheet = full();
    let all = sheet.marks.len();
    for (number, odd) in [f32::NAN, f32::INFINITY, -1e30].into_iter().enumerate() {
        let id = 100 + number as u32;
        let nowhere = styled(id, Kind::Step(at(odd, 1.0)), |_| {});
        sheet.marks.insert(number * 3, Arc::new(nowhere));
    }
    let mut beside = Beside::default();
    let text = beside.write(&sheet);
    let back = beside.read(&text).unwrap();
    assert_eq!(back.marks.len(), all);
    assert_eq!(back.whole.edges, sheet.whole.edges);
}

/// Or what it hides would be there again the next day.
#[test]
fn a_mark_that_hides_something_never_gets_lost_by_an_odd_setting() {
    let mut sheet = full();
    let hides = |mark: &Mark| matches!(mark.kind.tool(), Tool::Hide | Tool::Simplify);
    let all = sheet.marks.iter().filter(|it| hides(it)).count();
    assert!(all > 0);
    for mark in &mut sheet.marks {
        let mark = Arc::make_mut(mark);
        if hides(mark) {
            mark.style.strength = f32::NAN;
            mark.style.soft_edge = f32::INFINITY;
        }
    }
    let mut beside = Beside::default();
    let text = beside.write(&sheet);
    let back = beside.read(&text).unwrap();
    for (mark, was) in back.marks.iter().zip(&sheet.marks) {
        assert_eq!((mark.id, &mark.kind), (was.id, &was.kind));
        assert_eq!(mark.style.cover, was.style.cover);
    }
    assert_eq!(back.marks.iter().filter(|it| hides(it)).count(), all);
}

/// A PNG keeps colors that are not darkened by what one sees through, and the editor has them darkened. The way there and back may
/// change none of them.
#[test]
fn a_picture_that_one_sees_through_comes_back_from_its_file() {
    let mut picture = Pixmap::new(256, 256).unwrap();
    for (index, pixel) in picture.pixels_mut().iter_mut().enumerate() {
        let (alpha, color) = ((index / 256) as u8, (index % 256) as u8);
        let color = color.min(alpha);
        *pixel = tiny_skia::PremultipliedColorU8::from_rgba(color, 0, alpha, alpha).unwrap();
    }
    let file = crate::file::png(&picture, 2.0).unwrap();
    assert_eq!(crate::file::read(&file).unwrap().data(), picture.data());
}
