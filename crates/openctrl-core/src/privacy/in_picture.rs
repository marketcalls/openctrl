//! Finds what is private in a picture. A recognizer of the computer says which words are where, and those go through the same
//! rules as every other text. It can take one letter for another, so here more is covered than those rules would hide.

use super::find::{self, Found};
use super::plain::Plain;
use super::{MaskedPicture, Masker, ROUNDS};
use crate::screen::{Picture, Place, Word, visible};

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
        let seen = |word: &Word| Seen {
            text: visible(&word.text),
            place: word.place,
            is_covered: false,
        };
        let mut lines: Vec<Vec<Seen>> = lines
            .iter()
            .map(|line| line.iter().map(seen).collect())
            .collect();
        // First by the rules, because they need all words around it.
        self.cover_words(&mut lines)?;
        for line in &mut lines {
            for at in long_numbers(line) {
                line[at].is_covered = true;
            }
        }
        let words = lines.iter().flatten().filter(|word| word.is_covered);
        let mut places: Vec<Place> = words.map(|word| word.place).collect();
        for place in private {
            // In a long text only the words count, but then they have to be there.
            if place.height <= LINES || !places.iter().any(|word| is_inside(word, place)) {
                places.push(*place);
            }
        }
        MaskedPicture::cover(picture, &places)
    }

    /// Again and again, because something hidden can show that there is more. Nothing if that never ends.
    fn cover_words(&mut self, lines: &mut [Vec<Seen>]) -> Option<()> {
        for _ in 0..ROUNDS {
            let mut text = String::new();
            let mut parts = Vec::new();
            for (row, line) in lines.iter().enumerate() {
                for (at, word) in line.iter().enumerate() {
                    if at > 0 {
                        text.push(' ');
                    }
                    let from = text.len();
                    text += &word.text;
                    parts.push((from..text.len(), row, at));
                }
                text.push('\n');
            }
            let plain = Plain::new(&text);
            let found = find::all(plain.text(), &self.known, &self.mark);
            if found.is_empty() {
                return Some(());
            }
            let mut is_new = false;
            for Found { place, kind } in found {
                let written = plain.as_written(&place);
                let mut instead = Some(self.placeholder(kind, &plain.text()[place], None));
                for (part, row, at) in &parts {
                    let word = &mut lines[*row][*at];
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

/// Which words are a long number together. One digit that was read wrong is enough that the check digit no longer fits, so here
/// only the length counts. The numbers of a table stand further apart.
fn long_numbers(line: &[Seen]) -> Vec<usize> {
    let mut all = Vec::new();
    let mut from = 0;
    while from < line.len() {
        let mut to = from;
        let (mut letters, mut digits) = (0, 0);
        while let Some((more, real)) = line.get(to).and_then(|word| number(&word.text)) {
            if to > from && gap(&line[to - 1].place, &line[to].place) > line[to].place.height {
                break;
            }
            letters += more;
            digits += real;
            to += 1;
        }
        if letters >= LONG && digits >= DIGITS {
            all.extend(from..to);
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
        let mut reader = Decoder::new(Cursor::new(masked.png())).read_info().unwrap();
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
        ] {
            let after = covered(&[&format!("No {number} x")], &[]);
            let black = number.replace(|letter| letter != ' ', "#");
            assert_eq!(after, [format!("No {black} x")]);
        }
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
