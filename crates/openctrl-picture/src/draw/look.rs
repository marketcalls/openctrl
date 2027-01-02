//! Pictures to look at, because no test can say whether something is beautiful. They go into the folder that `LOOK` names:
//!
//! `LOOK=/some/folder cargo test -p openctrl-picture look:: -- --ignored`

use super::samples::{area, at, fill, mark, paper, sheet, styled};
use super::{Letters, Painter};
use crate::mark::{Kind, Mark, Shadow, Style};
use openctrl_core::editor::{
    BubbleForm, Color, Count, Cover, Dashes, Direction, Form, Symbol, Tip, Tool,
};
use std::time::Instant;
use tiny_skia::Pixmap;

const PAPER: Color = Color(250, 249, 245);

fn keep(picture: &Pixmap, name: &str) {
    let Some(folder) = std::env::var_os("LOOK") else {
        println!("LOOK names no folder, so {name} is not kept");
        return;
    };
    let path = std::path::Path::new(&folder).join(format!("{name}.png"));
    let bytes = picture.encode_png().expect("a picture can be written");
    std::fs::write(path, bytes).expect("the folder can be written to");
}

fn drawn(ground: Pixmap, scale: f32, marks: Vec<Mark>, name: &str) {
    let mut painter = Painter::new(Letters::new());
    let start = Instant::now();
    let picture = painter.draw(&sheet(ground, scale, marks), 1.0);
    println!("{name}: {:?}", start.elapsed());
    keep(&picture, name);
}

/// A page that looks like one, with words of no one.
fn page(width: u32, height: u32, scale: f32, letters: &Letters) -> Pixmap {
    let mut picture = paper(width, height, PAPER);
    let to = |points: f32| points * scale;
    fill(
        &mut picture,
        area(0.0, 0.0, width as f32, to(44.0)),
        Color::WHITE,
    );
    fill(
        &mut picture,
        area(to(26.0), to(70.0), to(300.0), to(150.0)),
        Color(111, 144, 148),
    );
    fill(
        &mut picture,
        area(to(80.0), to(130.0), to(70.0), to(60.0)),
        Color(140, 62, 44),
    );
    fill(
        &mut picture,
        area(to(95.0), to(150.0), to(18.0), to(18.0)),
        Color(255, 200, 90),
    );
    let lines = [
        ("Lakeside cabins", 26.0, 12.0, 15.0, true),
        ("Heron cabin", 26.0, 240.0, 24.0, true),
        ("On the north shore, sleeps two", 26.0, 276.0, 14.0, false),
        ("186 a night", 26.0, 320.0, 24.0, true),
        ("From 12 June to 14 June", 360.0, 80.0, 14.0, false),
        ("Your mail: mara at the lake", 360.0, 120.0, 14.0, false),
        (
            "The boat is free in the morning.",
            360.0,
            160.0,
            14.0,
            false,
        ),
        (
            "Bring warm clothes, also in summer.",
            360.0,
            182.0,
            14.0,
            false,
        ),
    ];
    for (words, x, y, size, bold) in lines {
        let style = Style {
            size,
            bold,
            color: Color(32, 48, 50),
            ..Style::of(Tool::Text)
        };
        letters.write(&mut picture, words, &style, at(to(x), to(y)), scale);
    }
    picture
}

#[test]
#[ignore = "only for looking at"]
fn letters() {
    let start = Instant::now();
    let letters = Letters::new();
    println!("fonts: {:?}", start.elapsed());
    let mut picture = paper(1500, 950, PAPER);
    let lines = [
        "Click here to go on, 1 2 3",
        "नमस्ते, कृपया यहाँ क्लिक करें",
        "இங்கே அழுத்தவும்",
        "ఇక్కడ నొక్కండి ಇಲ್ಲಿ ಒತ್ತಿ",
        "ഇവിടെ അമർത്തുക এখানে চাপুন",
        "અહીં દબાવો ਇੱਥੇ ਦਬਾਓ",
        "اضغط هنا לחץ כאן",
        "ここを押す 여기를 누르세요 กดที่นี่",
        "Good 👍 👩‍💻 🇮🇳 ❤️ 1️⃣",
    ];
    for (column, edge) in [(0u8, None), (1, None), (2, Some(Color::AMBER))] {
        for (row, words) in (0u8..).zip(lines) {
            let style = Style {
                size: 17.0,
                bold: column > 0,
                italic: column == 2,
                underlined: column == 2,
                edge,
                edge_width: 1.5,
                color: Color::INK,
                ..Style::of(Tool::Text)
            };
            let place = at(
                20.0 + 490.0 * f32::from(column),
                20.0 + 100.0 * f32::from(row),
            );
            let start = Instant::now();
            letters.write(&mut picture, words, &style, place, 2.0);
            println!("{words}: {:?}", start.elapsed());
        }
    }
    keep(&picture, "letters");
}

#[test]
#[ignore = "only for looking at"]
fn symbols() {
    use Symbol::*;
    let all = [
        Check,
        Cross,
        Question,
        Exclamation,
        Plus,
        Minus,
        Info,
        Warning,
        Star,
        Heart,
        Smile,
        Clock,
        Pointer,
        Hand,
        ThumbUp,
        ThumbDown,
        Pin,
        Flag,
        Lamp,
        Lock,
        Fire,
        Eye,
    ];
    let colors = Color::OFFERED;
    let mut marks = Vec::new();
    for (at, symbol) in all.iter().enumerate() {
        let (x, y) = (
            (at % 8) as f32 * 120.0 + 20.0,
            (at / 8) as f32 * 120.0 + 20.0,
        );
        marks.push(styled(
            at as u32,
            Kind::Symbol(area(x, y, 96.0, 96.0)),
            |style| {
                style.symbol = symbol.clone();
                style.color = colors[at % 5];
            },
        ));
        // The size of a button.
        let (x, y) = (at as f32 * 42.0 + 20.0, 400.0);
        marks.push(styled(
            100 + at as u32,
            Kind::Symbol(area(x, y, 28.0, 28.0)),
            |style| {
                style.symbol = symbol.clone();
                style.color = Color::INK;
            },
        ));
        let place = area(x, y + 50.0, 32.0, 32.0);
        marks.push(styled(200 + at as u32, Kind::Symbol(place), |style| {
            style.symbol = symbol.clone();
            style.color = Color::AMBER;
            style.edge = Some(Color::INK);
            style.edge_width = 1.0;
            style.shadow = Some(Shadow::default());
        }));
    }
    drawn(paper(1000, 520, PAPER), 1.0, marks, "symbols");
}

#[test]
#[ignore = "only for looking at"]
fn bubbles() {
    let mut marks = Vec::new();
    for (place, form) in BubbleForm::ALL.into_iter().enumerate() {
        let (x, y) = (
            (place % 4) as f32 * 360.0 + 60.0,
            (place / 4) as f32 * 260.0 + 40.0,
        );
        let tips = [(-20.0, 180.0), (250.0, 170.0), (290.0, 20.0), (40.0, 190.0)];
        let tip = tips[place % 4];
        let bubble = Kind::Bubble {
            area: area(x + 20.0, y, 200.0, 80.0),
            tip: at(x + tip.0, y + tip.1),
        };
        marks.push(styled(place as u32, bubble, |style| {
            style.bubble = form;
            style.words = "Free until\nFriday".to_owned();
            if place % 2 == 1 {
                style.color = Color::WHITE;
                style.inside = Some(Color::OFFERED[place / 2 % 4]);
                style.edge = None;
                style.shadow = Some(Shadow::default());
            }
        }));
    }
    drawn(paper(1460, 820, PAPER), 2.0, marks, "bubbles");
}

#[test]
#[ignore = "only for looking at"]
fn lines() {
    let mut marks = Vec::new();
    let tips = [Tip::Plain, Tip::Flat, Tip::Head, Tip::Dot];
    for place in 0..24usize {
        let (x, y) = (
            (place % 6) as f32 * 200.0 + 40.0,
            (place / 6) as f32 * 120.0 + 40.0,
        );
        let line = Kind::Arrow {
            from: at(x, y + 70.0),
            to: at(x + 130.0, y),
            bend: None,
        };
        marks.push(styled(place as u32, line, |style| {
            style.color = Color::OFFERED[place % 5];
            style.start = tips[place / 4 % 4];
            style.end = tips[(place + 2) % 4];
            style.curved = place % 3 == 1;
            style.line = [Dashes::Full, Dashes::Dashes, Dashes::Dots][place / 6 % 3];
            style.width = [3.0, 5.0, 8.0][place % 3];
            style.see_through = if place >= 18 { 0.5 } else { 0.0 };
            style.shadow = (place >= 18).then(|| Shadow {
                direction: Direction::BottomRight,
                distance: 6.0,
                ..Shadow::default()
            });
        }));
    }
    let wave = |x: f32, y: f32| {
        (0..90)
            .map(|step| {
                let step = step as f32;
                let shake = (step * 2.7).sin() * 2.0;
                at(x + step * 2.5, y + (step / 7.0).sin() * 26.0 + shake)
            })
            .collect::<Vec<_>>()
    };
    for place in 0..4usize {
        let pen = Kind::Pen(wave(40.0 + place as f32 * 290.0, 560.0));
        marks.push(styled(50 + place as u32, pen, |style| {
            style.smooth = place != 1;
            style.square_tip = place == 2;
            style.width = [5.0, 5.0, 12.0, 14.0][place];
            style.see_through = if place == 3 { 0.5 } else { 0.0 };
            style.color = Color::OFFERED[place];
        }));
    }
    drawn(paper(1220, 620, PAPER), 1.0, marks, "lines");
}

#[test]
#[ignore = "only for looking at"]
fn forms() {
    let all = [
        Form::Box,
        Form::Circle,
        Form::RoundedBox,
        Form::Triangle,
        Form::Star,
        Form::Hexagon,
        Form::Diamond,
        Form::Drop,
    ];
    let mut marks = Vec::new();
    for (column, form) in all.into_iter().enumerate() {
        for row in 0..4usize {
            let place = area(
                column as f32 * 170.0 + 30.0,
                row as f32 * 130.0 + 30.0,
                130.0,
                90.0,
            );
            marks.push(styled(
                (column * 10 + row) as u32,
                Kind::Shape(place),
                |style| {
                    style.form = form;
                    style.edge = Some(Color::OFFERED[column % 5]);
                    style.line = [Dashes::Full, Dashes::Dashes, Dashes::Dots, Dashes::Full][row];
                    style.edge_width = 5.0;
                    if row == 3 {
                        style.inside = Some(Color(255, 226, 120));
                        style.shadow = Some(Shadow::default());
                    }
                },
            ));
        }
        for row in 0..3usize {
            let place = at(column as f32 * 170.0 + 70.0, row as f32 * 60.0 + 580.0);
            marks.push(styled(
                (500 + column * 10 + row) as u32,
                Kind::Step(place),
                |style| {
                    style.form = form;
                    style.size = 46.0;
                    style.number = [(column + 1) as u32, 27, 128][row];
                    style.count = [Count::Numbers, Count::Capitals, Count::Numbers][row];
                    style.color = Color::OFFERED[column % 5];
                },
            ));
            let place = at(column as f32 * 170.0 + 130.0, row as f32 * 60.0 + 580.0);
            marks.push(styled(
                (700 + column * 10 + row) as u32,
                Kind::Step(place),
                |style| {
                    style.form = form;
                    style.size = 30.0;
                    style.number = [(column + 1) as u32, 7, 17][row];
                    style.count = Count::Letters;
                    style.inside = Some(Color::WHITE);
                    style.edge = Some(Color::RED);
                    style.number_color = Color::RED;
                    style.shadow = Some(Shadow::default());
                },
            ));
        }
    }
    drawn(paper(1220, 740, PAPER), 1.0, marks, "forms");
}

/// What a person would really do with a page.
fn worked_on() -> Vec<Mark> {
    let words = |id, place, words: &str| styled(id, place, |style| style.words = words.to_owned());
    vec![
        styled(1, Kind::Shape(area(130.0, 230.0, 200.0, 170.0)), |style| {
            style.form = Form::Circle;
            style.edge = Some(Color::AMBER);
            style.edge_width = 5.0;
        }),
        styled(
            2,
            Kind::Marker(vec![
                vec![at(780.0, 180.0), at(900.0, 180.0)],
                vec![at(925.0, 180.0), at(1046.0, 180.0)],
            ]),
            |_| {},
        ),
        styled(3, Kind::Hide(vec![area(850.0, 240.0, 200.0, 36.0)]), |_| {}),
        styled(
            4,
            Kind::Hide(vec![area(716.0, 322.0, 250.0, 38.0)]),
            |style| style.cover = Cover::Blur,
        ),
        styled(
            5,
            Kind::Hide(vec![area(970.0, 322.0, 200.0, 38.0)]),
            |style| style.cover = Cover::Squares,
        ),
        mark(
            6,
            Kind::Simplify {
                words: vec![
                    area(718.0, 366.0, 76.0, 34.0),
                    area(800.0, 366.0, 80.0, 34.0),
                    area(886.0, 366.0, 110.0, 34.0),
                ],
                pictures: vec![area(1010.0, 420.0, 200.0, 120.0)],
            },
        ),
        styled(
            7,
            Kind::Magnify {
                from: area(190.0, 292.0, 60.0, 60.0),
                at: area(420.0, 120.0, 220.0, 220.0),
            },
            |_| {},
        ),
        words(
            8,
            Kind::Bubble {
                area: area(420.0, 560.0, 240.0, 80.0),
                tip: at(330.0, 670.0),
            },
            "For both nights, with breakfast",
        ),
        styled(
            9,
            Kind::Arrow {
                from: at(960.0, 650.0),
                to: at(1100.0, 480.0),
                bend: Some(at(1080.0, 620.0)),
            },
            |style| style.width = 7.0,
        ),
        words(
            10,
            Kind::Text {
                at: at(740.0, 640.0),
                width: None,
            },
            "A picture of the boat",
        ),
        styled(11, Kind::Step(at(40.0, 500.0)), |_| {}),
        styled(12, Kind::Step(at(40.0, 660.0)), |style| style.number = 2),
        styled(
            13,
            Kind::Magnify {
                from: area(720.0, 240.0, 200.0, 40.0),
                at: area(700.0, 460.0, 300.0, 60.0),
            },
            |style| style.form = Form::RoundedBox,
        ),
    ]
}

#[test]
#[ignore = "only for looking at"]
fn page_with_everything() {
    let letters = Letters::new();
    let ground = page(1300, 800, 2.0, &letters);
    drawn(ground, 2.0, worked_on(), "page");
    let mut turned = worked_on();
    turned.iter_mut().for_each(|mark| mark.turned = 12.0);
    drawn(page(1300, 800, 2.0, &letters), 2.0, turned, "page-turned");
}

#[test]
#[ignore = "only for looking at"]
fn words() {
    let words = |id, x: f32, y: f32, words: &str, change: &dyn Fn(&mut Style)| {
        let text = Kind::Text {
            at: at(x, y),
            width: None,
        };
        styled(id, text, |style| {
            style.words = words.to_owned();
            change(style);
        })
    };
    let mut marks = vec![
        words(1, 40.0, 30.0, "Plain words", &|style| style.bold = false),
        words(2, 40.0, 110.0, "With an edge", &|style| {
            (style.edge, style.edge_width) = (Some(Color::WHITE), 3.0);
            style.shadow = Some(Shadow::default());
        }),
        words(3, 40.0, 190.0, "On a plate", &|style| {
            (style.color, style.inside) = (Color::WHITE, Some(Color::BLUE));
            style.shadow = Some(Shadow::default());
        }),
        words(4, 40.0, 270.0, "Slanted\nand underlined", &|style| {
            (style.italic, style.underlined) = (true, true);
            style.color = Color::GREEN;
        }),
        words(
            5,
            40.0,
            400.0,
            "यहाँ से शुरू करें",
            &|style| style.color = Color::INK,
        ),
    ];
    let bubble = |id, x: f32, y: f32, words: &str, form| {
        let bubble = Kind::Bubble {
            area: area(x, y, 120.0, 60.0),
            tip: at(x - 40.0, y + 150.0),
        };
        styled(id, bubble, |style| {
            (style.bubble, style.words) = (form, words.to_owned());
            style.shadow = Some(Shadow::default());
        })
    };
    let long = "We can come on Friday, and we bring the children, two dogs and a cake";
    marks.push(bubble(10, 620.0, 260.0, long, BubbleForm::Rounded));
    marks.push(bubble(11, 1080.0, 260.0, long, BubbleForm::Cloud));
    marks.push(bubble(12, 620.0, 520.0, "", BubbleForm::Oval));
    marks.push(bubble(13, 900.0, 520.0, "नमस्ते", BubbleForm::Shout));
    marks.push(bubble(14, 1200.0, 520.0, "OK", BubbleForm::Thought));
    let sides = [
        Direction::TopLeft,
        Direction::Top,
        Direction::TopRight,
        Direction::Left,
        Direction::Around,
        Direction::Right,
        Direction::BottomLeft,
        Direction::Bottom,
        Direction::BottomRight,
    ];
    for (place, direction) in sides.into_iter().enumerate() {
        let (x, y) = (
            (place % 3) as f32 * 70.0 + 60.0,
            (place / 3) as f32 * 70.0 + 500.0,
        );
        marks.push(styled(
            20 + place as u32,
            Kind::Shape(area(x, y, 36.0, 36.0)),
            |style| {
                (style.inside, style.edge) = (Some(Color::WHITE), None);
                style.shadow = Some(Shadow {
                    direction,
                    distance: 5.0,
                    ..Shadow::default()
                });
            },
        ));
    }
    drawn(paper(1400, 740, PAPER), 2.0, marks, "words");
}
