//! A white strip below the picture that says when and where it was taken, and what the person wants to say about it.

use super::frame::{Side, depth};
use super::places::{Places, scale_of};
use super::{Size, sane};
use crate::draw::Letters;
use crate::mark::Style;
use crate::pixels::{new_picture, put_over};
use crate::sheet::{Caption, Sheet};
use openctrl_core::editor::{Color, Point, Tool};
use tiny_skia::{Paint, Pixmap, Rect, Transform};

/// In points: of the letters, of a line with its room, and of the room above, below and beside all of them.
const LETTERS: f32 = 13.0;
const LINE: f32 = 20.0;
const ROOM: f32 = 9.0;
const SIDES: f32 = 14.0;
/// Between the date and the name of the app, if both are in one line.
const GAP: f32 = 24.0;
/// Nobody reads more than that below a picture.
const MOST_LINES: usize = 12;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// What stands in the strip. How many lines it takes is guessed from the number of letters, because where the sheet lies has to be
/// known without any font.
struct Strip {
    date: String,
    app: String,
    words: String,
    /// The lines for the words, and for the date and the app.
    for_words: usize,
    for_facts: usize,
}

impl Strip {
    fn of(caption: &Caption, sheet: &Sheet) -> Strip {
        let plain = |words: &str| words.split_whitespace().collect::<Vec<_>>().join(" ");
        let date = if caption.date {
            date(sheet.about.taken)
        } else {
            String::new()
        };
        let app = if caption.app {
            plain(&sheet.about.app)
        } else {
            String::new()
        };
        let words = plain(&caption.words);
        let wide = room_across(sheet);
        let for_words = match guess(&words) {
            0.0 => 0,
            // Lines do not end where the strip ends, but where a word does.
            long => ((long * 1.12 / wide).ceil() as usize).clamp(1, MOST_LINES),
        };
        let for_facts = match (date.is_empty(), app.is_empty()) {
            (true, true) => 0,
            (false, false) if guess(&date) + guess(&app) + GAP > wide => 2,
            _ => 1,
        };
        Strip {
            date,
            app,
            words,
            for_words,
            for_facts,
        }
    }

    fn lines(&self) -> usize {
        self.for_words + self.for_facts
    }
}

/// How wide the strip is for words, in points.
fn room_across(sheet: &Sheet) -> f32 {
    let edges = sheet.whole.edges.as_ref();
    let sides = edges.map_or(0.0, |edges| {
        depth(edges, Side::Left) + depth(edges, Side::Right)
    });
    (sheet.ground.width() as f32 / scale_of(sheet) - 2.0 * SIDES - sides).max(LETTERS)
}

/// How many points wide the words are about. Rather too many than too few.
fn guess(words: &str) -> f32 {
    let wide = |letter: char| match letter {
        'i' | 'l' | 'j' | 't' | 'f' | 'r' | ' ' | '.' | ',' | ':' => 0.36,
        'm' | 'w' | 'M' | 'W' => 0.9,
        'A'..='Z' => 0.72,
        '\0'..='\u{10ff}' => 0.6,
        // Signs of East Asia and small pictures are as wide as they are high.
        _ => 1.1,
    };
    words.chars().map(wide).sum::<f32>() * LETTERS
}

/// As in "12 June, 10:42". Nothing for a time that cannot be.
fn date([_, month, day, hour, minute, _]: [i32; 6]) -> String {
    let name = month
        .checked_sub(1)
        .and_then(|month| usize::try_from(month).ok());
    let name = name.and_then(|month| MONTHS.get(month));
    let fits = (1..=31).contains(&day) && (0..24).contains(&hour) && (0..60).contains(&minute);
    let name = name.filter(|_| fits);
    name.map_or(String::new(), |name| {
        format!("{day} {name}, {hour:02}:{minute:02}")
    })
}

/// In pixels of the picture. Nothing without any words.
pub(super) fn height(caption: &Caption, sheet: &Sheet) -> f32 {
    let lines = Strip::of(caption, sheet).lines();
    if lines == 0 {
        return 0.0;
    }
    let edge = sheet.whole.edges.as_ref();
    let edge = edge.map_or(0.0, |edges| depth(edges, Side::Bottom));
    ((lines as f32 * LINE + 2.0 * ROOM + edge) * scale_of(sheet)).round()
}

pub(super) fn write_below(
    picture: Pixmap,
    caption: &Caption,
    sheet: &Sheet,
    places: &Places,
    size: Size,
    letters: &Letters,
) -> Pixmap {
    let high = size.pixels(places.caption);
    let Some(mut new) = new_picture(picture.width(), picture.height() + high as u32) else {
        return picture;
    };
    if high == 0 {
        return picture;
    }
    put_over(&picture, (0, 0), &mut new, (0, 0), 1.0);
    let top = picture.height() as f32;
    let strip = Rect::from_xywh(0.0, top, new.width() as f32, high as f32);
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    if let Some(strip) = strip {
        new.fill_rect(strip, &paint, Transform::identity(), None);
    }
    // On a white page nobody would see where the picture ends.
    let edge_line = Rect::from_xywh(0.0, top, new.width() as f32, size.points(1.0).max(1.0));
    if let Some(edge_line) = edge_line {
        paint.set_color_rgba8(226, 222, 230, 255);
        new.fill_rect(edge_line, &paint, Transform::identity(), None);
    }
    let edge = sheet
        .whole
        .edges
        .as_ref()
        .map_or(0.0, |edges| depth(edges, Side::Left));
    let writer = Writer {
        letters,
        size,
        left: size.points(SIDES + edge),
        wide: room_across(sheet),
    };
    let strip = Strip::of(caption, sheet);
    let lines = writer.broken(&strip.words, strip.for_words);
    // If the guess was too careful, what is left over goes above and below.
    let over = strip.for_words.saturating_sub(lines.len()) as f32 * LINE;
    let mut line = top + size.points(ROOM + over / 2.0);
    for words in lines {
        writer.write(&mut new, &words, Color::INK, line, false);
        line += size.points(LINE);
    }
    writer.write(&mut new, &strip.date, FAINT, line, false);
    if strip.for_facts > 1 {
        line += size.points(LINE);
    }
    writer.write(
        &mut new,
        &strip.app,
        FAINT,
        line,
        strip.for_facts < 2 && !strip.date.is_empty(),
    );
    new
}

/// What openctrl writes by itself is less strong than the own words of the person.
const FAINT: Color = Color(0x5d, 0x52, 0x66);

struct Writer<'a> {
    letters: &'a Letters,
    size: Size,
    /// Where the lines begin, in pixels, and how wide they may be, in points.
    left: f32,
    wide: f32,
}

impl Writer<'_> {
    fn style(&self, words: &str, color: Color, size: f32) -> Style {
        Style {
            words: words.to_owned(),
            color,
            size,
            bold: false,
            ..Style::of(Tool::Text)
        }
    }

    /// In points, measured in the size of the file, so that the lines break at the same words on the screen.
    fn width(&self, words: &str) -> f32 {
        let style = self.style(words, Color::INK, LETTERS);
        self.letters.size(&style, self.size.scale, None).0 / self.size.scale
    }

    /// At most so many lines. If it takes more, the last one keeps the rest and gets smaller.
    fn broken(&self, words: &str, most: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in words.split_whitespace() {
            let last = lines.len() == most;
            match lines.last_mut() {
                Some(line) if last || self.width(&format!("{line} {word}")) <= self.wide => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.to_owned()),
            }
        }
        lines
    }

    fn write(&self, picture: &mut Pixmap, words: &str, color: Color, top: f32, at_right: bool) {
        if words.is_empty() {
            return;
        }
        let wide = self.width(words);
        // What is too long gets smaller, so that nothing is missing.
        let fits = if wide > self.wide {
            sane(self.wide / wide, 0.2, 1.0)
        } else {
            1.0
        };
        let style = self.style(words, color, LETTERS * fits);
        let scale = self.size.points(1.0);
        let (_, high) = self.letters.size(&style, scale, None);
        let more = if at_right {
            self.wide - wide * fits
        } else {
            0.0
        };
        let at = Point {
            x: self.left + self.size.points(more.max(0.0)),
            y: top + (self.size.points(LINE) - high) / 2.0,
        };
        self.letters.write(picture, words, &style, at, scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_date_is_written_as_people_say_it() {
        assert_eq!(date([2027, 6, 12, 10, 42, 7]), "12 June, 10:42");
        assert_eq!(date([2027, 1, 1, 0, 5, 0]), "1 January, 00:05");
        for odd in [
            [2027, 0, 1, 0, 0, 0],
            [2027, 13, 1, 0, 0, 0],
            [0; 6],
            [i32::MIN; 6],
        ] {
            assert_eq!(date(odd), "");
        }
    }

    #[test]
    fn long_words_take_more_room() {
        assert_eq!(guess(""), 0.0);
        assert!(guess("Lakeside") < guess("Lakeside cabins"));
        assert!(guess("湖畔の小屋") > guess("abcde"));
    }
}
