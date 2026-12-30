//! Finds what is private in a picture. A recognizer of the computer says which words are where, and those go through the same
//! rules as every other text. It can take one letter for another, so here more is covered than those rules would hide.

use super::find::{self, Found, Kind};
use super::plain::Plain;
use super::tables::Column;
use super::{MaskedPicture, Masker, ROUNDS};
use crate::screen::{Picture, Place, Word, visible};
use std::ops::Range;

/// Points. One or two lines of text. Such a control is covered as a whole when there is something private in it.
const LINES: f32 = 60.0;
/// The shortest card number has twelve.
const LONG: usize = 12;
/// So many of them have to be real digits.
const DIGITS: usize = 8;

/// One recognized word, as the rules read it. Once it is covered, a placeholder or nothing stands there.
struct Seen {
    text: String,
    place: Place,
    is_covered: bool,
}

impl Masker {
    /// The picture for the AI. `private` are the places of controls with something private in them. Nothing if it cannot be made
    /// certain that all of it is covered.
    pub fn cover(
        &mut self,
        picture: &Picture,
        lines: &[Vec<Word>],
        private: &[Place],
    ) -> Option<MaskedPicture> {
        let mut words = Vec::new();
        let mut found = Vec::new();
        for line in lines {
            let first = words.len();
            words.extend(line.iter().map(|word| Seen {
                text: visible(&word.text),
                place: word.place,
                is_covered: false,
            }));
            found.push((first..words.len()).collect::<Vec<_>>());
        }
        // As they were found, and as a person reads them. What says that a number is a code stands beside it or above it.
        let rows = rows(&words, &found);
        for (kind, cell) in in_tables(&words, &rows) {
            let text = joined(&words, &cell);
            self.known.learn_below(kind, Plain::new(&text).text());
            let instead = self.placeholder(kind, Plain::new(&text).text(), text.clone(), false);
            let mut instead = Some(instead);
            for at in cell {
                words[at].is_covered = true;
                words[at].text = instead.take().unwrap_or_default();
            }
        }
        self.known.get_ready();
        let pairs = below(&words, &found);
        for lines in [&found, &rows, &pairs] {
            self.cover_words(&mut words, lines)?;
        }
        for row in &rows {
            for at in long_numbers(&words, row) {
                words[at].is_covered = true;
            }
        }
        let covered = words.iter().filter(|word| word.is_covered);
        let mut places: Vec<Place> = covered.map(|word| word.place).collect();
        for place in private {
            // In a long text only the words count, but then they have to be there.
            if place.height <= LINES || !places.iter().any(|word| is_inside(word, place)) {
                places.push(*place);
            }
        }
        MaskedPicture::cover(picture, &places)
    }

    /// Again and again, because something hidden can show that there is more. Nothing if that never ends.
    fn cover_words(&mut self, words: &mut [Seen], lines: &[Vec<usize>]) -> Option<()> {
        for _ in 0..ROUNDS {
            let mut text = String::new();
            let mut parts = Vec::new();
            for line in lines {
                for (place, at) in line.iter().enumerate() {
                    if place > 0 {
                        text.push(' ');
                    }
                    let from = text.len();
                    text += &words[*at].text;
                    parts.push((from..text.len(), *at));
                }
                text.push('\n');
            }
            let plain = Plain::new(&text);
            let found = find::all(plain.text(), &self.known, &self.mark.0, Vec::new());
            if found.is_empty() {
                return Some(());
            }
            let mut is_new = false;
            for Found { place, kind } in found {
                let written = plain.as_written(&place);
                let seen = &plain.text()[place];
                let mut instead = Some(self.placeholder(kind, seen, seen.into(), false));
                for (part, at) in &parts {
                    let word = &mut words[*at];
                    let is_hit = part.start < written.end && written.start < part.end;
                    if is_hit && !word.is_covered {
                        word.is_covered = true;
                        word.text = instead.take().unwrap_or_default();
                        is_new = true;
                    }
                }
            }
            self.known.get_ready();
            if !is_new {
                return None;
            }
        }
        None
    }
}

/// The lines that stand beside each other as one, from the left to the right, and the rows from the top to the bottom.
fn rows(words: &[Seen], lines: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let middle = |line: &[usize]| {
        let place = words[line[0]].place;
        place.y + place.height / 2.0
    };
    let mut lines: Vec<&Vec<usize>> = lines.iter().filter(|line| !line.is_empty()).collect();
    lines.sort_by(|one, other| middle(one).total_cmp(&middle(other)));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for line in lines {
        let beside = rows.last_mut().filter(|row| {
            let first = words[row[0]].place;
            (first.y..first.y + first.height).contains(&middle(line))
        });
        match beside {
            Some(row) => row.extend(line),
            None => rows.push(line.clone()),
        }
    }
    for row in &mut rows {
        row.sort_by(|one, other| words[*one].place.x.total_cmp(&words[*other].place.x));
    }
    rows
}

fn joined(words: &[Seen], cell: &[usize]) -> String {
    let texts: Vec<_> = cell.iter().map(|at| words[*at].text.as_str()).collect();
    texts.join(" ")
}

/// The cells of a table that stand below a heading such as "Password", and what they are.
fn in_tables(words: &[Seen], rows: &[Vec<usize>]) -> Vec<(Kind, Vec<usize>)> {
    /// Times the height of its text. A larger gap ends a table.
    const LONGEST_GAP: f32 = 5.0;
    let mut found = Vec::new();
    let mut headings = Vec::new();
    let mut last: Option<Place> = None;
    for row in rows {
        let is_apart = |one: &usize, next: &usize| {
            let (one, next) = (&words[*one].place, &words[*next].place);
            gap(one, next) > next.height * 0.8
        };
        let cells: Vec<_> = row.chunk_by(|one, next| !is_apart(one, next)).collect();
        // A single text beside nothing is no row.
        if cells.len() < 2 {
            continue;
        }
        let first = words[row[0]].place;
        if last.is_some_and(|last| first.y - last.y > last.height * LONGEST_GAP) {
            headings.clear();
        }
        last = Some(first);
        let texts: Vec<_> = cells.iter().map(|cell| joined(words, cell)).collect();
        for (at, cell) in cells.into_iter().enumerate() {
            let (from, to) = (words[cell[0]].place, words[cell[cell.len() - 1]].place);
            let part = from.x..to.x + to.width;
            let is_there = |other: &Range<f32>| part.start < other.end && other.start < part.end;
            let text = Plain::new(&texts[at]);
            let beside = || {
                let others = texts.iter().enumerate().filter(|(other, _)| *other != at);
                others.map(|(_, text)| text.as_str()).collect()
            };
            if let Some(column) = Column::new(text.text(), beside) {
                headings.retain(|(_, it)| !is_there(it));
                headings.push((column, part));
                continue;
            }
            let above = headings.iter().find(|(_, it)| is_there(it));
            if let Some(kind) = above.and_then(|(column, _)| column.kind(text.text())) {
                found.push((kind, cell.to_vec()));
            }
        }
    }
    found
}

/// Every line with the nearest one below it, and then an empty one.
fn below(words: &[Seen], lines: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let place = |line: &Vec<usize>| {
        let (first, last) = (words[*line.first()?].place, words[*line.last()?].place);
        let width = last.x + last.width - first.x;
        Some(Place { width, ..first })
    };
    let mut pairs = Vec::new();
    for line in lines {
        let Some(above) = place(line) else { continue };
        let is_below = |it: &Place| {
            let down = it.y - (above.y + above.height / 2.0);
            let is_near = down > 0.0 && down < above.height.max(it.height) * 3.0;
            is_near && it.x < above.x + above.width && above.x < it.x + it.width
        };
        let others = lines.iter().filter_map(|line| Some((line, place(line)?)));
        let others = others.filter(|(_, place)| is_below(place));
        if let Some((next, _)) = others.min_by(|one, other| one.1.y.total_cmp(&other.1.y)) {
            pairs.extend([line.clone(), next.clone(), Vec::new()]);
        }
    }
    pairs
}

/// Which words are a long number together. One digit that was read wrong is enough that the check digit no longer fits, so here
/// only the length counts. The numbers of a table stand further apart.
fn long_numbers(words: &[Seen], row: &[usize]) -> Vec<usize> {
    let mut all = Vec::new();
    let mut from = 0;
    while from < row.len() {
        let mut to = from;
        let (mut letters, mut digits) = (0, 0);
        while let Some((more, real)) = row.get(to).and_then(|at| number(&words[*at].text)) {
            let place = &words[row[to]].place;
            if to > from && gap(&words[row[to - 1]].place, place) > place.height {
                break;
            }
            letters += more;
            digits += real;
            to += 1;
        }
        if letters >= LONG && digits >= DIGITS {
            all.extend(&row[from..to]);
        }
        from = to.max(from + 1);
    }
    all
}

/// How many letters could be digits, and how many are. Nothing if there is anything else in the word.
fn number(word: &str) -> Option<(usize, usize)> {
    const LOOK_LIKE_DIGITS: &str = "OoQDIl|SsZzBGg";
    let (mut letters, mut digits) = (0, 0);
    let word = word.trim_matches(|letter: char| !letter.is_alphanumeric() && letter != '|');
    for letter in word.chars().filter(|letter| *letter != '-') {
        let is_digit = letter.is_numeric();
        if !is_digit && !LOOK_LIKE_DIGITS.contains(letter) {
            return None;
        }
        letters += 1;
        digits += usize::from(is_digit);
    }
    (letters > 0).then_some((letters, digits))
}

fn gap(one: &Place, next: &Place) -> f32 {
    next.x - (one.x + one.width)
}

fn is_inside(word: &Place, place: &Place) -> bool {
    let (x, y) = (word.x + word.width / 2.0, word.y + word.height / 2.0);
    (place.x..=place.x + place.width).contains(&x)
        && (place.y..=place.y + place.height).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::super::tests::tables::PRIVATE;
    use super::*;
    use png::{ColorType, Decoder, Encoder};
    use std::io::Cursor;

    /// Every letter is one point wide, every line two points high.
    fn page(lines: &[&str]) -> Vec<Vec<Word>> {
        let line = |(row, line): (usize, &&str)| {
            let mut words = Vec::new();
            let mut at = 0;
            for word in line.split(' ') {
                let width = word.chars().count();
                if width > 0 {
                    words.push(Word {
                        text: word.into(),
                        place: place(at as f32, row as f32 * 2.0, width as f32, 2.0),
                    });
                }
                at += width + 1;
            }
            words
        };
        lines.iter().enumerate().map(line).collect()
    }

    fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    fn white(width: u32, height: u32) -> Picture {
        let mut png = Vec::new();
        let mut encoder = Encoder::new(&mut png, width, height);
        encoder.set_color(ColorType::Grayscale);
        let mut writer = encoder.write_header().unwrap();
        let pixels = vec![255; (width * height) as usize];
        writer.write_image_data(&pixels).unwrap();
        writer.finish().unwrap();
        Picture {
            png: png.into(),
            place: place(0.0, 0.0, width as f32, height as f32),
        }
    }

    /// The lines with # for every letter that is black.
    fn covered(lines: &[&str], private: &[Place]) -> Vec<String> {
        let width = lines.iter().map(|line| line.chars().count()).max().unwrap() + 1;
        let picture = white(width as u32, lines.len() as u32 * 2);
        let masked = Masker::new(None)
            .cover(&picture, &page(lines), private)
            .expect("a picture");
        let mut reader = Decoder::new(Cursor::new(masked.file()))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut pixels).unwrap();
        let line = |(row, line): (usize, &&str)| {
            let letter = |(at, letter)| {
                let is_black = pixels[row * 2 * width + at] == 0;
                if is_black { '#' } else { letter }
            };
            line.chars().enumerate().map(letter).collect()
        };
        lines.iter().enumerate().map(line).collect()
    }

    /// The words that are black.
    fn black(lines: &[Vec<Word>], private: &[Place], size: (u32, u32)) -> Vec<String> {
        let picture = white(size.0, size.1);
        let masked = Masker::new(None).cover(&picture, lines, private).unwrap();
        let mut reader = Decoder::new(Cursor::new(masked.file()))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut pixels).unwrap();
        let middle = |place: &Place| {
            let row = (place.y + place.height / 2.0) as usize;
            row * size.0 as usize + (place.x + place.width / 2.0) as usize
        };
        let words = lines.iter().flatten();
        let black = words.filter(|word| pixels[middle(&word.place)] == 0);
        black.map(|word| word.text.clone()).collect()
    }

    #[test]
    fn what_would_be_hidden_in_a_text_is_black_in_the_picture() {
        assert_eq!(
            covered(
                &[
                    "Card 4111 1111 1111 1111 of Sam",
                    "Your code is 482913",
                    "Total 12"
                ],
                &[]
            ),
            [
                "Card #### #### #### #### of Sam",
                "Your code is ######",
                "Total 12"
            ]
        );
    }

    /// The same table that every other text is tested with.
    #[test]
    fn nothing_that_is_hidden_in_a_text_can_be_seen_in_a_picture() {
        for parts in PRIVATE {
            let marked = parts.concat();
            let text = marked.replace(['«', '»'], "");
            let mut is_private = false;
            let mut wanted = String::new();
            for letter in marked.chars() {
                match letter {
                    '«' => is_private = true,
                    '»' => is_private = false,
                    letter if is_private && !letter.is_whitespace() => wanted.push('#'),
                    letter => wanted.push(letter),
                }
            }
            let after = covered(&text.split('\n').collect::<Vec<_>>(), &[]).join("\n");
            let shows = |(wanted, after): (char, char)| wanted == '#' && after != '#';
            let shown = wanted.chars().zip(after.chars()).any(shows);
            assert!(!shown, "{wanted}\n{after}");
        }
    }

    /// The last group was read wrong, so no check digit fits any more.
    #[test]
    fn a_long_number_is_covered_also_if_it_was_read_wrong() {
        for number in [
            "(4111 l111 1111 11O2),",
            "4111 l111 1111 11O2",
            "4111111111111112",
            "4111-1111-1111-1112",
            "4111 1g11 1111 1B12",
            "४१११ ११११ ११११ ११२२",
            "41111111\u{200b}11111112",
            // The shortest one.
            "5O18 0000 0009",
        ] {
            let after = covered(&[&format!("No {number} x")], &[]);
            let black = number.replace(|letter| letter != ' ', "#");
            assert_eq!(after, [format!("No {black} x")]);
        }
        // Another number in front of it, further away.
        let after = covered(&["12    5O18 0000 0009"], &[]);
        assert_eq!(after, ["12    #### #### ####"]);
        // One that is too short for a card.
        let short = ["No 5O18 0000 009 x"];
        assert_eq!(covered(&short, &[]), short);
    }

    #[test]
    fn the_numbers_of_a_table_and_a_date_stay() {
        let lines = [
            "1200    3400    5600    7800",
            "2026-12-29 05:02 PM",
            "BOSS SOS ZOO GOGO",
        ];
        assert_eq!(covered(&lines, &[]), lines);
    }

    #[test]
    fn a_control_with_something_private_is_covered_as_a_whole() {
        let lines = ["Name Sam", "Word abcdef"];
        let field = place(5.0, 2.0, 6.0, 2.0);
        assert_eq!(covered(&lines, &[field]), ["Name Sam", "Word ######"]);
        // Also what is beside the part that was found in it. Nobody knows whether all of it was found.
        let lines = ["Name Sam", "Word 4111111111111111 x"];
        let field = place(5.0, 2.0, 18.0, 2.0);
        assert_eq!(
            covered(&lines, &[field]),
            ["Name Sam", "Word ##################"]
        );
    }

    /// The recognizer finds what stands beside each other as two lines, in any order.
    #[test]
    fn words_beside_each_other_belong_together() {
        let apart = |texts: &[(&str, f32, f32)]| {
            let line = |(text, x, y): &(&str, f32, f32)| {
                let mut line = page(&[text]).remove(0);
                line.iter_mut().for_each(|word| {
                    word.place.x += x;
                    word.place.y += y;
                });
                line
            };
            texts.iter().map(line).collect::<Vec<_>>()
        };
        let lines = apart(&[
            ("tulip77garden", 20.0, 2.0),
            ("Notes", 0.0, 6.0),
            ("Password:", 2.0, 2.4),
        ]);
        let words = black(&lines, &[], (60, 10));
        assert_eq!(words, ["tulip77garden"]);
        // One below the other, with something else beside each of them.
        let lines = apart(&[
            ("Verification code", 0.0, 0.0),
            ("Phone", 30.0, 0.0),
            ("482913", 0.0, 2.0),
            ("Home", 30.0, 2.0),
        ]);
        assert_eq!(black(&lines, &[], (60, 10)), ["482913"]);
        // The nearest one below it counts, and what stands in another column does not.
        let lines = apart(&[
            ("Verification code", 0.0, 0.0),
            ("Phone", 30.0, 0.0),
            ("Home", 30.0, 1.9),
            ("482913", 0.0, 2.0),
            ("Resend it", 0.0, 4.0),
        ]);
        assert_eq!(black(&lines, &[], (60, 10)), ["482913"]);
        let lines = apart(&[
            ("Verification code", 0.0, 0.0),
            ("Phone", 30.0, 0.0),
            ("Home", 30.0, 2.0),
            ("Work", 30.0, 4.0),
            ("Orders", 30.0, 6.0),
            ("482913", 0.0, 20.0),
        ]);
        assert_eq!(black(&lines, &[], (60, 24)), [""; 0]);
        // A box for each digit, and another column beside them.
        let mut boxes = vec![("Verification code", 0.0, 0.0)];
        let digits = ["4", "8", "2", "9", "1", "3"];
        boxes.extend(
            digits
                .iter()
                .zip(1..)
                .map(|(it, row)| (*it, 0.0, row as f32 * 2.0)),
        );
        boxes.extend((0..7).map(|row| ("Home", 30.0, row as f32 * 2.0)));
        assert_eq!(black(&apart(&boxes), &[], (60, 14)), digits);
    }

    #[test]
    fn a_column_below_a_private_heading_is_black() {
        let table = [
            "Site      User     Password      City",
            "Mail      sam      Sunshine42    Pune",
            "Bank      sam      sunshine      Agra",
            "",
            "Shop      kim      blue kite     Agra",
            "Zoo       kim      none          Agra",
        ];
        let black = [
            "Site      User     Password      City",
            "Mail      sam      ##########    Pune",
            "Bank      sam      ########      Agra",
            "",
            "Shop      kim      #### ####     Agra",
            "Zoo       kim      none          Agra",
        ];
        assert_eq!(covered(&table, &[]), black);
        // What stands beside a heading tells what it means.
        let places = [
            "Name      PIN       City",
            "Ravi      560001    Pune",
            "Mina      411001    Agra",
        ];
        assert_eq!(covered(&places, &[]), places);
        // Far below it something else begins.
        let two = [
            "Site      Password",
            "Mail      sunshine",
            "",
            "",
            "",
            "",
            "",
            "",
            "Milk      two bottles",
        ];
        assert_eq!(covered(&two, &[])[8].trim_end(), two[8]);
        // Another heading in the same column counts from there on.
        let two = [
            "Site      Password",
            "Mail      sunshine",
            "Site      PIN",
            "Door      ready",
        ];
        assert_eq!(covered(&two, &[])[3].trim_end(), two[3]);
        // A page to sign in is no table.
        let page = ["Sign in", "Password", "Remember this", "Another way"];
        assert_eq!(covered(&page, &[]), page);
    }

    /// A page with one card number in it does not turn black, unless nobody found where the number is.
    #[test]
    fn in_a_long_text_only_the_words_are_covered() {
        let whole = place(0.0, 0.0, 60.0, 70.0);
        let found = ["Card 4111 1111 1111 1111", "of Sam"];
        assert_eq!(
            covered(&found, &[whole]),
            ["Card #### #### #### ####", "of Sam"]
        );
        assert_eq!(
            covered(&["Card x", "of Sam"], &[whole]),
            ["######", "######"]
        );
    }

    /// What the list of controls has shown to be private is known.
    #[test]
    fn a_known_value_is_covered_wherever_it_stands() {
        let mut masker = Masker::new(Some("my password is tulip77garden"));
        let lines = page(&["hello tulip77garden"]);
        let masked = masker.cover(&white(20, 2), &lines, &[]).unwrap();
        let plain = Masker::new(None).cover(&white(20, 2), &lines, &[]).unwrap();
        assert_ne!(masked, plain);
    }

    #[test]
    fn a_picture_that_cannot_be_read_is_none() {
        let broken = Picture {
            png: b"no picture".as_slice().into(),
            place: place(0.0, 0.0, 9.0, 9.0),
        };
        assert_eq!(Masker::new(None).cover(&broken, &[], &[]), None);
    }
}
