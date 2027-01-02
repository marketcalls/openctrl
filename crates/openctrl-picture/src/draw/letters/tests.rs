use super::test_font::{BOX, TALL, WIDE, letters};
use super::*;
use crate::mark::Style;
use openctrl_core::editor::{Align, Color, Tool};

fn plain(words: &str) -> Style {
    Style {
        words: words.to_owned(),
        font: Some("Plain".to_owned()),
        bold: false,
        size: 20.0,
        line_space: 1.5,
        ..Style::of(Tool::Text)
    }
}

fn close(one: f32, other: f32) -> bool {
    (one - other).abs() < 0.02
}

/// Where there is ink: left, top, right and bottom.
fn ink(picture: &Pixmap) -> Option<[u32; 4]> {
    let wide = picture.width();
    let seen = picture.pixels().iter().enumerate();
    let seen = seen.filter(|(_, pixel)| pixel.alpha() > 100);
    seen.map(|(at, _)| (at as u32 % wide, at as u32 / wide))
        .fold(None, |all: Option<[u32; 4]>, (x, y)| {
            let [left, top, right, bottom] = all.unwrap_or([x, y, x, y]);
            Some([left.min(x), top.min(y), right.max(x), bottom.max(y)])
        })
}

fn written(style: &Style, scale: f32) -> Pixmap {
    let mut picture = Pixmap::new(600, 400).expect("a picture with pixels");
    let at = Point { x: 10.0, y: 20.0 };
    letters().write(&mut picture, &style.words, style, at, scale);
    picture
}

#[test]
fn words_take_the_room_of_their_letters() {
    let letters = letters();
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let (width, height) = letters.size(&plain("abcde"), scale, None);
        assert!(close(width, 5.0 * WIDE * 20.0 * scale), "{width}");
        assert!(close(height, 30.0 * scale), "{height}");
    }
    let (width, height) = letters.size(&plain("abcde\nab\n"), 1.0, None);
    assert!(close(width, 60.0) && close(height, 90.0));
    // A blank at the end cannot be seen, so nothing is centered around it.
    assert!(close(letters.size(&plain("abc   "), 1.0, None).0, 36.0));
}

#[test]
fn no_words_still_have_the_height_of_a_line() {
    assert_eq!(letters().size(&plain(""), 2.0, None), (0.0, 60.0));
    assert!(ink(&written(&plain(""), 1.0)).is_none());
    assert!(ink(&written(&plain(" \t "), 1.0)).is_none());
}

#[test]
fn lines_break_at_the_same_words_at_every_size() {
    let letters = letters();
    let style = plain("one two three four");
    for scale in [1.0, 1.25, 1.5, 2.0] {
        // Nine letters fit, so "one two", "three" and "four".
        let (width, height) = letters.size(&style, scale, Some(9.0 * WIDE * 20.0 * scale));
        assert!(close(height, 90.0 * scale), "{height} at {scale}");
        assert!(close(width, 108.0 * scale), "{width} at {scale}");
    }
    // A word that is too long is broken, and no letter is ever lost.
    let (width, height) = letters.size(&plain("abcdefgh"), 1.0, Some(48.5));
    assert!(
        close(width, 48.5) && close(height, 60.0),
        "{width} {height}"
    );
    for narrow in [0.0, -5.0, 1e-20] {
        let (_, height) = letters.size(&plain("abc"), 1.0, Some(narrow));
        assert!(close(height, 90.0), "{height}");
    }
}

#[test]
fn ink_is_where_the_size_says() {
    for scale in [1.0f32, 1.5, 2.0] {
        let style = plain("ab\nc");
        let [left, top, right, bottom] = ink(&written(&style, scale)).expect("ink");
        let near = |pixel: u32, place: f32| (pixel as f32 - place).abs() <= 1.0;
        // The line lies in the middle of its room, and a letter goes from it 0.7 up.
        let line = (30.0 - 20.0) / 2.0 + 0.8 * 20.0;
        assert!(near(left, 10.0), "{left}");
        assert!(near(top, 20.0 + (line - TALL * 20.0) * scale), "{top}");
        assert!(
            near(right + 1, 10.0 + (WIDE + BOX) * 20.0 * scale),
            "{right}"
        );
        assert!(near(bottom + 1, 20.0 + (30.0 + line) * scale), "{bottom}");
    }
}

#[test]
fn lines_go_to_their_side() {
    let second = |align| {
        let style = Style {
            align,
            ..plain("abcd\nx")
        };
        let words = letters().set(&style.words, &style, None);
        let path = words.outline.clone().expect("outlines");
        let below = path.points().iter().filter(|point| point.y > 30.0);
        below.map(|point| point.x).fold(f32::INFINITY, f32::min)
    };
    assert!(close(second(Align::Left), 0.0));
    assert!(close(second(Align::Center), 1.5 * WIDE * 20.0));
    assert!(close(second(Align::Right), 3.0 * WIDE * 20.0));
}

#[test]
fn a_font_without_bold_or_slanted_letters_gets_them_made() {
    let letters = letters();
    let bold = |font: &str| {
        let style = Style {
            font: Some(font.to_owned()),
            bold: true,
            ..plain("ab")
        };
        letters.set("ab", &style, None)
    };
    let made = bold("Plain");
    assert!(made.bolder.is_some() && made.outline.is_none());
    let own = bold("strong");
    assert!(own.bolder.is_none() && own.outline.is_some());
    assert!(close(made.width, own.width));

    let style = Style {
        italic: true,
        ..plain("l")
    };
    let slanted = letters.set("l", &style, None);
    let bounds = slanted.outline.as_ref().expect("outlines").bounds();
    assert!(bounds.width() > BOX * 20.0 + 2.0, "{bounds:?}");
}

#[test]
fn a_font_that_is_missing_has_a_second_choice() {
    let letters = letters();
    for font in ["Nowhere", "Nowhere, strong", "", " , ", "'Plain'"] {
        let style = Style {
            font: Some(font.to_owned()),
            ..plain("abc")
        };
        let words = letters.set("abc", &style, None);
        assert!(close(words.width, 36.0), "{font}");
        assert!(words.outline.is_some(), "{font}");
    }
    assert_eq!(letters.names(), ["Plain", "Strong"]);
}

#[test]
fn without_any_font_words_keep_a_place() {
    let letters = Letters::none();
    let (width, height) = letters.size(&plain("abc"), 1.0, None);
    assert!(width > 10.0 && close(height, 30.0));
    assert!(letters.names().is_empty());
    let mut picture = Pixmap::new(50, 50).expect("a picture with pixels");
    letters.write(&mut picture, "abc", &plain(""), Point::default(), 1.0);
}

#[test]
fn lines_can_be_counted_without_drawing_them() {
    for letters in [letters(), Letters::none()] {
        // Without a font a letter is taken to be a little narrower, and the lines still break at the same words.
        let words = letters.shaped(&plain("one two three four"));
        let all = words.lines(20.0, None);
        assert_eq!(all.count, 1);
        let wide = all.longest / 18.0;
        assert!((10.0..=12.1).contains(&wide), "{wide}");
        for larger in [1.0, 3.0] {
            let found = words.lines(20.0 * larger, Some(9.5 * wide * larger));
            assert_eq!(found.count, 3);
            assert!(close(found.longest, 7.0 * wide * larger), "{found:?}");
        }
        // A word that is longer than the line goes on in the next one.
        let one = letters.shaped(&plain("abcdefgh\n\nx"));
        assert_eq!(one.lines(20.0, Some(3.5 * wide)).count, 5);
        assert_eq!(letters.shaped(&plain("")).lines(20.0, Some(100.0)).count, 1);
    }
}

/// Whoever only counts lines must not come to another result than whoever draws them.
#[test]
fn as_many_lines_are_counted_as_are_drawn() {
    let letters = letters();
    for words in ["one two three four", "abcdefgh ab\n\nc", "a", ""] {
        let shaped = letters.shaped(&plain(words));
        for (size, width) in [(12.0, 50.0), (20.0, 50.0), (33.0, 200.0), (20.0, 1000.0)] {
            let style = Style {
                size,
                ..plain(words)
            };
            let (_, height) = letters.size(&style, 1.0, Some(width));
            let count = shaped.lines(size, Some(width)).count;
            assert!(
                close(height, count as f32 * size * 1.5),
                "{words} at {size}"
            );
        }
    }
}

#[test]
fn an_underline_goes_as_far_as_the_words() {
    let style = Style {
        underlined: true,
        ..plain("abc  ")
    };
    let words = letters().set(&style.words, &style, None);
    let line = words.underline.as_ref().expect("a line").bounds();
    assert!(close(line.left(), 0.0) && close(line.right(), 36.0));
    assert!(line.top() > 21.0 && line.bottom() < 30.0, "{line:?}");
}

#[test]
fn an_edge_goes_around_the_letters_and_does_not_eat_them() {
    let style = Style {
        color: Color::WHITE,
        edge: Some(Color::INK),
        edge_width: 3.0,
        ..plain("a")
    };
    let picture = written(&style, 2.0);
    let all = ink(&picture).expect("ink");
    let without = ink(&written(
        &Style {
            edge: None,
            ..style
        },
        2.0,
    ))
    .expect("ink");
    assert_eq!(without[0] - all[0], 6);
    assert_eq!(all[2] - without[2], 6);
    let middle = picture.pixel((all[0] + all[2]) / 2, (all[1] + all[3]) / 2);
    assert_eq!(middle.map(|pixel| pixel.red()), Some(255));
}

#[test]
fn numbers_that_make_no_sense_do_no_harm() {
    let letters = letters();
    let mut picture = Pixmap::new(40, 40).expect("a picture with pixels");
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -7.0, 1e30] {
        let style = Style {
            size: bad,
            line_space: bad,
            edge: Some(Color::RED),
            edge_width: bad,
            see_through: bad,
            ..plain("ab c")
        };
        for scale in [1.0, bad] {
            let (width, height) = letters.size(&style, scale, Some(bad));
            assert!(width.is_finite() && height.is_finite() && height > 0.0);
            let at = Point { x: bad, y: 3.0 };
            letters.write(&mut picture, "ab c", &style, at, scale);
            letters.write(&mut picture, "ab c", &style, Point::default(), scale);
        }
    }
}

#[test]
fn what_cannot_be_seen_is_left_out() {
    let letters = letters();
    let (width, height) = letters.size(&plain("a\u{0}b\u{7}\r\nc\rd"), 1.0, None);
    assert!(
        close(width, 24.0) && close(height, 90.0),
        "{width} {height}"
    );
}

#[test]
fn a_heart_that_is_meant_as_an_emoji_gets_its_color() {
    let letters = Letters::new();
    let has_emoji = letters.names().iter().any(|name| name.contains("Emoji"));
    for bold in [false, true] {
        let style = Style {
            font: None,
            bold,
            ..plain("")
        };
        let words = letters.set("a ❤\u{fe0f} b", &style, None);
        if has_emoji {
            assert_eq!(words.colored.len(), 1);
        } else {
            println!("this computer has no emoji");
        }
    }
}

/// Needs the fonts of a real computer, so it says what it did not find instead of failing for it.
#[test]
fn every_script_has_letters() {
    let letters = Letters::new();
    let samples = [
        ("Hindi", "नमस्ते, कृपया यहाँ क्लिक करें"),
        ("Tamil", "இங்கே அழுத்தவும்"),
        ("Telugu", "ఇక్కడ నొక్కండి"),
        ("Kannada", "ಇಲ್ಲಿ ಒತ್ತಿ"),
        ("Malayalam", "ഇവിടെ അമർത്തുക"),
        ("Bengali", "এখানে চাপুন"),
        ("Gujarati", "અહીં દબાવો"),
        ("Punjabi", "ਇੱਥੇ ਦਬਾਓ"),
        ("Arabic", "اضغط هنا"),
        ("Hebrew", "לחץ כאן"),
        ("Thai", "กดที่นี่"),
        ("Japanese", "ここを押す"),
        ("Korean", "여기를 누르세요"),
        ("Emoji", "👍 👩‍💻 🇮🇳"),
    ];
    for bold in [false, true] {
        for (script, words) in samples {
            let style = Style {
                words: words.to_owned(),
                font: None,
                bold,
                size: 40.0,
                ..plain("")
            };
            let (width, height) = letters.size(&style, 1.0, None);
            assert!(width > 20.0 && height > 20.0, "{script}");
            let mut picture = Pixmap::new(900, 120).expect("a picture with pixels");
            let at = Point { x: 10.0, y: 10.0 };
            letters.write(&mut picture, words, &style, at, 1.0);
            match ink(&picture) {
                None => println!("{script}: this computer has no letters for it"),
                Some([left, _, right, _]) => {
                    assert!(left >= 2 && right as f32 <= width + 20.0, "{script}");
                }
            }
        }
    }
}
