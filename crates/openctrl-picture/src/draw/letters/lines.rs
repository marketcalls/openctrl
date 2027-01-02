//! Sets words in lines.

use super::fonts::{Fonts, Strength};
use super::signs::Sign;
use super::{Lines, Words};
use crate::draw::part;
use crate::mark::Style;
use cosmic_text::fontdb::ID;
use cosmic_text::{
    Attrs, AttrsList, BufferLine, Family, Hinting, LayoutGlyph, LayoutLine, LineEnding, ShapeLine,
    Shaping, Wrap,
};
use openctrl_core::editor::Align;
use std::ops::Range;
use tiny_skia::{Path, PathBuilder, Rect, Transform};

/// Bold letters that the font does not have get a line around them, of this part of their size.
const BOLDER: f32 = 0.035;
const TAB: u16 = 4;
/// How wide a letter probably is, as a part of its size, where there is no font to ask.
const GUESSED: f32 = 0.55;
/// Stands behind a sign that is meant as an emoji.
const COLORED: char = '\u{fe0f}';

/// What was asked for, in points. Every number in it is sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    words: String,
    font: Option<String>,
    size: f32,
    line_space: f32,
    bold: bool,
    italic: bool,
    underlined: bool,
    align: Align,
    width: Option<f32>,
}

/// One line with its letters, and where it begins and ends without the blanks around it.
struct Line {
    letters: Vec<LayoutGlyph>,
    left: f32,
    right: f32,
    /// More room for signs that go higher or lower than those of the chosen font.
    more_above: f32,
    more_below: f32,
}

/// Collects what is drawn.
#[derive(Default)]
struct Outlines {
    plain: PathBuilder,
    bolder: PathBuilder,
    underline: PathBuilder,
}

impl Wish {
    pub fn new(words: &str, style: &Style, width: Option<f32>) -> Wish {
        let size = part::size(style.size, 1.0, 4000.0);
        Wish {
            words: clean(words),
            font: style.font.clone(),
            size,
            line_space: part::size(style.line_space, 0.5, 10.0),
            bold: style.bold,
            italic: style.italic,
            underlined: style.underlined,
            align: style.align,
            // Narrower than a letter is a line for each of them.
            width: sound(width, size),
        }
    }
}

fn sound(width: Option<f32>, size: f32) -> Option<f32> {
    let width = width.filter(|width| !width.is_nan());
    width.map(|width| width.clamp(size / 2.0, 1e6))
}

/// Words that were asked of the fonts already. That takes the most time by far, so whoever looks for the size at which they fit does
/// it once and then counts the lines at every size and width.
pub struct Shaped(Found);

enum Found {
    /// The letters of each line that the words had from the beginning.
    Letters(Vec<(String, ShapeLine)>),
    /// Without a font.
    Words(String),
}

impl Shaped {
    /// Into how many lines they break at this size and width.
    pub fn lines(&self, size: f32, width: Option<f32>) -> Lines {
        let size = part::size(size, 1.0, 4000.0);
        let width = sound(width, size);
        let lines = match &self.0 {
            Found::Words(words) => return guessed_lines(words, size, width),
            Found::Letters(lines) => lines,
        };
        let (mut count, mut widest) = (0, 0.0);
        for (words, shape) in lines {
            for line in broken(shape, size, width) {
                let (left, right) = edges(words, &line);
                count += 1;
                widest = f32::max(widest, right - left);
            }
        }
        Lines {
            count,
            longest: widest,
        }
    }
}

fn broken(shape: &ShapeLine, size: f32, width: Option<f32>) -> Vec<LayoutLine> {
    let wrap = Wrap::WordOrGlyph;
    shape.layout(size, width, wrap, None, None, Hinting::Disabled)
}

/// Where the letters of a line begin and end, without the blanks around them.
fn edges(words: &str, line: &LayoutLine) -> (f32, f32) {
    let is_seen = |letter: &&LayoutGlyph| {
        let letters = words.get(letter.start..letter.end);
        letters.is_some_and(|letters| !letters.trim().is_empty())
    };
    let seen = || line.glyphs.iter().filter(is_seen);
    let left = seen().map(|letter| letter.x).fold(f32::INFINITY, f32::min);
    let right = seen().map(|letter| letter.x + letter.w);
    let right = right.fold(f32::NEG_INFINITY, f32::max);
    if left <= right {
        (left, right)
    } else {
        (0.0, 0.0)
    }
}

/// Without what cannot be seen and would only show as a box.
fn clean(words: &str) -> String {
    let words = words.replace("\r\n", "\n");
    let new_line = |letter| {
        matches!(
            letter,
            '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    };
    words
        .chars()
        .map(|letter| if new_line(letter) { '\n' } else { letter })
        .filter(|letter| !letter.is_control() || matches!(letter, '\n' | '\t'))
        .collect()
}

impl Fonts {
    pub(super) fn set(&mut self, wish: &Wish) -> Words {
        let Some(family) = self.family(wish.font.as_deref()) else {
            return guessed(wish);
        };
        let strength = self.strength(&family, wish.bold);
        let (up, down) = self.height(&family, strength);
        let (up, down) = (up * wish.size, down * wish.size);
        let paragraphs = wish.words.split('\n');
        let lines =
            paragraphs.flat_map(|words| self.lines(words, wish, &family, strength, (up, down)));
        let lines: Vec<Line> = lines.collect();

        let longest = longest(lines.iter().map(|line| line.right - line.left));
        // A letter that is wider than the width still counts as a whole.
        let width = wish.width.map_or(longest, |width| width.max(longest));
        let space = wish.size * wish.line_space;
        let mut words = Words {
            width,
            made_bold: wish.size * BOLDER,
            ..Words::default()
        };
        let mut outlines = Outlines::default();
        let mut top = 0.0;
        for line in lines {
            let free = width - (line.right - line.left);
            let x = match wish.align {
                Align::Left => 0.0,
                Align::Center => free / 2.0,
                Align::Right => free,
            } - line.left;
            let y = top + line.more_above + (space - up - down) / 2.0 + up;
            for letter in &line.letters {
                self.put(letter, (x, y), &mut outlines, &mut words);
            }
            if wish.underlined && line.right > line.left {
                outlines.underline(x + line.left, x + line.right, y, wish);
            }
            top += line.more_above + space + line.more_below;
        }
        words.height = top;
        words.outline = outlines.plain.finish();
        words.bolder = outlines.bolder.finish();
        words.underline = outlines.underline.finish();
        words
    }

    pub(super) fn shaped(&mut self, words: &str, style: &Style) -> Shaped {
        let wish = Wish::new(words, style, None);
        let Some(family) = self.family(wish.font.as_deref()) else {
            return Shaped(Found::Words(wish.words));
        };
        let strength = self.strength(&family, wish.bold);
        let lines = wish.words.split('\n').map(|words| {
            let shape = self.shape(words, &wish, &family, strength);
            (words.to_owned(), shape)
        });
        Shaped(Found::Letters(lines.collect()))
    }

    /// The letters of the fonts for these words, without any size yet.
    fn shape(&mut self, words: &str, wish: &Wish, family: &str, strength: Strength) -> ShapeLine {
        let attributes = attributes(family, strength, wish);
        let mut list = AttrsList::new(&attributes);
        for (range, family, strength) in self.others(words, wish, family) {
            list.add_span(range, &self::attributes(&family, strength, wish));
        }
        if let Some(family) = self.emoji.clone().filter(|_| words.contains(COLORED)) {
            let strength = self.strength(&family, false);
            for range in colored(words) {
                list.add_span(range, &self::attributes(&family, strength, wish));
            }
        }
        ShapeLine::new(&mut self.system, words, &list, Shaping::Advanced, TAB)
    }

    fn lines(
        &mut self,
        words: &str,
        wish: &Wish,
        family: &str,
        strength: Strength,
        (up, down): (f32, f32),
    ) -> Vec<Line> {
        let shape = self.shape(words, wish, family, strength);
        let line = |line: LayoutLine| {
            let (left, right) = edges(words, &line);
            Line {
                left,
                right,
                more_above: (line.max_ascent - up).clamp(0.0, wish.size),
                more_below: (line.max_descent - down).clamp(0.0, wish.size),
                letters: line.glyphs,
            }
        };
        let lines = broken(&shape, wish.size, wish.width);
        lines.into_iter().map(line).collect()
    }

    /// Which letters come from another font, because this one does not have them, and how strong they have to be asked for. Without
    /// this, a font without bold letters is not found at all for them, and every font of the computer is tried.
    fn others(
        &mut self,
        words: &str,
        wish: &Wish,
        family: &str,
    ) -> Vec<(Range<usize>, String, Strength)> {
        if !wish.bold || words.is_ascii() {
            return Vec::new();
        }
        let usual = self.strength(family, false);
        let list = AttrsList::new(&attributes(family, usual, wish));
        let mut paragraph = BufferLine::new(words, LineEnding::None, list, Shaping::Advanced);
        let shape = paragraph.shape(&mut self.system, TAB);
        let words = shape.spans.iter().flat_map(|span| &span.words);
        let letters = words.flat_map(|word| &word.glyphs);
        let mut ranges: Vec<(Range<usize>, ID)> = letters
            .map(|letter| (letter.start..letter.end, letter.font_id))
            .collect();
        ranges.sort_by_key(|(range, _)| range.start);
        let mut others: Vec<(Range<usize>, ID)> = Vec::new();
        for (range, id) in ranges {
            match others.last_mut() {
                // Letters that hang together must not be torn apart.
                Some((last, same)) if *same == id && range.start <= last.end => {
                    last.end = last.end.max(range.end);
                }
                _ => others.push((range, id)),
            }
        }
        let mut found = Vec::new();
        for (range, id) in others {
            if let Some(name) = self.name_of(id, family) {
                let strength = self.strength(&name, true);
                found.push((range, name, strength));
            }
        }
        found
    }

    fn put(
        &mut self,
        letter: &LayoutGlyph,
        (x, y): (f32, f32),
        outlines: &mut Outlines,
        words: &mut Words,
    ) {
        let size = letter.font_size;
        let x = x + letter.x + size * letter.x_offset;
        let y = y + letter.y - size * letter.y_offset;
        match self.signs.of(&mut self.system, letter) {
            Sign::Outline(path) => {
                let place = Transform::from_row(size, 0.0, 0.0, size, x, y);
                let to = if letter.metadata == 1 {
                    &mut outlines.bolder
                } else {
                    &mut outlines.plain
                };
                if let Some(path) = Path::clone(&path).transform(place) {
                    to.push_path(&path);
                }
            }
            Sign::Colored(sign) => {
                let place = Transform::from_row(size, 0.0, 0.0, size, x, y);
                let area = part::moved(sign.area, place);
                words.colored.push(super::ColoredSign { area, ..sign });
            }
            Sign::Nothing => {}
        }
    }
}

impl Outlines {
    fn underline(&mut self, from: f32, to: f32, line: f32, wish: &Wish) {
        let thick = wish.size * if wish.bold { 0.085 } else { 0.06 };
        let top = line + wish.size * 0.11;
        if let Some(rect) = Rect::from_xywh(from, top, to - from, thick) {
            self.underline.push_rect(rect);
        }
    }
}

fn longest(lines: impl Iterator<Item = f32>) -> f32 {
    lines.fold(0.0, f32::max)
}

fn attributes<'a>(family: &'a str, strength: Strength, wish: &Wish) -> Attrs<'a> {
    let style = if wish.italic {
        cosmic_text::Style::Italic
    } else {
        cosmic_text::Style::Normal
    };
    Attrs::new()
        .family(Family::Name(family))
        .weight(strength.weight)
        .style(style)
        .metadata(usize::from(strength.made))
}

/// The signs that the writer wants as an emoji, such as a red heart. Many fonts have them in black, too, and would come first.
fn colored(words: &str) -> Vec<Range<usize>> {
    let letters: Vec<(usize, char)> = words.char_indices().collect();
    let end = |at: usize| letters.get(at).map_or(words.len(), |(place, _)| *place);
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for at in 1..letters.len() {
        if letters[at].1 != COLORED {
            continue;
        }
        let begin = letters[at - 1].0;
        let mut next = at + 1;
        while let Some(&(_, letter)) = letters.get(next) {
            match letter {
                // Joins it with the next one to one sign.
                '\u{200d}' => next += 2,
                // A frame around a number, and the colors of a skin.
                '\u{20e3}' | COLORED | '\u{1f3fb}'..='\u{1f3ff}' => next += 1,
                _ => break,
            }
        }
        match ranges.last_mut() {
            Some(last) if begin < last.end => last.end = last.end.max(end(next)),
            _ => ranges.push(begin..end(next)),
        }
    }
    ranges
}

/// On a computer without any font nothing can be drawn, but a place for the words is still kept.
fn guessed(wish: &Wish) -> Words {
    let lines = || wish.words.split('\n').map(|line| line.chars().count());
    let longest = lines().max().unwrap_or(0) as f32 * wish.size * GUESSED;
    Words {
        width: wish.width.map_or(longest, |width| width.max(longest)),
        height: lines().count() as f32 * wish.size * wish.line_space,
        ..Words::default()
    }
}

/// The same for lines that are only counted. They break between words, and a word that is too long goes on in the next line.
fn guessed_lines(words: &str, size: f32, width: Option<f32>) -> Lines {
    let letter = size * GUESSED;
    let fit = width.map(|width| (width / letter).max(1.0) as usize);
    let fit = fit.unwrap_or(usize::MAX);
    let (mut count, mut most) = (0, 0);
    for line in words.split('\n') {
        let mut here = 0;
        for word in line.split_whitespace().map(|word| word.chars().count()) {
            let with_it = if here == 0 { word } else { here + 1 + word };
            if with_it <= fit {
                here = with_it;
            } else {
                // What was there is a line of its own, and so is every full one of a long word.
                let full = word.div_ceil(fit) - 1;
                count += usize::from(here > 0) + full;
                here = word - full * fit;
                most = most.max(if full > 0 { fit } else { here });
            }
            most = most.max(here);
        }
        count += 1;
    }
    Lines {
        count,
        longest: most as f32 * letter,
    }
}
