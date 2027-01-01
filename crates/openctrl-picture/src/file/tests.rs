use super::{jpeg, name, pdf, png, quick_png, read, scale, small};
use crate::testing::{SEEN_THROUGH, apart, at, difference, opaque, picture, plain, size};
use openctrl_core::editor::Color;
use tiny_skia::{Pixmap, PremultipliedColorU8};

/// Something in every corner, so that a turn shows.
fn corners(width: u32, height: u32) -> Pixmap {
    picture(width, height, |x, y| {
        match (x < width / 2, y < height / 2) {
            (true, true) => Color::RED,
            (false, true) => Color::GREEN,
            (true, false) => Color::BLUE,
            (false, false) => Color::AMBER,
        }
    })
}

fn has(bytes: &[u8], words: &[u8]) -> bool {
    bytes.windows(words.len()).any(|part| part == words)
}

/// The names of the parts of a file, and what is in them.
fn parts(png: &[u8]) -> Vec<(String, Vec<u8>)> {
    let mut all = Vec::new();
    let mut rest = &png[8..];
    while rest.len() >= 12 {
        let long = u32::from_be_bytes(rest[..4].try_into().unwrap()) as usize;
        let name = String::from_utf8(rest[4..8].to_vec()).unwrap();
        all.push((name, rest[8..8 + long].to_vec()));
        rest = &rest[12 + long..];
    }
    all
}

fn png_of(
    (width, height): (u32, u32),
    color: png::ColorType,
    depth: png::BitDepth,
    data: &[u8],
    more: impl Fn(&mut png::Encoder<&mut Vec<u8>>),
) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(color);
    encoder.set_depth(depth);
    more(&mut encoder);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    bytes
}

#[test]
fn a_png_comes_back_as_it_was() {
    for (width, height) in [(1, 1), (7, 3), (200, 120)] {
        let was = corners(width, height);
        let back = read(&png(&was, 2.0).unwrap()).unwrap();
        assert_eq!(size(&back), (width, height));
        assert_eq!(back.data(), was.data());
    }
}

#[test]
fn what_one_sees_through_stays_so_in_a_png() {
    let mut was = corners(40, 20);
    was.pixels_mut()[0] = PremultipliedColorU8::TRANSPARENT;
    was.pixels_mut()[1] = PremultipliedColorU8::from_rgba(60, 30, 0, 120).unwrap();
    let back = read(&png(&was, 1.0).unwrap()).unwrap();
    assert_eq!(at(&back, 0, 0), SEEN_THROUGH);
    assert!(apart(at(&back, 1, 0), [60, 30, 0, 120]) <= 1);
    assert_eq!(at(&back, 30, 2), at(&was, 30, 2));
}

#[test]
fn a_png_says_how_big_a_point_is_and_nothing_else() {
    for (scale, dots) in [(1.0, 2835_u32), (1.25, 3543), (1.5, 4252), (2.0, 5669)] {
        let bytes = png(&corners(30, 20), scale).unwrap();
        let parts = parts(&bytes);
        let size = parts.iter().find(|(name, _)| name == "pHYs").unwrap();
        let wanted = [&dots.to_be_bytes()[..], &dots.to_be_bytes()[..], &[1]].concat();
        assert_eq!(size.1, wanted, "{scale}");
        let known = ["IHDR", "sRGB", "gAMA", "cHRM", "pHYs", "IDAT", "IEND"];
        assert!(
            parts.iter().all(|(name, _)| known.contains(&name.as_str())),
            "{:?}",
            parts.iter().map(|part| &part.0).collect::<Vec<_>>()
        );
    }
    for odd in [f32::NAN, 0.0, -2.0, f32::INFINITY, 1e30] {
        assert!(read(&png(&corners(4, 4), odd).unwrap()).is_some());
    }
}

#[test]
fn a_quick_file_has_the_same_pixels() {
    let mut was = corners(300, 200);
    for _ in 0..2 {
        let quick = quick_png(&was, 2.0).unwrap();
        assert_eq!(read(&quick).unwrap().data(), was.data());
        assert_eq!(scale(&quick), 2.0);
        // And once more with something that one can see through.
        was.data_mut()[..400].fill(90);
    }
}

#[test]
fn a_file_tells_how_many_pixels_a_point_has() {
    let was = corners(30, 20);
    for wanted in [1.0, 1.25, 1.5, 2.0, 3.0] {
        assert_eq!(scale(&png(&was, wanted).unwrap()), wanted);
        assert_eq!(scale(&jpeg(&was, 80, wanted).unwrap()), wanted);
    }
    // A paper that was scanned in has very many, and a file for the web sometimes one for a whole inch.
    assert_eq!(scale(&png(&was, 9.0).unwrap()), 4.0);
    let mut odd = jpeg(&was, 80, 1.0).unwrap();
    for (unit, dots, expected) in [
        (1, [0, 1], 1.0),
        (0, [1, 44], 1.0),
        (1, [0, 96], 1.0),
        (2, [0, 57], 2.01),
    ] {
        odd[13] = unit;
        odd[14..16].copy_from_slice(&dots);
        assert_eq!(scale(&odd), expected, "{unit}");
    }
    let plain = png_of(
        (1, 1),
        png::ColorType::Grayscale,
        png::BitDepth::Eight,
        &[0],
        |_| {},
    );
    for none in [&plain[..], b"", b"\xff\xd8\xff", b"no picture"] {
        assert_eq!(scale(none), 1.0);
    }
    for end in 0..odd.len().min(200) {
        scale(&odd[..end]);
    }
}

#[test]
fn a_small_one_fits_into_its_place() {
    let fits = |width, height| size(&small(&corners(width, height), 40, 20).unwrap());
    assert_eq!(fits(400, 200), (40, 20));
    assert_eq!(fits(400, 100), (40, 10));
    assert_eq!(fits(100, 200), (10, 20));
    assert_eq!(fits(30, 10), (30, 10), "nothing gets bigger");
    assert_eq!(fits(4_000, 1), (40, 1));
    // Of a long page one sees the beginning, or there would be a line that says nothing.
    let long = small(&corners(100, 5_000), 40, 20).unwrap();
    assert_eq!(size(&long), (10, 20));
    assert_eq!(at(&long, 2, 18), opaque(Color::RED));
}

#[test]
fn every_kind_of_png_is_read() {
    use png::{BitDepth, ColorType};
    let none = |_: &mut png::Encoder<&mut Vec<u8>>| {};
    let gray = png_of(
        (2, 1),
        ColorType::Grayscale,
        BitDepth::Eight,
        &[0, 200],
        none,
    );
    assert_eq!(at(&read(&gray).unwrap(), 1, 0), [200, 200, 200, 255]);
    let bits = png_of(
        (8, 1),
        ColorType::Grayscale,
        BitDepth::One,
        &[0b0100_0000],
        none,
    );
    assert_eq!(at(&read(&bits).unwrap(), 1, 0), [255, 255, 255, 255]);
    assert_eq!(at(&read(&bits).unwrap(), 2, 0), [0, 0, 0, 255]);
    let both = png_of(
        (1, 1),
        ColorType::GrayscaleAlpha,
        BitDepth::Eight,
        &[200, 0],
        none,
    );
    assert_eq!(at(&read(&both).unwrap(), 0, 0), SEEN_THROUGH);
    let deep = [200, 7, 100, 7, 50, 7];
    let deep = png_of((1, 1), ColorType::Rgb, BitDepth::Sixteen, &deep, none);
    assert_eq!(at(&read(&deep).unwrap(), 0, 0), [200, 100, 50, 255]);
    let palette = png_of(
        (2, 1),
        ColorType::Indexed,
        BitDepth::Eight,
        &[1, 0],
        |encoder| {
            encoder.set_palette(vec![9, 8, 7, 200, 100, 50]);
            encoder.set_trns(vec![0]);
        },
    );
    let palette = read(&palette).unwrap();
    assert_eq!(at(&palette, 0, 0), [200, 100, 50, 255]);
    assert_eq!(at(&palette, 1, 0), SEEN_THROUGH);
}

#[test]
fn a_jpeg_looks_like_the_picture_and_is_white_where_one_sees_through() {
    let mut was = corners(160, 96);
    was.fill_rect(
        tiny_skia::Rect::from_xywh(0.0, 0.0, 32.0, 32.0).unwrap(),
        &tiny_skia::Paint {
            blend_mode: tiny_skia::BlendMode::Clear,
            ..Default::default()
        },
        tiny_skia::Transform::identity(),
        None,
    );
    let back = read(&jpeg(&was, 90, 2.0).unwrap()).unwrap();
    assert_eq!(size(&back), (160, 96));
    assert!(apart(at(&back, 8, 8), [255; 4]) < 8);
    assert!(apart(at(&back, 60, 10), opaque(Color::RED)) < 12);
    assert!(apart(at(&back, 150, 90), opaque(Color::AMBER)) < 12);
}

#[test]
fn a_better_jpeg_is_larger_and_an_odd_quality_still_works() {
    let was = picture(200, 120, |x, y| {
        Color(
            (x * 7 % 256) as u8,
            (y * 11 % 256) as u8,
            (x * y % 256) as u8,
        )
    });
    let long = |quality| jpeg(&was, quality, 2.0).unwrap().len();
    assert!(long(30) < long(80) && long(80) < long(100));
    assert_eq!(long(0), long(1));
    assert_eq!(long(255), long(100));
}

/// A note of a camera that says how it was held.
fn held(jpeg: &[u8], note: u8) -> Vec<u8> {
    let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0".to_vec();
    exif.extend([note, 0, 0, 0, 0, 0, 0]);
    let long = (exif.len() + 2) as u16;
    [
        &jpeg[..2],
        &[0xff, 0xe1],
        &long.to_be_bytes()[..],
        &exif,
        &jpeg[2..],
    ]
    .concat()
}

#[test]
fn a_photo_is_turned_as_the_camera_was_held() {
    let bytes = jpeg(&corners(64, 32), 95, 2.0).unwrap();
    let [red, green, blue, amber] =
        [Color::RED, Color::GREEN, Color::BLUE, Color::AMBER].map(opaque);
    // What is at the top left, top right, bottom left and bottom right after each of the eight.
    let wanted = [
        (1, [red, green, blue, amber]),
        (2, [green, red, amber, blue]),
        (3, [amber, blue, green, red]),
        (4, [blue, amber, red, green]),
        (5, [red, blue, green, amber]),
        (6, [blue, red, amber, green]),
        (7, [amber, green, blue, red]),
        (8, [green, amber, red, blue]),
    ];
    for (note, wanted) in wanted {
        let back = read(&held(&bytes, note)).unwrap();
        let (wide, high) = size(&back);
        assert_eq!((wide, high), if note < 5 { (64, 32) } else { (32, 64) });
        let places = [(4, 4), (wide - 5, 4), (4, high - 5), (wide - 5, high - 5)];
        for ((x, y), wanted) in places.into_iter().zip(wanted) {
            assert!(
                apart(at(&back, x, y), wanted) < 14,
                "note {note} at {x} {y}"
            );
        }
    }
    for odd in [0, 9, 255] {
        assert_eq!(size(&read(&held(&bytes, odd)).unwrap()), (64, 32));
    }
}

#[test]
fn a_broken_file_gives_nothing_and_never_ends_the_app() {
    for nothing in [
        &b""[..],
        b"\x89PNG",
        b"\xff\xd8",
        b"\xff\xd8\xff",
        b"GIF89a",
        b"Hello",
    ] {
        assert!(read(nothing).is_none());
    }
    let was = corners(48, 32);
    for whole in [png(&was, 2.0).unwrap(), jpeg(&was, 80, 2.0).unwrap()] {
        let good = read(&whole).unwrap();
        for long in 0..whole.len() {
            // Without its last bytes all pixels may still be there. Half a picture is nothing.
            let all = read(&whole[..long]).is_none_or(|back| back.data() == good.data());
            assert!(all, "{long} of {}", whole.len());
            assert!(long > whole.len() / 2 || read(&whole[..long]).is_none());
        }
        // Some of them can still be read. None may end the app, or need a lot of memory.
        for place in 0..whole.len() {
            for value in [0x00, 0xff, whole[place] ^ 0x10] {
                let mut broken = whole.clone();
                broken[place] = value;
                if let Some(back) = read(&broken) {
                    assert!(crate::testing::is_sound(&back));
                }
            }
        }
    }
}

#[test]
fn a_picture_larger_than_any_display_is_not_read() {
    let mut bytes = png(&corners(8, 8), 1.0).unwrap();
    for (width, height) in [
        (200_000_u32, 1_u32),
        (60_000, 60_000),
        (u32::MAX, u32::MAX),
        (0, 5),
    ] {
        bytes[16..20].copy_from_slice(&width.to_be_bytes());
        bytes[20..24].copy_from_slice(&height.to_be_bytes());
        // Its check must be right, or that would be the reason why it is not read.
        let check = check_of(&bytes[12..29]);
        bytes[29..33].copy_from_slice(&check.to_be_bytes());
        assert!(read(&bytes).is_none(), "{width} x {height}");
    }
    let mut photo = jpeg(&corners(8, 8), 80, 2.0).unwrap();
    let frame = photo
        .windows(2)
        .position(|two| two == [0xff, 0xc0])
        .unwrap();
    photo[frame + 5..frame + 9].copy_from_slice(&[0xff, 0xdc, 0xff, 0xdc]);
    assert!(read(&photo).is_none());
}

fn check_of(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(u32::MAX, |check, byte| {
        (0..8).fold(check ^ u32::from(*byte), |check, _| {
            (check >> 1) ^ (0xedb8_8320 & (check & 1).wrapping_neg())
        })
    })
}

#[test]
fn a_pdf_has_one_page_as_big_as_the_picture() {
    let bytes = pdf(&corners(300, 200), 2.0).unwrap();
    assert!(bytes.starts_with(b"%PDF-1."));
    assert!(bytes.trim_ascii_end().ends_with(b"%%EOF"));
    assert!(has(&bytes, b"/MediaBox [0 0 150 100]"));
    assert!(has(&bytes, b"/Count 1"));
    let odd = pdf(&corners(301, 200), 1.5).unwrap();
    assert!(has(&odd, b"/MediaBox [0 0 200.667 133.333]"));
    // No page may be larger than 200 inches.
    let long = pdf(&plain(20_000, 2, Color::RED), 1.0).unwrap();
    assert!(has(&long, b"/MediaBox [0 0 14400 1.44]"));
    for scale in [f32::NAN, 0.0, -1.0, f32::INFINITY] {
        assert!(pdf(&corners(4, 4), scale).is_some());
    }
}

#[test]
fn every_part_of_a_pdf_is_where_its_table_says() {
    let bytes = pdf(&corners(300, 200), 2.0).unwrap();
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let start = text.rfind("startxref\n").unwrap() + "startxref\n".len();
    let table: usize = text[start..].lines().next().unwrap().parse().unwrap();
    assert!(bytes[table..].starts_with(b"xref\n0 6\n0000000000 65535 f \n"));
    let rows = &bytes[table + "xref\n0 6\n".len()..];
    for number in 1..6 {
        let row = std::str::from_utf8(&rows[number * 20..number * 20 + 20]).unwrap();
        assert!(row.ends_with(" 00000 n \n"), "{row:?}");
        let place: usize = row[..10].parse().unwrap();
        let begin = format!("{number} 0 obj\n");
        assert!(bytes[place..].starts_with(begin.as_bytes()), "{number}");
    }
}

#[test]
fn no_file_says_anything_about_the_person() {
    let was = corners(64, 48);
    let files = [png(&was, 2.0), jpeg(&was, 90, 2.0), pdf(&was, 2.0)].map(Option::unwrap);
    let telling = [
        "Date", "Author", "Creator", "Producer", "Title", "Info", "Exif", "XMP", "tEXt", "iTXt",
        "zTXt", "tIME", "eXIf", "openctrl", "/ID",
    ];
    for file in &files {
        for word in telling {
            assert!(!has(file, word.as_bytes()), "{word}");
        }
    }
    // The same picture makes the same file, so not even the time is in it.
    assert_eq!(files[0], png(&was, 2.0).unwrap());
    assert_eq!(files[1], jpeg(&was, 90, 2.0).unwrap());
    assert_eq!(files[2], pdf(&was, 2.0).unwrap());
}

#[test]
fn hidden_means_gone_in_every_kind_of_file() {
    // Two pictures that differ only in the words, with the same bar over them.
    const SECRET: Color = Color(250, 20, 240);
    let words = |stripes: u32| {
        picture(240, 120, |x, y| {
            let written = (40..200).contains(&x) && (50..62).contains(&y);
            if written && (x / stripes).is_multiple_of(2) {
                SECRET
            } else {
                Color(244, 240, 232)
            }
        })
    };
    let (one, other) = (words(3), words(5));
    assert!(difference(&one, &other) > 0.0);
    let covered = |picture: &Pixmap| {
        let mut covered = picture.clone();
        let mut black = tiny_skia::Paint::default();
        black.set_color_rgba8(0x1f, 0x11, 0x26, 255);
        let bar = tiny_skia::Rect::from_xywh(36.5, 46.5, 168.0, 20.0).unwrap();
        covered.fill_rect(bar, &black, tiny_skia::Transform::identity(), None);
        covered
    };
    for covered in [&one, &other].map(covered) {
        let left = covered
            .pixels()
            .iter()
            .map(|pixel| [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]);
        assert!(
            left.into_iter()
                .all(|pixel| apart(pixel, opaque(SECRET)) > 60)
        );
    }
    let (one, other) = (covered(&one), covered(&other));
    assert_eq!(png(&one, 2.0), png(&other, 2.0));
    assert_eq!(jpeg(&one, 100, 2.0), jpeg(&other, 100, 2.0));
    assert_eq!(pdf(&one, 2.0), pdf(&other, 2.0));
    for file in [png(&one, 2.0), jpeg(&one, 100, 2.0)] {
        let back = read(&file.unwrap()).unwrap();
        for pixel in back.pixels() {
            let color = [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()];
            assert!(apart(color, opaque(SECRET)) > 60);
        }
    }
}

#[test]
fn a_name_works_on_every_system() {
    let same = [
        "Lunch",
        "Lake 2027",
        "झील के किनारे",
        "ஏரி",
        "My plan.v2",
        "Été",
        "湖",
    ];
    for words in same {
        assert_eq!(name(words).as_deref(), Some(words));
    }
    let changed = [
        ("  Our cabin. ", "Our cabin"),
        ("10:42 a/b\\c", "10-42 a-b-c"),
        ("what? \"this\" <one>*", "what this one"),
        ("one\ntwo\tthree", "one two three"),
        ("a  b", "a b"),
        ("...", ""),
        (" / ", ""),
        ("", ""),
        (".hidden", "hidden"),
        ("../../up", "up"),
        ("CON", "CON_"),
        ("con", "con_"),
        ("aux.txt", "aux_.txt"),
        ("COM1", "COM1_"),
        ("LPT9.old.png", "LPT9_.old.png"),
        ("COM10", "COM10"),
        ("Console", "Console"),
        ("a\u{202e}gnp", "agnp"),
        ("nul\0", "nul_"),
        ("🙂 day", "🙂 day"),
    ];
    for (words, wanted) in changed {
        assert_eq!(name(words).unwrap_or_default(), wanted, "{words:?}");
    }
}

#[test]
fn a_long_name_ends_at_a_word_and_fits_every_disk() {
    for word in ["cabin ", "झील ", "湖", "a", "👩‍👩‍👧‍👦", "é"] {
        let long = name(&word.repeat(400)).unwrap();
        assert!(!long.is_empty());
        assert!(long.len() <= 200, "{} bytes", long.len());
        assert!(!long.ends_with(' '));
        assert_eq!(
            name(&long).as_deref(),
            Some(long.as_str()),
            "stays as it is"
        );
    }
    assert!(name(&"cabin ".repeat(400)).unwrap().ends_with("cabin"));
}
