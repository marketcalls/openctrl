//! How long each change takes. Only in a release build do the numbers mean something:
//!
//! `cargo test --release -p openctrl-picture speed:: -- --ignored --nocapture`

use crate::file;
use crate::pixels::{
    crop, cut_out, erased, filled, lifted, on_canvas, resized, same_color, taken_out, turned,
    without_empty_edges,
};
use crate::sheet::{Sheet, Whole};
use crate::testing::{area, picture, sheet};
use crate::{Letters, Painter};
use openctrl_core::editor::{
    Across, Amount, At, Behind, Color, EdgeForm, Effect, EffectSetting, FilterKind, Point, Side,
    Turn,
};
use std::hint::black_box;
use std::time::Instant;
use tiny_skia::{Mask, Paint, PathBuilder, Pixmap, Rect, Transform};

/// The display of a large laptop, and one of the largest that people have.
const LAPTOP: (u32, u32) = (2880, 1800);
const LARGE: (u32, u32) = (5120, 2880);
/// A page of sixteen displays below each other. A longer one is not taken.
const PAGE: (u32, u32) = (2880, 30_000);

/// Something like a page: white, with lines of small dark signs, a header, a photo that changes softly, and a button.
fn page((width, height): (u32, u32)) -> Pixmap {
    picture(width, height, |x, y| {
        if y < height / 20 {
            return Color::INK;
        }
        if x > width / 2 && (height / 5..height / 2).contains(&y) {
            let (x, y) = (x as f32 / 90.0, y as f32 / 70.0);
            let soft = |by: f32| (150.0 + 60.0 * (x * by).sin() + 40.0 * (y / by).cos()) as u8;
            return Color(soft(0.7), soft(1.0), soft(1.3));
        }
        if x > width / 2 && (height * 3 / 5..height * 7 / 10).contains(&y) {
            return Color::RED;
        }
        let sign = y % 44 < 22 && (x / 3 * 7919 + y / 44 * 104_729 + y / 5 * 31) % 11 < 4;
        if sign && x % 800 > 60 {
            Color(70, 62, 78)
        } else {
            Color::WHITE
        }
    })
}

/// Prints the middle one of several runs, in milliseconds, and gives it back.
fn time<T>(what: &str, mut work: impl FnMut() -> T) -> f32 {
    let mut took: Vec<f32> = (0..7)
        .map(|_| {
            let begin = Instant::now();
            black_box(work());
            begin.elapsed().as_secs_f32() * 1_000.0
        })
        .collect();
    took.sort_by(f32::total_cmp);
    println!("{:>8.1} ms  {what}", took[3]);
    took[3]
}

fn part(picture: &Pixmap, x: f32, y: f32, width: f32, height: f32) -> Mask {
    let mut mask = Mask::new(picture.width(), picture.height()).unwrap();
    let path = PathBuilder::from_rect(Rect::from_xywh(x, y, width, height).unwrap());
    let rule = tiny_skia::FillRule::Winding;
    mask.fill_path(&path, rule, true, Transform::identity());
    mask
}

#[test]
#[ignore = "measures, and only a release build says something"]
fn pixels() {
    let page = page(LAPTOP);
    let (width, height) = (LAPTOP.0 as f32, LAPTOP.1 as f32);
    println!("pixels, {} x {}", LAPTOP.0, LAPTOP.1);
    time("a copy, to compare", || page.clone());
    time("crop", || {
        crop(&page, area(100.0, 100.0, width - 200.0, height - 200.0))
    });
    for edge in [None].into_iter().chain(EdgeForm::ALL.map(Some)) {
        let what = format!("cut out a strip, {edge:?}");
        time(&what, || {
            cut_out(&page, (600.0, 900.0), Across::LeftToRight, edge, 16.0)
        });
    }
    time("cut out a strip down, torn", || {
        cut_out(
            &page,
            (600.0, 900.0),
            Across::TopToBottom,
            Some(EdgeForm::Torn),
            16.0,
        )
    });
    time("turn right", || turned(&page, Turn::Right));
    time("turn by 7 degrees", || turned(&page, Turn::Degrees(7.0)));
    time("mirror", || turned(&page, Turn::MirrorAcross));
    time("half as big", || resized(&page, LAPTOP.0 / 2, LAPTOP.1 / 2));
    time("one and a half times as big", || {
        resized(&page, LAPTOP.0 * 3 / 2, LAPTOP.1 * 3 / 2)
    });
    time("canvas", || {
        on_canvas(
            &page,
            (LAPTOP.0 + 200, LAPTOP.1 + 200),
            Point { x: 100.0, y: 100.0 },
            Some(Color::AMBER),
        )
    });
    time("empty edges", || without_empty_edges(&page));
    let button = part(&page, width * 0.55, height * 0.6, 500.0, 120.0);
    let all = part(&page, 0.0, 0.0, width, height);
    time("fill a button", || filled(&page, &button, Color::BLUE, 0.0));
    time("fill everything", || filled(&page, &all, Color::BLUE, 0.3));
    time("lift a button", || lifted(&page, &button));
    time("take a button out, empty", || {
        taken_out(&page, &button, Behind::Empty)
    });
    time("take a button out, filled in", || {
        taken_out(&page, &button, Behind::FilledIn)
    });
    let photo = part(&page, width * 0.55, height * 0.25, 900.0, 300.0);
    time("take a large part of a photo out, filled in", || {
        taken_out(&page, &photo, Behind::FilledIn)
    });
    let line: Vec<Point> = (0..300)
        .map(|step| Point {
            x: 100.0 + step as f32 * 8.0,
            y: 900.0 + (step as f32 / 9.0).sin() * 300.0,
        })
        .collect();
    time("erase along a line", || {
        erased(&page, &line, 60.0, 0.5, 0.0)
    });
}

/// What changes the picture itself happens on the thread of the window, so this is how long the window stands still. Turned by
/// seven degrees it would be larger than any picture may be.
#[test]
#[ignore = "measures, and only a release build says something"]
fn a_very_long_page() {
    let page = page(PAGE);
    let (width, height) = (PAGE.0 as f32, PAGE.1 as f32);
    println!("pixels, {} x {}", PAGE.0, PAGE.1);
    time("a copy, to compare", || page.clone());
    time("crop", || {
        crop(&page, area(100.0, 100.0, width - 200.0, height - 200.0))
    });
    time("cut out a strip", || {
        cut_out(&page, (600.0, 900.0), Across::LeftToRight, None, 16.0)
    });
    time("turn right", || turned(&page, Turn::Right));
    time("half as big", || resized(&page, PAGE.0 / 2, PAGE.1 / 2));
    time("empty edges", || without_empty_edges(&page));
    let button = part(&page, width * 0.55, height * 0.6, 500.0, 120.0);
    time("fill a button", || filled(&page, &button, Color::BLUE, 0.0));
    time("take a button out, filled in", || {
        taken_out(&page, &button, Behind::FilledIn)
    });
}

#[test]
#[ignore = "measures, and only a release build says something"]
fn same_colors() {
    for size in [LAPTOP, LARGE] {
        let page = page(size);
        println!("the same color, {} x {}", size.0, size.1);
        let white = Point {
            x: 30.0,
            y: size.1 as f32 - 30.0,
        };
        time("what hangs together", || {
            same_color(&page, Color::WHITE, Some(white), 10.0)
        });
        time("everywhere", || same_color(&page, Color::WHITE, None, 10.0));
    }
}

/// With a picture as a watermark, and words in the caption.
fn whole(effect: Effect) -> Whole {
    let mut whole = Whole::default();
    let amount = Amount::To(50.0);
    let settings = [
        EffectSetting::Brightness(amount),
        EffectSetting::Contrast(amount),
        EffectSetting::Colorful(amount),
        EffectSetting::Tone(amount),
        EffectSetting::Words("Our cabin for the summer".to_owned()),
        EffectSetting::At(At::Everything),
    ];
    whole.set(effect, &settings, Some(area(900.0, 700.0, 600.0, 200.0)));
    if effect == Effect::Watermark {
        let mut stamp = Pixmap::new(300, 300).unwrap();
        let mut paint = Paint::default();
        paint.set_color_rgba8(200, 60, 40, 255);
        let circle = PathBuilder::from_circle(150.0, 150.0, 140.0).unwrap();
        let rule = tiny_skia::FillRule::Winding;
        stamp.fill_path(&circle, &paint, rule, Transform::identity(), None);
        let stamp = crate::SharedPicture(std::sync::Arc::new(stamp));
        whole.watermark = whole.watermark.map(|mark| mark.with_picture(stamp));
    }
    whole
}

fn draw(what: &str, painter: &mut Painter, sheet: &Sheet) {
    time(&format!("{what}, as the file"), || painter.draw(sheet, 1.0));
    time(&format!("{what}, half as big on the screen"), || {
        painter.draw(sheet, 0.5)
    });
}

#[test]
#[ignore = "measures, and only a release build says something"]
fn effects() {
    println!("effects, each with everything else of the drawing, {LAPTOP:?}");
    let page = page(LAPTOP);
    let mut painter = Painter::new(Letters::new());
    let mut drawn = |what: &str, whole: Whole| {
        draw(what, &mut painter, &sheet(page.clone(), 2.0, whole));
    };
    drawn("nothing", Whole::default());
    for effect in Effect::ALL {
        drawn(effect.name(), whole(effect));
    }
    for form in EdgeForm::ALL {
        let mut whole = Whole::default();
        whole.set(Effect::Edges, &[EffectSetting::Edge(form)], None);
        drawn(&format!("edges {form:?}"), whole);
    }
    for kind in [FilterKind::Old, FilterKind::Pencil, FilterKind::Sharp] {
        let mut whole = Whole::default();
        whole.set(Effect::Filter, &[EffectSetting::Filter(kind)], None);
        drawn(&format!("filter {kind:?}"), whole);
    }
    let mut away = Whole::default();
    away.set(Effect::Slant, &[EffectSetting::To(Side::Above)], None);
    drawn("slant to the top", away);
    let mut bigger = whole(Effect::Spotlight);
    let settings = [EffectSetting::Bigger(Amount::To(2.0))];
    bigger.set(Effect::Spotlight, &settings, None);
    drawn("spotlight twice as big", bigger);
    let mut all = Whole::default();
    for effect in Effect::ALL {
        all.set(effect, &[], Some(area(900.0, 700.0, 600.0, 200.0)));
    }
    drawn("all twelve", all);
}

#[test]
#[ignore = "measures, and only a release build says something"]
fn files() {
    let page = page(LAPTOP);
    println!("files, {} x {}", LAPTOP.0, LAPTOP.1);
    time("png", || file::png(&page, 2.0));
    time("quick png", || file::quick_png(&page, 2.0));
    time("jpeg", || file::jpeg(&page, 90, 2.0));
    time("pdf", || file::pdf(&page, 2.0));
    let (png, jpeg) = (
        file::png(&page, 2.0).unwrap(),
        file::jpeg(&page, 90, 2.0).unwrap(),
    );
    println!(
        "{} and {} thousand bytes",
        png.len() / 1_000,
        jpeg.len() / 1_000
    );
    time("read png", || file::read(&png));
    time("read jpeg", || file::read(&jpeg));
}
