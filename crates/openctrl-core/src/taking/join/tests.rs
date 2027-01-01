//! Made-up pages. What comes out has to be the page itself, pixel by pixel.

use super::*;

const WIDTH: usize = 320;
const HIGH: usize = 240;
const WHITE: [u8; 4] = [255, 255, 255, 255];
const GRAY: [u8; 4] = [232, 232, 236, 255];

/// The same numbers on every computer.
struct Dice(u64);

impl Dice {
    fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % most as u64) as usize
    }
}

fn blank(width: usize, height: usize, color: [u8; 4]) -> Frame {
    Frame::new(width, height, color.repeat(width * height)).unwrap()
}

fn paint(on: &mut Frame, (x, y): (usize, usize), (width, height): (usize, usize), color: [u8; 4]) {
    for row in y..(y + height).min(on.height) {
        for column in x..(x + width).min(on.width) {
            let at = (row * on.width + column) * 4;
            on.rgba[at..at + 4].copy_from_slice(&color);
        }
    }
}

/// Lines of something like letters, no two of them the same, with a colored box now and then.
fn page(height: usize, seed: u64) -> Frame {
    let mut dice = Dice(seed);
    let mut page = blank(WIDTH, height, WHITE);
    let mut y = 6;
    while y + 12 < height {
        if dice.below(9) == 0 {
            let color = [dice.below(200) as u8, dice.below(200) as u8, 160, 255];
            paint(&mut page, (30, y), (60 + dice.below(150), 30), color);
            y += 42;
            continue;
        }
        letters(&mut page, 20, y, 30 + dice.below(12), &mut dice);
        y += 18;
    }
    page
}

fn letters(page: &mut Frame, left: usize, y: usize, count: usize, dice: &mut Dice) {
    for letter in 0..count {
        for stroke in 0..3 {
            if dice.below(3) > 0 {
                let (x, high) = (left + letter * 7 + stroke * 2, 3 + dice.below(8));
                paint(page, (x, y + 11 - high), (1, high), [30, 30, 40, 255]);
            }
        }
    }
}

/// What a window shows that has scrolled so far.
fn view(page: &Frame, from: usize, height: usize) -> Frame {
    let line = page.width * 4;
    let rows = page.rgba[from * line..(from + height) * line].to_vec();
    Frame::new(page.width, height, rows).unwrap()
}

fn joined(frames: impl IntoIterator<Item = Frame>, about: usize) -> Joined {
    let mut frames = frames.into_iter();
    let mut joiner = Joiner::new(frames.next().unwrap(), 0);
    for frame in frames {
        let added = joiner.add(frame, Some(about));
        assert!(matches!(added, Added::New(_)), "{added:?}");
    }
    joiner.finish()
}

/// Says where they differ, because nobody can read a million numbers.
fn same(found: &Joined, page: &Frame) {
    assert_eq!((found.width, found.height), (page.width, page.height));
    let line = page.width * 4;
    let differs = |row: &usize| {
        let row = row * line..(row + 1) * line;
        found.rgba[row.clone()] != page.rgba[row]
    };
    let rows: Vec<_> = (0..page.height).filter(differs).collect();
    assert!(rows.is_empty(), "{} rows differ: {rows:?}", rows.len());
}

#[test]
fn the_parts_become_the_page_however_far_each_step_went() {
    let page = page(2000, 7);
    for steps in [
        vec![150, 300, 450, 600, 750],
        // Nobody can trust a wheel.
        vec![3, 150, 151, 333, 480, 482, 660],
        vec![200, 400, 600],
    ] {
        let ends = steps.iter().copied().max().unwrap() + HIGH;
        let steps = std::iter::once(0).chain(steps);
        let found = joined(steps.map(|from| view(&page, from, HIGH)), 150);
        same(&found, &view(&page, 0, ends));
    }
}

#[test]
fn very_small_steps_add_up() {
    let page = page(400, 11);
    for (step, end) in [(1, 6), (2, 10), (5, 20)] {
        let steps = (0..=end).step_by(step);
        let last = steps.clone().last().unwrap();
        let found = joined(steps.map(|from| view(&page, from, HIGH)), 100);
        same(&found, &view(&page, 0, last + HIGH));
    }
}

#[test]
fn the_same_picture_again_is_the_end() {
    let page = page(900, 3);
    let mut joiner = Joiner::new(view(&page, 0, HIGH), 0);
    assert_eq!(
        joiner.add(view(&page, 130, HIGH), Some(150)),
        Added::New(130)
    );
    assert_eq!(joiner.add(view(&page, 130, HIGH), Some(150)), Added::Still);
    same(&joiner.finish(), &view(&page, 0, 130 + HIGH));
}

fn with_bars(mut shown: Frame) -> Frame {
    let mut dice = Dice(99);
    paint(&mut shown, (0, 0), (WIDTH, 34), [40, 60, 90, 255]);
    letters(&mut shown, 12, 11, 20, &mut dice);
    paint(
        &mut shown,
        (0, HIGH - 26),
        (WIDTH, 26),
        [230, 220, 200, 255],
    );
    letters(&mut shown, 60, HIGH - 19, 25, &mut dice);
    shown
}

#[test]
fn bars_that_stay_are_there_once() {
    let page = page(1500, 21);
    let steps = [0, 110, 220, 330, 390];
    let found = joined(steps.map(|from| with_bars(view(&page, from, HIGH))), 110);
    let mut expected = view(&page, 0, 390 + HIGH);
    let (first, last) = (
        with_bars(view(&page, 0, HIGH)),
        with_bars(view(&page, 390, HIGH)),
    );
    let line = WIDTH * 4;
    expected.rgba[..34 * line].copy_from_slice(&first.rgba[..34 * line]);
    let end = expected.rgba.len() - 26 * line;
    expected.rgba[end..].copy_from_slice(&last.rgba[(HIGH - 26) * line..]);
    same(&found, &expected);
}

/// Many pages begin with a high one that goes away, and then a flat one stays.
#[test]
fn a_bar_that_comes_later_is_not_in_the_page() {
    let page = page(1500, 23);
    let with_bar = |from: usize| {
        let mut shown = view(&page, from, HIGH);
        if from > 0 {
            paint(&mut shown, (0, 0), (WIDTH, 30), [200, 40, 40, 255]);
        }
        shown
    };
    let found = joined([0, 90, 200, 330].map(with_bar), 110);
    same(&found, &view(&page, 0, 330 + HIGH));
}

/// One sees a little of the page through it, so it is never the same twice.
#[test]
fn a_bar_that_one_sees_through_is_there_once() {
    let page = page(1500, 5);
    let steps = [0, 100, 200, 300];
    let glass = |from: usize| {
        let mut shown = view(&page, from, HIGH);
        for byte in &mut shown.rgba[(HIGH - 30) * WIDTH * 4..] {
            *byte = (u16::from(*byte) / 3 + 90) as u8;
        }
        shown
    };
    let found = joined(steps.map(glass), 100);
    assert_eq!(found.height, 300 + HIGH);
    let clean = (300 + HIGH - 30) * WIDTH * 4;
    assert!(found.rgba[..clean] == page.rgba[..clean]);
}

#[test]
fn a_list_at_the_side_that_stays_is_there_once() {
    let page = page(1400, 13);
    let with_list = |from: usize| {
        let mut shown = blank(WIDTH, HIGH, WHITE);
        let moving = view(&page, from, HIGH);
        for row in 0..HIGH {
            let line = row * WIDTH * 4;
            shown.rgba[line + 80 * 4..line + WIDTH * 4]
                .copy_from_slice(&moving.rgba[line..line + (WIDTH - 80) * 4]);
        }
        paint(&mut shown, (0, 0), (80, HIGH), GRAY);
        let mut dice = Dice(5);
        for entry in 0..HIGH / 20 {
            letters(&mut shown, 8, entry * 20 + 4, 8, &mut dice);
        }
        shown
    };
    let found = joined([0, 120, 240, 360].map(with_list), 120);
    assert_eq!(found.height, 360 + HIGH);
    let first = with_list(0);
    let pixel = |x: usize, y: usize| &found.rgba[(y * WIDTH + x) * 4..][..4];
    for y in 0..found.height {
        for x in 0..80 {
            let expected = match y < HIGH {
                true => &first.rgba[(y * WIDTH + x) * 4..][..4],
                false => &GRAY[..],
            };
            assert_eq!(pixel(x, y), expected, "{x} {y}");
        }
        let line = y * WIDTH * 4;
        let (all, here) = (80 * 4, (WIDTH - 80) * 4);
        assert!(found.rgba[line + all..line + all + here] == page.rgba[line..line + here]);
    }
}

#[test]
fn a_blinking_caret_changes_nothing() {
    let page = page(1200, 17);
    let caret = |from: usize, on: bool| {
        let mut shown = view(&page, from, HIGH);
        // In the page at 200, so it goes up with it.
        if on && (from..from + HIGH - 12).contains(&200) {
            paint(&mut shown, (150, 200 - from), (2, 12), [0, 0, 0, 255]);
        }
        shown
    };
    let mut joiner = Joiner::new(caret(0, true), 0);
    assert_eq!(joiner.add(caret(0, false), Some(120)), Added::Still);
    assert_eq!(joiner.add(caret(120, false), Some(120)), Added::New(120));
    assert_eq!(joiner.add(caret(120, true), Some(120)), Added::Still);
    assert_eq!(joiner.add(caret(240, true), Some(120)), Added::New(120));
    assert_eq!(joiner.finish().height, 240 + HIGH);
}

/// An empty text in which only the caret blinks. What is the same everywhere says nothing about how far it moved.
#[test]
fn an_empty_page_with_a_caret_does_not_move() {
    let empty = blank(WIDTH, HIGH, WHITE);
    let mut with_caret = empty.clone();
    paint(&mut with_caret, (40, 30), (2, 14), [0, 0, 0, 255]);
    for (one, other) in [
        (&empty, &with_caret),
        (&with_caret, &empty),
        (&empty, &empty),
    ] {
        assert_eq!(moved(one, other, Some(100)), Moved::Still);
    }
}

/// A table whose rows differ in nothing but a number.
#[test]
fn rows_that_are_nearly_the_same_are_told_apart() {
    let mut table = blank(WIDTH, 1600, WHITE);
    for row in 0..1600 / 20 {
        let shade = if row % 2 == 0 { GRAY } else { WHITE };
        paint(&mut table, (0, row * 20), (WIDTH, 20), shade);
        letters(&mut table, 20, row * 20 + 4, 20, &mut Dice(8));
        letters(&mut table, 250, row * 20 + 4, 2, &mut Dice(row as u64 + 1));
    }
    let steps = [0, 100, 220, 260, 420];
    // It was told to go 120 each time.
    let found = joined(steps.map(|from| view(&table, from, HIGH)), 120);
    same(&found, &view(&table, 0, 420 + HIGH));
}

/// Nobody can tell one from the other here, so what was asked for decides. Nothing is cut in the middle of a stripe.
#[test]
fn equal_stripes_stay_equal() {
    let mut stripes = blank(WIDTH, 1200, WHITE);
    for row in (0..1200).step_by(24) {
        paint(&mut stripes, (0, row), (WIDTH, 12), GRAY);
    }
    let at = |from: usize| view(&stripes, from, HIGH);
    let found = joined([0, 125, 250, 375].map(at), 120);
    same(&found, &view(&stripes, 0, 375 + HIGH));
    // Not one pixel differs here. Then the end comes too early, and nothing is there twice.
    assert_eq!(moved(&at(0), &at(120), Some(120)), Moved::Still);
}

#[test]
fn a_page_that_loads_more_goes_on() {
    let whole = page(1000, 31);
    let short = HIGH + 90;
    let mut joiner = Joiner::new(view(&whole, 0, HIGH), 0);
    assert_eq!(
        joiner.add(view(&whole, 90, HIGH), Some(150)),
        Added::New(90)
    );
    // At its end for now.
    assert_eq!(joiner.add(view(&whole, 90, HIGH), Some(150)), Added::Still);
    assert_eq!(short, 90 + HIGH);
    assert_eq!(
        joiner.add(view(&whole, 240, HIGH), Some(150)),
        Added::New(150)
    );
    same(&joiner.finish(), &view(&whole, 0, 240 + HIGH));
}

/// Nothing of the last part is in this one. Then it is not put behind it, because something would be missing in between.
#[test]
fn what_does_not_fit_is_left_out() {
    let page = page(2000, 41);
    let mut joiner = Joiner::new(view(&page, 0, HIGH), 0);
    assert_eq!(joiner.add(view(&page, 900, HIGH), Some(150)), Added::Apart);
    assert_eq!(
        joiner.add(view(&page, 140, HIGH), Some(150)),
        Added::New(140)
    );
    // Another size, as when the window was made smaller.
    let other = blank(WIDTH - 1, HIGH, WHITE);
    assert_eq!(joiner.add(other, Some(150)), Added::Apart);
    same(&joiner.finish(), &view(&page, 0, 140 + HIGH));
}

/// In a text with lines of the same height, every distance of whole lines puts ink on ink. By chance, half of it fits.
#[test]
fn lines_of_the_same_height_do_not_fit_by_chance() {
    let mut text = blank(WIDTH, 4000, WHITE);
    for line in 0..200 {
        let mut dice = Dice((line as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        for x in (12..WIDTH).step_by(4) {
            if dice.below(2) == 0 {
                paint(&mut text, (x, line * 20 + 4), (4, 10), [20, 30, 60, 255]);
            }
        }
    }
    let at = |from: usize| view(&text, from, 150);
    for from in [0, 333, 777, 1500] {
        for by in [140, 150, 160, 180, 200, 333, 1000] {
            let found = moved(&at(from), &at(from + by), Some(90));
            assert_eq!(found, Moved::Apart, "{from} {by}");
        }
        for by in [1, 20, 40, 90] {
            assert_eq!(moved(&at(from), &at(from + by), Some(90)), Moved::Down(by));
        }
    }
}

#[test]
fn up_and_down_are_told_apart() {
    let page = page(1200, 51);
    let at = |from: usize| view(&page, from, HIGH);
    for (from, to) in [(300, 420), (300, 301), (500, 330), (500, 499), (9, 0)] {
        let expected = if to > from {
            Moved::Down(to - from)
        } else {
            Moved::Up(from - to)
        };
        assert_eq!(moved(&at(from), &at(to), None), expected, "{from} {to}");
    }
    assert_eq!(moved(&at(300), &at(300), None), Moved::Still);
    assert_eq!(moved(&at(0), &at(900), None), Moved::Apart);
}

/// A bar that only shows while something scrolls. It lies over the page, each time somewhere else.
#[test]
fn a_bar_for_scrolling_leaves_no_trace() {
    let page = page(1500, 61);
    let with_bar = |from: usize| {
        let mut shown = view(&page, from, HIGH);
        if from > 0 {
            let at = 10 + from / 8;
            paint(&mut shown, (WIDTH - 9, at), (6, 40), [150, 150, 150, 255]);
        }
        shown
    };
    let mut joiner = Joiner::new(with_bar(0), 14);
    for from in [130, 260, 390, 520] {
        assert_eq!(joiner.add(with_bar(from), Some(130)), Added::New(130));
    }
    same(&joiner.finish(), &view(&page, 0, 520 + HIGH));
}

/// The kind that is always there, with its own ground.
#[test]
fn a_bar_for_scrolling_that_stays_is_no_part_of_the_page() {
    let page = page(1500, 71);
    let with_bar = |from: usize| {
        let mut shown = view(&page, from, HIGH);
        paint(&mut shown, (WIDTH - 15, 0), (15, HIGH), GRAY);
        let at = 5 + from / 8;
        paint(&mut shown, (WIDTH - 12, at), (9, 40), [120, 120, 120, 255]);
        shown
    };
    let mut joiner = Joiner::new(with_bar(0), 20);
    for from in [130, 260, 390] {
        assert_eq!(joiner.add(with_bar(from), Some(130)), Added::New(130));
    }
    let found = joiner.finish();
    assert_eq!(found.height, 390 + HIGH);
    for y in HIGH..found.height {
        let bar = &found.rgba[(y * WIDTH + WIDTH - 12) * 4..][..4];
        assert_eq!(bar, GRAY, "{y}");
    }
    let content = (WIDTH - 15) * 4;
    for y in 0..found.height {
        let line = y * WIDTH * 4;
        assert!(found.rgba[line..line + content] == page.rgba[line..line + content]);
    }
}

/// What moves by itself at the side of a page is a part of the page, and so is what stands below it.
#[test]
fn a_film_at_the_side_does_not_hide_what_follows() {
    let mut page = page(1500, 83);
    paint(&mut page, (240, 0), (80, 1500), WHITE);
    for row in (0..1500).step_by(30) {
        letters(&mut page, 250, row + 5, 8, &mut Dice(row as u64 + 9));
    }
    let film = |from: usize, seed: u64| {
        let mut shown = view(&page, from, HIGH);
        let mut dice = Dice(seed);
        for block in 0..80 {
            let color = [dice.below(255) as u8, dice.below(255) as u8, 90, 255];
            for row in 0..8 {
                let at = 60 + block / 10 * 8 + row;
                if at >= from {
                    paint(&mut shown, (240 + block % 10 * 8, at - from), (8, 1), color);
                }
            }
        }
        shown
    };
    let mut joiner = Joiner::new(film(0, 5), 20);
    for from in [70, 180, 300] {
        let about = Some(100);
        assert!(matches!(
            joiner.add(film(from, from as u64), about),
            Added::New(_)
        ));
    }
    let found = joiner.finish();
    assert_eq!(found.height, 300 + HIGH);
    let after = 140 * WIDTH * 4;
    assert!(found.rgba[after..] == page.rgba[after..found.rgba.len()]);
}

/// Something moves by itself in the middle of a page that has come to its end.
#[test]
fn a_film_on_the_page_does_not_scroll_it() {
    let page = page(900, 81);
    let film = |from: usize, seed: u64| {
        let mut shown = view(&page, from, HIGH);
        let mut dice = Dice(seed);
        for block in 0..60 {
            let color = [dice.below(255) as u8, dice.below(255) as u8, 90, 255];
            let at = (60 + block % 10 * 8, 70 + block / 10 * 8);
            paint(&mut shown, at, (8, 8), color);
        }
        shown
    };
    assert_eq!(moved(&film(0, 1), &film(0, 2), Some(120)), Moved::Still);
    assert_eq!(
        moved(&film(0, 1), &film(120, 2), Some(120)),
        Moved::Down(120)
    );
}

#[test]
fn it_ends_at_the_highest_picture() {
    let page = page(700, 91);
    let mut joiner = Joiner::new(view(&page, 0, HIGH), 0);
    joiner.most_rows = 500;
    assert_eq!(
        joiner.add(view(&page, 150, HIGH), Some(150)),
        Added::New(150)
    );
    assert_eq!(joiner.add(view(&page, 300, HIGH), Some(150)), Added::Full);
    assert_eq!(joiner.add(view(&page, 450, HIGH), Some(150)), Added::Full);
    same(&joiner.finish(), &view(&page, 0, 500));
}

/// So that a control keeps its place: everything that a part showed has one place in the whole, or none.
#[test]
fn every_place_of_a_part_is_in_the_whole_once() {
    let page = page(1500, 101);
    let steps = [0, 110, 220, 330];
    let found = joined(steps.map(|from| with_bars(view(&page, from, HIGH))), 110);
    // The bar at the top belongs to the first part, and the one at the bottom to the last.
    assert_eq!(found.row_of(0, 20, 10), Some(10));
    assert_eq!(found.row_of(2, 20, 10), None);
    assert_eq!(found.row_of(3, 20, HIGH - 5), Some(330 + HIGH - 5));
    assert_eq!(found.row_of(1, 20, HIGH - 5), None);
    for row in (40..330 + HIGH - 30).step_by(7) {
        let places = steps.iter().enumerate().filter_map(|(part, from)| {
            let here = row.checked_sub(*from).filter(|it| *it < HIGH)?;
            found.row_of(part, 20, here)
        });
        assert_eq!(places.collect::<Vec<_>>(), [row]);
    }
    assert_eq!(found.row_of(9, 20, 10), None);
    assert_eq!(found.row_of(0, 20, HIGH + 1), None);
}

#[test]
fn a_part_without_any_pixel_is_none() {
    assert!(Frame::new(0, 10, vec![]).is_none());
    assert!(Frame::new(10, 0, vec![]).is_none());
    assert!(Frame::new(2, 2, vec![0; 15]).is_none());
    assert!(Frame::new(usize::MAX, 2, vec![0; 16]).is_none());
    // So small that nothing can be compared.
    let dot = blank(1, 1, WHITE);
    assert_eq!(moved(&dot, &dot, None), Moved::Still);
    let found = Joiner::new(dot.clone(), 20).finish();
    assert_eq!((found.width, found.height), (1, 1));
}

/// For the numbers in the documentation. Not a test of anything.
#[test]
#[ignore = "measures"]
fn how_long_it_takes() {
    let (width, high) = (2800, 1800);
    let small = page(8000, 7);
    let mut large = blank(width, 8000, WHITE);
    for y in 0..8000 {
        for copy in 0..width / WIDTH {
            let (from, to) = (y * WIDTH * 4, (y * width + copy * WIDTH) * 4);
            large.rgba[to..to + WIDTH * 4].copy_from_slice(&small.rgba[from..from + WIDTH * 4]);
        }
    }
    let mut joiner = Joiner::new(view(&large, 0, high), 40);
    for step in 1..=5 {
        let next = view(&large, step * 1100, high);
        let begin = std::time::Instant::now();
        assert_eq!(joiner.add(next, Some(1000)), Added::New(1100));
        println!("one step of {width} x {high}: {:?}", begin.elapsed());
    }
}
