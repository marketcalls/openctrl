use super::*;
use crate::picture::PictureFile;
use openctrl_core::slides::{Column, Look, Number, Picture};
use openctrl_picture::Letters;

/// Numbers that look like chance and are the same in every run.
struct Chance(u32);

impl Chance {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as usize % end
    }

    /// Up to so many letters, often only a few, in one of several scripts.
    fn text(&mut self, most: usize) -> String {
        let words = [
            ["water", "a", "well", "groundwater-level", "of", "pH"],
            ["पानी", "का", "प्रदूषण", "हर", "नदी", "4"],
            ["மாசுபாடு", "நீர்", "ஒரு", "கிணற்றில்", "உள்ள", "4%"],
            ["ماء", "النهر", "من", "القرية", "في", "8"],
            [
                "Wasserverschmutzungsmessgerät",
                "im",
                "Dorf",
                "und",
                "so",
                "5",
            ],
        ][self.below(5)];
        let end = self.below(most) / (1 + self.below(3));
        let mut text = words[self.below(6)].to_owned();
        while text.chars().count() < end {
            text += if self.below(40) == 0 { "\n" } else { " " };
            text += words[self.below(6)];
        }
        text.chars()
            .take(most)
            .collect::<String>()
            .trim()
            .to_owned()
    }

    fn texts(&mut self, most: usize) -> Vec<String> {
        (0..1 + self.below(most)).map(|_| self.text(200)).collect()
    }

    fn slide(&mut self) -> Slide {
        let sizes = [Size::Normal, Size::Normal, Size::Larger, Size::Smaller];
        let mut slide = Slide {
            title: self.text(200),
            title_size: sizes[self.below(4)],
            text_size: sizes[self.below(4)],
            ..Slide::default()
        };
        if self.below(3) == 0 {
            slide.under = self.text(200);
        }
        if self.below(12) == 0 {
            slide.title.clear();
        }
        match self.below(6) {
            0 => slide.points = self.texts(8),
            1 => {
                for _ in 0..2 + self.below(2) {
                    let most = [200, 30, 30, 30, 30][self.below(5)];
                    let (title, points) = (self.text(most), self.texts(8));
                    slide.columns.push(Column { title, points });
                }
            }
            2 => {
                slide.number = Some(Number {
                    value: self.text(20),
                    about: if self.below(5) == 0 {
                        String::new()
                    } else {
                        self.text(200)
                    },
                });
            }
            3 => {
                let (rows, cells) = (2 + self.below(7), 1 + self.below(6));
                let longest = if self.below(3) == 0 { 100 } else { 25 };
                let mut row = |_| (0..cells).map(|_| self.text(longest)).collect();
                slide.table = (0..rows).map(&mut row).collect();
            }
            4 => {
                slide.picture = Some(Picture::Kept("one".into()));
                slide.points = self.texts(8);
            }
            _ => {}
        }
        slide
    }
}

/// Where its letters are. The line of a number is less high than its font, so there it is the letters themselves.
fn seen(words: &Words) -> Area {
    let text = words.text_area();
    if words.role == Role::Number {
        let height = 0.97 * words.letters.size;
        return area(text.x, text.bottom() - height, text.width, height);
    }
    text
}

fn is_sound(page: &Page, number: usize) {
    let (layout, inside) = (page.layout, 0.05);
    let name = format!("slide {number}, {layout:?}");
    let sheet = area(0.0, 0.0, look::SHEET.0, look::SHEET.1).grown(inside);
    let holds = |one: &Area, other: &Area| {
        let (begins, ends) = (
            one.x <= other.x && one.y <= other.y,
            one.right() >= other.right(),
        );
        begins && ends && one.bottom() >= other.bottom()
    };
    let end = if layout.has_foot() {
        layout::FOOT
    } else {
        look::SHEET.1 - look::EDGE
    };
    let room = area(look::EDGE, look::EDGE, layout.width(), end - look::EDGE).grown(inside);
    let mut all: Vec<Area> = page.lines.clone();
    all.extend(page.table.iter().map(|table| table.area));
    for words in &page.texts {
        assert!(
            holds(&sheet, &words.area),
            "{name}: the box of {:?}: {:?}",
            words.role,
            words.area
        );
        let seen = seen(words);
        let has_room = words.height <= words.area.height + inside;
        assert!(has_room, "{name}: {words:?}");
        if words.role != Role::Name {
            all.push(seen);
        }
    }
    if let Some(table) = &page.table {
        let (width, height): (f32, f32) = (
            table.widths.iter().sum(),
            table.rows.iter().map(|row| row.height).sum(),
        );
        assert!(
            (width - table.area.width).abs() < inside
                && (height - table.area.height).abs() < inside
        );
    }
    boxes_are_apart(page, &name);
    for (nth, one) in all.iter().enumerate() {
        assert!(holds(&room, one), "{name}: {one:?} is not in {room:?}");
        for other in &all[nth + 1..] {
            let shared = one.shared_with(other);
            let is_free = shared.is_none_or(|it| it.width.min(it.height) < inside);
            assert!(is_free, "{name}: {one:?} and {other:?}");
        }
    }
}

/// A box that lies over another one catches the click that was meant for it.
fn boxes_are_apart(page: &Page, name: &str) {
    // The box of a big number is as high as the font, which has much room above the digits.
    let texts = page.texts.iter().filter(|it| it.role != Role::Number);
    let boxes: Vec<_> = texts.map(|it| (it.role, it.area)).collect();
    for (nth, (role, one)) in boxes.iter().enumerate() {
        for (other_role, other) in &boxes[nth + 1..] {
            let shared = one.shared_with(other);
            let is_free = shared.is_none_or(|it| it.width.min(it.height) < 0.05);
            assert!(
                is_free,
                "{name}: {role:?} {one:?} and {other_role:?} {other:?}"
            );
        }
    }
}

fn of_slides(slides: Vec<Slide>) -> Presentation {
    Presentation {
        name: "Water pollution".into(),
        look: Look::Day,
        slides,
        ..Presentation::default()
    }
}

fn laid_out(presentation: &Presentation, measure: &Measure) -> (Vec<Page>, Vec<Divided>) {
    pages(presentation, measure, &Signal::default()).expect("nobody stops it")
}

#[test]
fn nothing_stands_outside_or_over_something_else() {
    let mut chance = Chance(7);
    let slides: Vec<Slide> = (0..250).map(|_| chance.slide()).collect();
    // The fonts of this computer take much longer, so they get fewer slides.
    for (letters, many) in [(Letters::none(), 250), (Letters::new(), 80)] {
        let measure = Measure::new(&letters);
        // Alone, each of them is the first slide. Together, each of them is one of the others.
        for presentation in [
            of_slides(slides[..many].to_vec()),
            of_slides(vec![slides[0].clone()]),
            of_slides(vec![slides[1].clone()]),
        ] {
            let (pages, _) = laid_out(&presentation, &measure);
            assert!(pages.len() >= presentation.slides.len());
            for (number, page) in (1..).zip(&pages) {
                is_sound(page, number);
            }
        }
    }
}

#[test]
fn everything_is_there_once_and_in_its_order() {
    let mut chance = Chance(11);
    let slides: Vec<Slide> = (0..250).map(|_| chance.slide()).collect();
    let measure = Measure::new(&Letters::none());
    let (pages, divided) = laid_out(&of_slides(slides.clone()), &measure);
    let mut pages = pages.into_iter();
    for (number, slide) in (1..).zip(slides) {
        let many = divided.iter().find(|it| it.slide == number);
        let many = many.map_or(1, |it| it.now.clone().count());
        let parts: Vec<Page> = pages.by_ref().take(many).collect();
        let points: Vec<_> = parts
            .iter()
            .flat_map(|it| it.slide.points.clone())
            .collect();
        assert_eq!(points, slide.points);
        let rows = parts
            .iter()
            .flat_map(|it| it.slide.table.iter().skip(1).cloned());
        assert_eq!(
            rows.collect::<Vec<_>>(),
            slide.table.get(1..).unwrap_or_default()
        );
        for (nth, column) in slide.columns.iter().enumerate() {
            let parts = parts
                .iter()
                .flat_map(|it| it.slide.columns[nth].points.clone());
            assert_eq!(parts.collect::<Vec<_>>(), column.points);
        }
        for (nth, part) in parts.iter().enumerate() {
            assert_eq!(part.slide.title, slide.title);
            assert_eq!(
                part.slide.picture.is_some(),
                slide.picture.is_some() && nth == 0
            );
            assert_eq!(part.slide.under, if nth == 0 { &*slide.under } else { "" });
            assert_eq!(part.slide.table.first(), slide.table.first());
        }
    }
    assert_eq!(pages.count(), 0);
}

/// Every change of a presentation writes all of it again, from the slides as they stand in the file. Nobody wants the others to look
/// different then.
#[test]
fn a_file_that_is_written_again_is_the_same() {
    let mut chance = Chance(23);
    let river = crate::tests::samples::river().expect("it can be drawn");
    let picture = |_: &str| {
        Some(PictureFile {
            bytes: river.clone(),
            about: String::new(),
        })
    };
    let (none, own) = (Letters::none(), Letters::new());
    let written = |presentation: &Presentation, letters: &Letters| {
        let signal = Signal::default();
        crate::make(presentation, letters, &picture, &signal).expect("it has room")
    };
    let mut slides =
        std::iter::repeat_with(|| chance.slide()).filter(|it| it.goes_together().is_ok());
    let mut divided = 0;
    for nth in 0..60 {
        // The fonts of this computer take longer.
        let letters = if nth < 50 { &none } else { &own };
        let once = written(&of_slides(slides.by_ref().take(4).collect()), letters);
        let again = written(&once.presentation, letters);
        divided += once.divided.len();
        assert_eq!(again.divided, []);
        assert!(again.presentation == once.presentation);
        assert!(again.bytes == once.bytes, "{:?}", once.divided);
    }
    assert!(divided > 40, "{divided}");
}

/// The numbers that are drawn for the owner.
#[test]
fn a_usual_slide_looks_as_it_is_drawn() {
    let measure = Measure::new(&Letters::none());
    let points = Slide {
        title: "Where the dirt comes from".into(),
        points: vec![
            "One short point".into(),
            "Another one".into(),
            "And a third".into(),
        ],
        ..Slide::default()
    };
    let first = Slide {
        title: "Clean water".into(),
        under: "For every village".into(),
        ..Slide::default()
    };
    let (pages, divided) = laid_out(&of_slides(vec![first, points]), &measure);
    assert!(divided.is_empty());
    let of = |page: usize, role: Role| {
        let words = pages[page].texts.iter().find(|it| it.role == role).unwrap();
        (words.text_area(), words.letters.size)
    };
    let (title, size) = of(0, Role::FirstTitle);
    assert_eq!(
        (title.x, title.y, title.width, size),
        (40.0, 40.0, 560.0, 54.0)
    );
    let (under, size) = of(0, Role::FirstUnder);
    assert_eq!((under.x, under.bottom(), size), (40.0, 320.0, 18.0));
    let (title, size) = of(1, Role::Title);
    assert_eq!(
        (title.x, title.y, title.height, size),
        (40.0, 40.0, 34.0, 28.0)
    );
    let (points, size) = of(1, Role::Points);
    assert_eq!((points.x, points.width, size), (180.0, 408.0, 18.0));
    // Three lines of 25 and twice 14, and as much room above as below.
    assert_eq!(points.height, 103.0);
    let (above, below) = (points.y - title.bottom(), layout::FOOT - points.bottom());
    assert!((above - below).abs() < 0.01, "{above} {below}");
}

fn rows(rows: &[&[&str]]) -> Vec<Vec<String>> {
    let cells = |row: &&[&str]| row.iter().map(|cell| (*cell).into()).collect();
    rows.iter().map(cells).collect()
}

/// As many rows as the steps offer, with short words in them.
#[test]
fn a_full_table_with_short_words_stays_on_one_slide() {
    let many = |head: [&str; 2], row: [&str; 2]| {
        let mut all = vec![head.map(str::to_owned).to_vec()];
        all.extend((1..8).map(|nth| vec![format!("{} {nth}", row[0]), row[1].to_owned()]));
        all
    };
    let towns = rows(&[
        &["Town", "Wells", "Tested", "Clean", "Repaired", "Next visit"],
        &["Upper village", "12", "9", "7", "2", "March"],
        &["Lower village", "8", "8", "3", "4", "April"],
        &["Old mill", "3", "1", "1", "0", "April"],
        &["School hill", "5", "5", "4", "1", "May"],
    ]);
    let mut more_towns = towns.clone();
    more_towns.extend(towns[1..4].to_vec());
    let tables = [
        many(["What it is for", "Price"], ["Test of a well", "40"]),
        many(["எதற்காக", "விலை"], ["கிணறு சோதனை", "40"]),
        many(["किसके लिए", "दाम"], ["कुएँ की जाँच", "40"]),
        towns,
        more_towns,
    ];
    for letters in [Letters::none(), Letters::new()] {
        let measure = Measure::new(&letters);
        for table in &tables {
            let slide = Slide {
                title: "Prices".into(),
                table: table.clone(),
                ..Slide::default()
            };
            let (pages, _) = laid_out(&of_slides(vec![Slide::default(), slide]), &measure);
            assert_eq!(pages.len(), 2, "{table:?}");
            let size = pages[1].table.as_ref().unwrap().letters.size;
            assert!(size * look::POINTS >= 12.0, "{size}: {table:?}");
        }
    }
}

/// Long words are usual in some languages, and a column is narrow.
#[test]
fn a_long_word_stays_in_one_piece_in_a_column_and_beside_a_picture() {
    let column = |title: &str| Column {
        title: title.into(),
        points: vec!["Wasserversorgungsbetriebe".into(), "Gut".into()],
    };
    let titles = [
        "Abwasserbehandlungsanlage",
        "Dorf und Stadt",
        "Wissenschaftskommunikation",
    ];
    let columns = Slide {
        columns: titles.map(column).to_vec(),
        ..Slide::default()
    };
    let beside_picture = Slide {
        title: "Wissenschaftskommunikation im Dorf".into(),
        points: vec!["Abwasserbehandlungsanlagen".into()],
        picture: Some(Picture::Kept("one".into())),
        ..Slide::default()
    };
    for letters in [Letters::none(), Letters::new()] {
        let measure = Measure::new(&letters);
        let slides = vec![Slide::default(), columns.clone(), beside_picture.clone()];
        let (pages, divided) = laid_out(&of_slides(slides), &measure);
        assert!(divided.is_empty());
        for words in pages.iter().flat_map(|it| &it.texts) {
            let name = format!("{:?} at {}", words.paragraphs, words.letters.size);
            assert!(words.keeps_words, "{name}");
            let limit = if words.role == Role::Name { 0.0 } else { 15.0 };
            assert!(words.letters.size * look::POINTS >= limit, "{name}");
        }
        // All heads end above their line.
        let heads = pages[1]
            .texts
            .iter()
            .filter(|it| it.role == Role::ColumnHead);
        let ends: Vec<f32> = heads.map(|it| it.text_area().bottom()).collect();
        let line = pages[1].lines[0].y;
        assert!(
            ends.iter()
                .all(|end| (line - end - look::AROUND_HEAD_LINE).abs() < 0.01)
        );
    }
}

/// The name at the bottom is small already. It rather ends early than that nobody can read it.
#[test]
fn a_long_name_at_the_bottom_stays_readable() {
    let slides = vec![
        Slide::default(),
        Slide {
            title: "Usual".into(),
            ..Slide::default()
        },
        Slide {
            title: "Picture".into(),
            picture: Some(Picture::Kept("one".into())),
            ..Slide::default()
        },
        Slide::default(),
    ];
    let long =
        "What the village found in its wells, rivers and ponds, and what the council does now";
    let names = [
        ("Water pollution", true),
        (long, true),
        (
            "村の井戸と川と池で見つかったものと、これから村がすることについてのお知らせと会議の予定と質問への答えと",
            true,
        ),
        ("W".repeat(150).leak() as &str, false),
    ];
    for letters in [Letters::none(), Letters::new()] {
        let measure = Measure::new(&letters);
        for (name, is_there) in names {
            let presentation = Presentation {
                name: name.into(),
                ..of_slides(slides.clone())
            };
            let (pages, _) = laid_out(&presentation, &measure);
            for page in &pages[1..3] {
                let shown = page.texts.iter().find(|it| it.role == Role::Name);
                assert_eq!(shown.is_some(), is_there, "{name}");
                let Some(shown) = shown else { continue };
                assert!(shown.step >= -look::STEPS_TO_FIT, "{name}: {}", shown.step);
                assert!(shown.height <= shown.letters.line + 0.01, "{name}");
                let text = &shown.paragraphs[0];
                let Some(begin) = text.strip_suffix('…') else {
                    assert_eq!(text, name);
                    continue;
                };
                let rest = name.strip_prefix(begin).expect("its beginning");
                let is_whole = !name.is_ascii() || rest.starts_with([' ', ',']);
                assert!(is_whole && begin.chars().count() > 15, "{text}");
            }
        }
        // The long one is cut beside a picture, where there is half of the width.
        let presentation = Presentation {
            name: long.into(),
            ..of_slides(slides.clone())
        };
        let (pages, _) = laid_out(&presentation, &measure);
        let name = pages[2].texts.iter().find(|it| it.role == Role::Name);
        assert!(name.expect("it is there").paragraphs[0].ends_with('…'));
    }
}

/// A number that is too long for its line says nothing about the text below it, which has all the room that it needs.
#[test]
fn a_long_number_does_not_make_its_text_too_small_to_read() {
    let slide = Slide {
        title: "The river".into(),
        number: Some(Number {
            value: "1,234,567,890 litres".into(),
            about: "of water leave the village every year, and nobody has measured what is in it"
                .into(),
        }),
        ..Slide::default()
    };
    let letters = Letters::none();
    let measure = Measure::new(&letters);
    let (pages, _) = laid_out(&of_slides(vec![slide]), &measure);
    let step = |role| {
        let words = pages[0].texts.iter().find(|it| it.role == role);
        words.expect("it is on the slide").step
    };
    assert!(step(Role::Number) < -look::STEPS_TO_FIT);
    assert!(step(Role::About) >= -look::STEPS_TO_FIT);
}
