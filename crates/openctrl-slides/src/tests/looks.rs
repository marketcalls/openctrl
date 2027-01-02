//! The finished file shows every text where it was placed and as it was drawn for the owner.

use super::samples::{ALL, ARABIC, ENGLISH, TAMIL, Texts};
use super::shown::{Paragraph, Run, Shown, Text};
use super::*;
use crate::place::{Page, Words};
use crate::role::Role;
use openctrl_core::editor::Area;
use openctrl_core::slides::look::SHEET;

/// How high the app makes a line by itself, as a share of the size. Measured with the fonts of the looks: 1.199 to 1.213.
const LINE_OF_APP: f32 = 1.21;

fn is_close(one: f32, other: f32) -> bool {
    // A length is rounded to a hundredth of a point, and the height of a line to a tenth of a percent.
    (one - other).abs() < 0.05
}

fn pages(presentation: &Presentation) -> Vec<Page> {
    let clean = clean::presentation(presentation);
    let measure = Measure::new(&Letters::none());
    let (pages, _) = place::pages(&clean, &measure, &Signal::default()).unwrap();
    pages
}

/// Every slide as the app shows it, with the page that it was made from.
fn each(presentation: &Presentation, look_at: &mut dyn FnMut(&Shown, &Page, &str)) {
    let made = made(presentation);
    let (deck, pages) = (read(&made), pages(presentation));
    assert_eq!(deck.slides().len(), pages.len());
    for (nth, ((name, _), page)) in deck.slides().iter().zip(&pages).enumerate() {
        let about = format!("{} {}", presentation.name, nth + 1);
        look_at(&Shown::of(&deck, name), page, &about);
    }
}

/// A slide that is read from the right is the same in a mirror.
fn mirrored(area: Area) -> Area {
    Area {
        x: SHEET.0 - area.right(),
        ..area
    }
}

fn is_same(one: &Area, other: &Area) -> bool {
    let edges = |it: &Area| [it.x, it.y, it.right(), it.bottom()];
    let mut edges = edges(one).into_iter().zip(edges(other));
    edges.all(|(one, other)| is_close(one, other))
}

fn of_role(shown: &Shown, page: &Page, role: Role) -> Text {
    let mut order = page.texts.iter().filter(|it| it.role != Role::Name);
    let at = order.position(|it| it.role == role).unwrap();
    shown.texts().remove(at)
}

/// Many sizes, two scripts in one text, a slide without a title and a number that needs all of the width.
fn unusual(name: &str, title: &str, text: &str) -> Presentation {
    let sized = |title_size, text_size| Slide {
        under: text.into(),
        title_size,
        text_size,
        ..with_points(&[text.into(), format!("{text} 12 {title}")])
    };
    let columns = Column {
        title: title.into(),
        points: vec![text.into(); 5],
    };
    Presentation {
        name: name.into(),
        slides: vec![
            Slide {
                title_size: Size::Smaller,
                ..titled(&title.repeat(3))
            },
            sized(Size::Larger, Size::Larger),
            sized(Size::Smaller, Size::Smaller),
            Slide {
                columns: vec![columns; 3],
                ..Slide::default()
            },
            Slide {
                number: Some(Number {
                    value: "1,234,567,890 l".into(),
                    about: text.into(),
                }),
                ..titled(title)
            },
        ],
        ..of_slides(Vec::new())
    }
}

fn all() -> Vec<Presentation> {
    let usual = ALL.iter().map(|it| it.presentation(Look::Night));
    let unusual = [
        unusual("English", "Water ", "Clean water for जल and everybody"),
        unusual("Hindi", "जल ", "सबके लिए साफ़ पानी, also in English"),
        unusual("Arabic", "ماء ", "مياه نظيفة للجميع, also in English"),
        unusual("Japanese", "水質汚染 ", "きれいな水をすべての人に"),
    ];
    usual.chain(unusual).collect()
}

#[test]
fn every_text_stands_where_it_was_placed_and_as_large() {
    for presentation in all() {
        let is_turned = presentation
            .slides
            .iter()
            .any(|it| it.title.contains("ماء"))
            || presentation.name == ARABIC.name;
        each(&presentation, &mut |shown, page, name| {
            let texts = shown.texts();
            let (foot, mut all): (Vec<&Words>, Vec<&Words>) =
                page.texts.iter().partition(|it| it.role == Role::Name);
            all.extend(foot);
            // The number of the slide comes last. The computed page has none.
            let foot = usize::from(page.layout.has_foot());
            assert_eq!(texts.len(), all.len() + foot, "{name}");
            for (text, words) in texts.iter().zip(all) {
                let wanted = if is_turned {
                    mirrored(words.area)
                } else {
                    words.area
                };
                let area = text.area.unwrap();
                assert!(is_same(&area, &wanted), "{name}: {words:?} is at {area:?}");
                is_as_placed(text, words, name);
            }
            let lines = shown.lines();
            assert_eq!(lines.len(), page.lines.len());
            for ((area, _), line) in lines.iter().zip(&page.lines) {
                let wanted = if is_turned { mirrored(*line) } else { *line };
                assert!(is_same(area, &wanted), "{name}: a line is at {area:?}");
            }
        });
    }
}

fn is_as_placed(text: &Text, words: &Words, name: &str) {
    assert_eq!(text.paragraphs.len(), words.paragraphs.len(), "{name}");
    let gaps = words.paragraphs.len() as f32 - 1.0;
    let lines = ((words.height - gaps * words.between) / words.letters.line).round();
    let mut highest = 0.0f32;
    for (shown, paragraph) in text.paragraphs.iter().zip(&words.paragraphs) {
        let said = shown.plain();
        assert_eq!(&said, paragraph, "{name}");
        assert!(is_close(shown.between, words.between), "{name}: {shown:?}");
        assert_eq!(shown.is_from_the_right, shown.side == "r", "{name}");
        let letters = || paragraph.chars().filter(|it| it.is_alphabetic());
        let right = letters().filter(|it| matches!(it, 'ء'..='ي')).count();
        if letters().count() > 0 {
            let is_right = 2 * right > letters().count();
            assert_eq!(shown.is_from_the_right, is_right, "{name}: {paragraph}");
        }
        for run in &shown.runs {
            assert!(
                is_close(run.size, words.letters.size),
                "{name}: {words:?} {run:?}"
            );
            // Joined letters would be torn apart.
            let is_joined = crate::writing::stands_higher(&run.text);
            let spacing = if is_joined {
                0.0
            } else {
                words.letters.spacing
            };
            assert!(is_close(run.spacing, spacing * run.size), "{name}: {run:?}");
        }
        let of_app = match crate::writing::stands_higher(paragraph) {
            true => Writing::of(&[paragraph], Fonts::only(&[])).line_of_font(paragraph),
            false => LINE_OF_APP,
        };
        highest = highest.max(shown.line * words.letters.size * of_app);
        if words.role == Role::Number {
            // Its place is counted from the ground of the line, which each app finds in its own way if the line is less high.
            assert_eq!(shown.line, 1.0, "{name}");
        } else {
            let line = shown.line * words.letters.size * of_app;
            let is_drawn = (line - words.letters.line).abs() < 0.1;
            assert!(is_drawn, "{name}: {line} {words:?}");
        }
    }
    let height = if words.role == Role::Number {
        highest
    } else {
        lines * highest + gaps * words.between
    };
    let room = words.area.height;
    assert!(
        height <= room + 0.1,
        "{name}: {height} high in {room}: {words:?}"
    );
}

/// Of one text, in the numbers of the drawing.
struct Drawn {
    font: &'static str,
    size: f32,
    /// Nothing where there is only one.
    line: f32,
    spacing: f32,
    color: u32,
    is_bold: bool,
    anchor: &'static str,
}

/// The sizes in English and in Tamil, line for line as in the plan.
fn drawn(role: Role, is_tamil: bool) -> Drawn {
    let colors = Look::Garden.colors();
    let (text, quiet, strong, ground) = (0x1C2A23, 0x56645C, 0x1F4D3A, 0xF1EFE6);
    assert_eq!(
        [colors.text, colors.quiet, colors.strong, colors.ground],
        [text, quiet, strong, ground]
    );
    let (title, body) = match is_tamil {
        true => ("Nirmala UI", "Nirmala UI"),
        false => ("Georgia", "Arial"),
    };
    let pick = |english: [f32; 2], tamil: [f32; 2]| if is_tamil { tamil } else { english };
    let of_text = pick([18.0, 25.0], [17.0, 28.0]);
    let of_cell = pick([16.0, 22.0], [15.0, 24.0]);
    let (font, [size, line], spacing, color, is_bold, anchor) = match role {
        Role::FirstTitle => (
            title,
            pick([54.0, 60.0], [42.0, 62.0]),
            -0.02,
            ground,
            false,
            "t",
        ),
        Role::FirstUnder => (
            body,
            pick([18.0, 26.0], [18.0, 28.0]),
            0.0,
            ground,
            false,
            "b",
        ),
        Role::Title => (
            title,
            pick([28.0, 34.0], [25.0, 38.0]),
            -0.01,
            text,
            false,
            "t",
        ),
        Role::Under => (body, of_text, 0.0, quiet, false, "t"),
        Role::Points | Role::Text => (body, of_text, 0.0, text, false, "ctr"),
        Role::ColumnHead => (body, of_text, 0.0, strong, true, "t"),
        Role::ColumnPoints => (body, of_text, 0.0, text, false, "t"),
        Role::Number => (
            "Georgia",
            pick([120.0, 0.0], [120.0, 0.0]),
            -0.04,
            strong,
            false,
            "b",
        ),
        Role::About => (body, of_text, 0.0, text, false, "b"),
        // With as much room above as below, this is the same as at the top. But the app of a Mac leaves that room out.
        Role::TableHead => (body, of_cell, 0.0, strong, true, "ctr"),
        Role::Cell => (body, of_cell, 0.0, text, false, "ctr"),
        Role::Name => (
            body,
            pick([11.0, 14.0], [11.0, 16.0]),
            0.0,
            quiet,
            false,
            "b",
        ),
        Role::SlideNumber => ("Arial", [11.0, 0.0], 0.0, quiet, false, "b"),
    };
    Drawn {
        font,
        size,
        line,
        spacing: if is_tamil && role != Role::Number {
            0.0
        } else {
            spacing
        },
        color,
        is_bold,
        anchor,
    }
}

fn looks_as_drawn(text: &Text, role: Role, is_tamil: bool) {
    let drawn = drawn(role, is_tamil);
    assert_eq!(text.anchor, drawn.anchor, "{role:?}");
    assert_eq!(text.wraps, role != Role::Number, "{role:?}");
    for paragraph in &text.paragraphs {
        let side = if role == Role::SlideNumber { "r" } else { "l" };
        assert_eq!(paragraph.side, side, "{role:?}");
        let dash = (role == Role::Points).then(|| ("–".to_owned(), 0x1F4D3A));
        assert_eq!(paragraph.dash, dash, "{role:?}");
        let begins = if role == Role::Points {
            [0.0, 28.0]
        } else {
            [0.0, 0.0]
        };
        assert_eq!(paragraph.begins, begins, "{role:?}");
        for run in &paragraph.runs {
            run_as_drawn(run, paragraph, &drawn, &format!("{role:?}"));
        }
    }
}

fn run_as_drawn(run: &Run, paragraph: &Paragraph, drawn: &Drawn, name: &str) {
    // A digit in a Tamil text is written in the font of the look.
    let is_of_script = run.text.chars().any(char::is_alphabetic);
    if is_of_script {
        assert_eq!(run.font, drawn.font, "{name}: {run:?}");
    }
    assert!(is_close(run.size, drawn.size), "{name}: {run:?}");
    assert!(
        is_close(run.spacing, drawn.spacing * drawn.size),
        "{name}: {run:?}"
    );
    assert_eq!(run.color, drawn.color, "{name}: {run:?}");
    assert_eq!(run.is_bold, drawn.is_bold, "{name}: {run:?}");
    if drawn.line > 0.0 {
        let of_app = if drawn.font == "Nirmala UI" {
            1.33
        } else {
            LINE_OF_APP
        };
        let line = paragraph.line * run.size * of_app;
        assert!((line - drawn.line).abs() < 0.1, "{name}: {line}");
    }
}

/// The samples without the long texts, which are smaller than drawn, and with a small table.
fn usual(texts: &Texts) -> Presentation {
    let mut presentation = texts.presentation(Look::Garden);
    presentation.slides.retain(|it| it.points.len() < 4);
    let mut small = presentation.slides.clone().into_iter();
    let mut small = small.find(|it| !it.table.is_empty()).unwrap();
    small.table.truncate(2);
    presentation.slides.insert(1, small);
    presentation
}

#[test]
fn every_text_looks_as_it_is_drawn() {
    for (texts, is_tamil) in [(ENGLISH, false), (TAMIL, true)] {
        let mut seen = Vec::new();
        each(&usual(&texts), &mut |shown, page, _| {
            let usual = page.texts.iter().filter(|it| it.step == 0);
            for role in usual.map(|it| it.role).filter(|it| *it != Role::Name) {
                // The digits of a number have no script that would need more room.
                looks_as_drawn(
                    &of_role(shown, page, role),
                    role,
                    is_tamil && role != Role::Number,
                );
                seen.push(role);
            }
            if page.layout.has_foot() {
                let mut texts = shown.texts();
                let number = texts.pop().unwrap();
                looks_as_drawn(&texts.pop().unwrap(), Role::Name, is_tamil);
                looks_as_drawn(&number, Role::SlideNumber, false);
            }
            let is_usual = |it: &place::Table| it.letters.size == drawn(Role::Cell, is_tamil).size;
            if let Some(table) = shown
                .table()
                .filter(|_| page.table.as_ref().is_some_and(is_usual))
            {
                for (row, role) in table.rows.iter().zip(place::roles()) {
                    seen.push(role);
                    for cell in row {
                        looks_as_drawn(&cell.text, role, is_tamil);
                    }
                }
            }
        });
        for role in [
            Role::FirstTitle,
            Role::FirstUnder,
            Role::Title,
            Role::Under,
            Role::Points,
            Role::Text,
            Role::ColumnHead,
            Role::ColumnPoints,
            Role::Number,
            Role::About,
            Role::TableHead,
            Role::Cell,
        ] {
            assert!(seen.contains(&role), "{role:?} is on none of the slides");
        }
    }
}

#[test]
fn the_first_and_the_last_slide_are_filled_with_the_strong_color() {
    for (look, ground, strong) in [
        (Look::Day, 0xFFFFFF, 0x1F3FD6),
        (Look::Night, 0x121212, 0xFFC53D),
        (Look::Garden, 0xF1EFE6, 0x1F4D3A),
    ] {
        let mut grounds = Vec::new();
        each(&ENGLISH.presentation(look), &mut |shown, _, _| {
            grounds.push(shown.ground())
        });
        let (last, others) = grounds.split_last().unwrap();
        assert_eq!((others[0], *last), (strong, strong), "{look:?}");
        assert!(others[1..].iter().all(|it| *it == ground), "{look:?}");
    }
}

#[test]
fn a_table_has_a_strong_line_below_its_head_and_thin_ones_between_its_rows() {
    for texts in [ENGLISH, ARABIC] {
        let is_arabic = texts.language == ARABIC.language;
        each(&texts.presentation(Look::Day), &mut |shown, page, _| {
            let (Some(table), Some(wanted)) = (shown.table(), &page.table) else {
                return;
            };
            assert!(is_same(&table.area, &wanted.area));
            let same = |some: &[f32], others: Vec<f32>| {
                some.len() == others.len()
                    && some
                        .iter()
                        .zip(others)
                        .all(|(one, other)| is_close(*one, other))
            };
            assert!(same(
                &table.heights,
                wanted.rows.iter().map(|it| it.height).collect()
            ));
            let (head, row) = (Some((2.0, 0x1F3FD6)), Some((1.0, 0xD5D8DE)));
            for (nth, cells) in table.rows.iter().enumerate() {
                let (above, below) = match nth {
                    0 => (None, head),
                    1 => (head, row),
                    _ => (row, row),
                };
                for cell in cells {
                    assert_eq!(cell.lines, [None, None, above, below], "row {nth}");
                    assert!(!cell.is_filled);
                    // The room to the next column is on the side where the text ends.
                    let beside = if is_arabic { [10.0, 0.0] } else { [0.0, 10.0] };
                    assert_eq!(
                        cell.around,
                        [beside[0], beside[1], wanted.around, wanted.around]
                    );
                }
            }
        });
    }
}

/// The app of a Mac puts a table that is marked as one from the right outside the slide, so the file holds the columns as they are seen.
#[test]
fn the_first_column_of_an_arabic_table_is_written_as_the_last() {
    for texts in [ENGLISH, ARABIC] {
        let seen = |mut of_a_row: Vec<String>| {
            if texts.language == ARABIC.language {
                of_a_row.reverse();
            }
            of_a_row
        };
        let widths = |some: &[f32]| some.iter().map(|it| it.round().to_string()).collect();
        let mut tables = 0;
        each(&texts.presentation(Look::Day), &mut |shown, page, _| {
            let (Some(table), Some(wanted)) = (shown.table(), &page.table) else {
                return;
            };
            tables += 1;
            assert!(!table.is_from_the_right);
            assert_eq!(seen(widths(&table.widths)), widths(&wanted.widths));
            for (cells, wanted) in table.rows.iter().zip(&wanted.rows) {
                let cells = cells.iter().map(|it| it.text.plain()).collect();
                assert_eq!(seen(cells), wanted.cells);
            }
        });
        assert_eq!(tables, 1);
    }
}

#[test]
fn the_line_below_the_head_of_a_column_has_the_strong_color() {
    let mut lines = Vec::new();
    each(&ENGLISH.presentation(Look::Day), &mut |shown, _, _| {
        lines.extend(shown.lines())
    });
    assert_eq!(lines.len(), 5, "two and three columns");
    for (area, color) in lines {
        assert_eq!(color, 0x1F3FD6);
        assert!(is_close(area.height, 2.0));
    }
}

/// The page for the notes is printed, so it has the colors of the day in every look.
#[test]
fn notes_are_dark_on_white() {
    let made = made(&ENGLISH.presentation(Look::Night));
    let deck = read(&made);
    let master = "ppt/notesMasters/notesMaster1.xml";
    let theme = &deck.nodes[deck.linked(master, "theme")[0]];
    let color = |name: &str| {
        let of_scheme = theme.named("a:clrScheme")[0].child(name).unwrap();
        of_scheme
            .child("a:srgbClr")
            .unwrap()
            .get("val")
            .unwrap()
            .to_owned()
    };
    let map = deck.nodes[master].child("p:clrMap").unwrap();
    assert_eq!(color(&format!("a:{}", map.get("tx1").unwrap())), "14161A");
    assert_eq!(color(&format!("a:{}", map.get("bg1").unwrap())), "FFFFFF");
}
