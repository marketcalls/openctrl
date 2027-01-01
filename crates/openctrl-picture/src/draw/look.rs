//! Pictures to look at, because no test can say whether something is beautiful. They go into the folder that `LOOK` names:
//!
//! `LOOK=/some/folder cargo test -p openctrl-picture look:: -- --ignored`

use super::letters::Letters;
use crate::mark::Style;
use openctrl_core::editor::{Align, Color, Point, Tool};
use std::time::Instant;
use tiny_skia::Pixmap;

fn keep(picture: &Pixmap, name: &str) {
    let Some(folder) = std::env::var_os("LOOK") else {
        println!("LOOK names no folder, so {name} is not kept");
        return;
    };
    let path = std::path::Path::new(&folder).join(format!("{name}.png"));
    let bytes = picture.encode_png().expect("a picture can be written");
    std::fs::write(path, bytes).expect("the folder can be written to");
}

fn paper(width: u32, height: u32) -> Pixmap {
    let mut picture = Pixmap::new(width, height).expect("a picture with pixels");
    picture.fill(tiny_skia::Color::from_rgba8(250, 249, 245, 255));
    picture
}

#[test]
#[ignore = "only for looking at"]
fn letters() {
    let start = Instant::now();
    let letters = Letters::new();
    println!("fonts: {:?}", start.elapsed());
    let mut picture = paper(1500, 1000);
    let lines = [
        "Click here to go on, 1 2 3",
        "नमस्ते, कृपया यहाँ क्लिक करें",
        "இங்கே அழுத்தவும்",
        "ఇక్కడ నొక్కండి ಇಲ್ಲಿ ಒತ್ತಿ",
        "ഇവിടെ അമർത്തുക এখানে চাপুন",
        "અહીં દબાવો ਇੱਥੇ ਦਬਾਓ",
        "اضغط هنا לחץ כאן",
        "ここを押す 여기를 누르세요 กดที่นี่",
        "Good 👍 👩‍💻 🇮🇳 ❤️",
    ];
    for (column, (bold, italic, edge)) in [
        (false, false, None),
        (true, false, None),
        (true, true, Some(Color::AMBER)),
    ]
    .into_iter()
    .enumerate()
    {
        for (row, words) in lines.into_iter().enumerate() {
            let style = Style {
                size: 17.0,
                bold,
                italic,
                underlined: column == 2,
                edge,
                edge_width: 1.5,
                color: Color::INK,
                align: Align::Left,
                ..Style::of(Tool::Text)
            };
            let at = Point {
                x: 20.0 + 490.0 * column as f32,
                y: 20.0 + 100.0 * row as f32,
            };
            let start = Instant::now();
            letters.write(&mut picture, words, &style, at, 2.0);
            println!("{words}: {:?}", start.elapsed());
        }
    }
    let start = Instant::now();
    letters.size(
        &Style {
            words: "a \u{e123} b".to_owned(),
            ..Style::of(Tool::Text)
        },
        1.0,
        None,
    );
    println!("a letter that no font has: {:?}", start.elapsed());
    let start = Instant::now();
    letters.size(
        &Style {
            words: "a \u{e124} b \u{e128}".to_owned(),
            ..Style::of(Tool::Text)
        },
        1.0,
        None,
    );
    println!("the second time: {:?}", start.elapsed());
    keep(&picture, "letters");
}
