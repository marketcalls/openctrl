//! Finds something in the picture by what a person calls it, without an AI.

use super::words::{nearly, plain, short, without_small};
use crate::sheet::{Thing, ThingKind};
use openctrl_core::editor::{Area, Point};
use openctrl_core::indian::sounds_like;

/// Something in the picture that can be meant.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub area: Area,
    /// Each line of text in it, for a marker. At least one.
    pub lines: Vec<Area>,
    /// Lower is better. Of two at the same place only the better one counts.
    rank: u8,
    /// With the places of the others that were the same thing. The window and the recognition do not agree about every edge.
    reach: Area,
}

impl Found {
    pub fn new(name: &str, area: Area, lines: Vec<Area>) -> Found {
        Found {
            name: short(name),
            area,
            lines,
            rank: 0,
            reach: area,
        }
    }

    /// What has to be covered so that nothing of it can be read. Of recognized words their lines, because the area around them can
    /// have much more in it. Of everything else all of it, because nobody knows where in it the letters are.
    pub fn cover(&self) -> &[Area] {
        if self.rank == WORDS {
            &self.lines
        } else {
            std::slice::from_ref(&self.reach)
        }
    }
}

/// The rank of what was only recognized.
const WORDS: u8 = 3;

/// Everything in the picture that fits equally well, as a person reads: from the top to the bottom and from left to right. The
/// whole name counts more than its beginning, and that more than words in a text. Small mistakes of the recognition come last.
pub fn named(said: &str, things: &[Thing], picture: &Area) -> Vec<Found> {
    let all = plain(said);
    if all.is_empty() {
        return Vec::new();
    }
    let some = without_small(&all);
    let names = names(things, picture);
    let lines = lines(things, picture);
    let with = |fits: &dyn Fn(&[String]) -> bool| -> Vec<Found> {
        let fitting = names.iter().filter(|name| fits(&name.words));
        fitting.map(|name| name.found(&lines)).collect()
    };
    let same = |one: &[String], other: &[String]| one == other;
    // "सेव" for "Save". It comes last, because other words sound alike, too. If there are several, the person says which one.
    let sounds = |said: &[String], written: &[String]| {
        let is_one =
            |(said, written): (&String, &String)| said == written || sounds_like(said, written);
        said.len() == written.len() && said.iter().zip(written).all(is_one)
    };
    let steps: [&dyn Fn() -> Vec<Found>; 12] = [
        &|| with(&|name| name == all),
        &|| with(&|name| without_small(name) == some || name.concat() == some.concat()),
        &|| with(&|name| name.starts_with(&all) || without_small(name).starts_with(&some)),
        &|| in_lines(&all, &lines, &same),
        &|| in_lines(&some, &lines, &same),
        &|| with(&|name| has(name, &some)),
        &|| over_two_lines(&some, &lines),
        &|| with(&|name| nearly(&some, &without_small(name)) || begins_nearly(&some, name)),
        &|| in_lines(&some, &lines, &|said, written| nearly(said, written)),
        &|| with(&|name| sounds(&some, &without_small(name))),
        &|| with(&|name| name.windows(some.len()).any(|part| sounds(&some, part))),
        &|| in_lines(&some, &lines, &sounds),
    ];
    let found = steps.iter().map(|step| step()).find(|it| !it.is_empty());
    as_read(each_once(found.unwrap_or_default()))
}

/// The smallest thing at this place, also if it has no name. A window or a list is none, because everything lies in it.
pub fn at_place(point: Point, things: &[Thing], picture: &Area) -> Option<Found> {
    let size = |area: &Area| area.width * area.height;
    let here = things.iter().filter_map(|thing| {
        let area = thing.area.shared_with(picture)?;
        (area.has(point) && size(&area) < 0.5 * size(picture)).then_some((thing, area))
    });
    // A word lies on a button, and the button is meant.
    let is_word = |thing: &Thing| thing.kind != ThingKind::Control;
    let best = here.min_by(|(one, one_area), (other, other_area)| {
        let order = is_word(one).cmp(&is_word(other));
        order.then(size(one_area).total_cmp(&size(other_area)))
    });
    let (thing, area) = best?;
    let words = plain(&thing.name);
    Some(Name { thing, words, area }.found(&lines(things, picture)))
}

struct Name<'a> {
    thing: &'a Thing,
    words: Vec<String>,
    /// As much of it as the picture shows.
    area: Area,
}

impl Name<'_> {
    fn found(&self, lines: &[Vec<Token>]) -> Found {
        let rank = match self.thing.kind {
            ThingKind::Control => 0,
            ThingKind::Text => 1,
            ThingKind::Image => 2,
            ThingKind::Word { .. } => WORDS,
        };
        Found {
            name: short(&self.thing.name),
            area: self.area,
            lines: lines_in(self.thing, self.area, lines),
            rank,
            reach: self.with_words_on_it(lines),
        }
    }

    /// Words that were seen on it can reach over its edge.
    fn with_words_on_it(&self, lines: &[Vec<Token>]) -> Area {
        let words = lines.iter().flatten().map(|token| token.area);
        let on_it = words.filter(|word| {
            let shared = self.area.shared_with(word);
            shared.is_some_and(|both| both.width * both.height >= 0.4 * word.width * word.height)
        });
        on_it.fold(self.area, |all, word| all.with(&word))
    }
}

fn names<'a>(things: &'a [Thing], picture: &Area) -> Vec<Name<'a>> {
    let named = things.iter().filter_map(|thing| {
        let words = plain(&thing.name);
        let area = thing.area.shared_with(picture)?;
        let is_word = matches!(thing.kind, ThingKind::Word { .. });
        (!is_word && !words.is_empty()).then_some(Name { thing, words, area })
    });
    named.collect()
}

/// A part of a recognized word. "E-mail" has two of them.
#[derive(Clone, Debug)]
pub struct Token {
    word: String,
    pub written: String,
    pub area: Area,
}

/// The recognized words, line by line.
pub fn lines(things: &[Thing], picture: &Area) -> Vec<Vec<Token>> {
    let mut lines: Vec<Vec<Token>> = Vec::new();
    let mut is_new = true;
    for thing in things {
        let ThingKind::Word { first } = thing.kind else {
            is_new = true;
            continue;
        };
        if first || is_new {
            lines.push(Vec::new());
            is_new = false;
        }
        let (Some(line), Some(area)) = (lines.last_mut(), thing.area.shared_with(picture)) else {
            continue;
        };
        line.extend(plain(&thing.name).into_iter().map(|word| Token {
            word,
            written: thing.name.clone(),
            area,
        }));
    }
    lines.retain(|line| !line.is_empty());
    lines
}

/// Around all of them.
pub fn around(areas: impl IntoIterator<Item = Area>) -> Option<Area> {
    areas.into_iter().reduce(|one, other| one.with(&other))
}

fn in_lines(
    said: &[String],
    lines: &[Vec<Token>],
    fits: &dyn Fn(&[String], &[String]) -> bool,
) -> Vec<Found> {
    let mut found = Vec::new();
    for line in lines {
        let mut at = 0;
        while let Some(part) = line.get(at..at + said.len()) {
            let words: Vec<String> = part.iter().map(|token| token.word.clone()).collect();
            if fits(said, &words) {
                found.extend(of_tokens(&[part]));
                at += said.len();
            } else {
                at += 1;
            }
        }
    }
    found
}

/// A name that goes on in the next line, as in a narrow column.
fn over_two_lines(said: &[String], lines: &[Vec<Token>]) -> Vec<Found> {
    let mut found = Vec::new();
    for pair in lines.windows(2) {
        let (above, below) = (&pair[0], &pair[1]);
        for split in 1..said.len() {
            let (end, begin) = said.split_at(split);
            let same = |part: &[Token], words: &[String]| {
                part.len() == words.len()
                    && part
                        .iter()
                        .zip(words)
                        .all(|(token, word)| token.word == *word)
            };
            let Some(last) = above.len().checked_sub(end.len()).map(|at| &above[at..]) else {
                continue;
            };
            let Some(next) = below.get(..begin.len()) else {
                continue;
            };
            let gap = next[0].area.y - last[0].area.bottom();
            let is_near = gap.abs() < last[0].area.height;
            if same(last, end) && same(next, begin) && is_near {
                found.extend(of_tokens(&[last, next]));
            }
        }
    }
    found
}

fn of_tokens(parts: &[&[Token]]) -> Option<Found> {
    let lines: Vec<Area> = parts
        .iter()
        .filter_map(|part| around(part.iter().map(|token| token.area)))
        .collect();
    let mut written: Vec<&str> = parts
        .iter()
        .flat_map(|part| part.iter().map(|token| token.written.as_str()))
        .collect();
    written.dedup();
    let area = around(lines.iter().copied())?;
    Some(Found {
        name: short(&written.join(" ")),
        area,
        lines,
        rank: WORDS,
        reach: area,
    })
}

/// Whether these words follow each other somewhere in the name.
fn has(name: &[String], words: &[String]) -> bool {
    name.windows(words.len()).any(|part| part == words)
}

fn begins_nearly(said: &[String], name: &[String]) -> bool {
    name.get(..said.len())
        .is_some_and(|begin| nearly(said, begin))
}

/// The lines of text in something that the window told as one.
fn lines_in(thing: &Thing, area: Area, lines: &[Vec<Token>]) -> Vec<Area> {
    let inside = lines.iter().filter_map(|line| {
        let words = line.iter().map(|token| token.area);
        around(words.filter(|word| area.has(word.center())))
    });
    let inside: Vec<Area> = inside.collect();
    if thing.kind != ThingKind::Text {
        return vec![area];
    }
    if !inside.is_empty() {
        return inside;
    }
    let count = likely_lines(thing.name.chars().count(), &area);
    let height = area.height / count as f32;
    let line = |at: usize| Area {
        y: area.y + at as f32 * height,
        height,
        ..area
    };
    (0..count).map(line).collect()
}

/// How many lines so many letters have if they fill the area.
fn likely_lines(letters: usize, area: &Area) -> usize {
    /// How wide a letter is, as a part of the height of its line.
    const WIDE: f32 = 0.4;
    const MOST: f32 = 200.0;
    let line = (area.width * area.height / (letters.max(1) as f32 * WIDE)).sqrt();
    if line > 0.0 {
        (area.height / line).round().clamp(1.0, MOST) as usize
    } else {
        1
    }
}

/// A button and the words on it are one thing, and the button is the better one.
pub fn each_once(mut found: Vec<Found>) -> Vec<Found> {
    let size = |it: &Found| it.area.width * it.area.height;
    found.sort_by(|one, other| (one.rank.cmp(&other.rank)).then(size(other).total_cmp(&size(one))));
    let mut kept: Vec<Found> = Vec::new();
    for one in found {
        let same = kept.iter_mut().find(|it| {
            let shared = it.area.shared_with(&one.area);
            let shared = shared.map_or(0.0, |both| both.width * both.height);
            shared >= 0.6 * size(&one).min(size(it))
        });
        match same {
            Some(better) => better.reach = better.reach.with(&one.area),
            None => kept.push(one),
        }
    }
    kept
}

/// From the top to the bottom, and from left to right in a row.
fn as_read(mut found: Vec<Found>) -> Vec<Found> {
    found.sort_by(|one, other| one.area.center().y.total_cmp(&other.area.center().y));
    let mut row = 0.0;
    let mut last: Option<Area> = None;
    let mut rows: Vec<(f32, Found)> = Vec::new();
    for one in found {
        let is_same_row =
            last.is_some_and(|last| (last.y..=last.bottom()).contains(&one.area.center().y));
        if !is_same_row {
            row += 1.0;
            last = Some(one.area);
        }
        rows.push((row, one));
    }
    rows.sort_by(|(one_row, one), (other_row, other)| {
        (one_row.total_cmp(other_row)).then(one.area.x.total_cmp(&other.area.x))
    });
    rows.into_iter().map(|(_, one)| one).collect()
}

#[cfg(test)]
mod tests;
