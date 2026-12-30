//! How an AI writes a sketch.

use super::{LINES, Parts, one_of};
use crate::drawing::{Drawing, Spot};
use crate::screen::Place;
use crate::sketch::{
    Aim, BOARD, Board, Color, Corner, LONGEST_TEXT, LONGEST_TEXT_BELOW, LONGEST_TITLE,
    LONGEST_WORDS, MOST_MARKS, MOST_ON_BOARD, Mark, Shape, Sketch,
};
use serde_json::{Map, Value, json};

/// Of all marks together. The corners of a curve are not counted.
const MOST_DRAWN: usize = 500;

pub(super) const AGAIN: &str = "It takes marks, a board, or both, with at most 20 marks and 60 on a board, 120 letters at a mark, and \
    80 letters of title. The text of a board has at most 900 letters in 18 lines, or 600 letters in 12 lines below a drawing. A box and a circle need control, or x, y, to_x and to_y. An \
    arrow needs control or to_x and to_y. Lines need lines, and words need x, y and text. A board has no controls, all of it lies \
    within 440 by 280 points, and an arrow on it needs x and y.";

const KINDS: [&str; 5] = ["box", "circle", "arrow", "lines", "words"];

const COLORS: [(&str, Color); 5] = [
    ("pink", Color::Pink),
    ("red", Color::Red),
    ("orange", Color::Orange),
    ("green", Color::Green),
    ("gray", Color::Gray),
];

const CORNERS: [(&str, Corner); 4] = [
    ("top left", Corner::TopLeft),
    ("top right", Corner::TopRight),
    ("bottom left", Corner::BottomLeft),
    ("bottom right", Corner::BottomRight),
];

pub(super) fn marks() -> Value {
    list(
        "On what is there. A box or a circle goes around a control, or from x, y to to_x, to_y. An arrow points to a control, or \
         to to_x, to_y. All of them count in pixels of the picture. Text is a few words beside the mark, at most 120 letters. At \
         most 20 of them.",
        true,
    )
}

fn list(about: &str, has_controls: bool) -> Value {
    let mut parts = Map::new();
    parts.insert("kind".into(), json!({"type": "string", "enum": KINDS}));
    if has_controls {
        parts.insert("control".into(), json!({"type": "integer"}));
    }
    for name in ["x", "y", "to_x", "to_y"] {
        parts.insert(name.into(), json!({"type": "number"}));
    }
    parts.insert("lines".into(), json!({"type": "string"}));
    parts.insert("text".into(), json!({"type": "string"}));
    let colors = COLORS.map(|(word, _)| word);
    parts.insert("color".into(), json!({"type": "string", "enum": colors}));
    json!({
        "type": "array",
        "description": about,
        "items": {
            "type": "object",
            "properties": parts,
            "required": ["kind"],
            "additionalProperties": false,
        },
    })
}

pub(super) fn board() -> Value {
    let about = format!(
        "A drawing of 440 by 280 points on it, such as a chart or a diagram. The text of a box stands in the box. At most 60 \
         of them. Lines: {LINES}"
    );
    json!({
        "type": "object",
        "description": "A clean panel beside everything else, with a title of at most 80 letters. Its text can have several lines: at \
            most 900 letters in 18 lines, or 600 letters in 12 lines below a drawing. Leave out what matters least.",
        "properties": {
            "title": {"type": "string"},
            "marks": list(&about, false),
            "text": {"type": "string"},
            "corner": {"type": "string", "enum": CORNERS.map(|(word, _)| word)},
        },
        "additionalProperties": false,
    })
}

/// Nothing if any of it is not understood. Half a sketch would say something else.
pub(super) fn read(parts: &mut Parts) -> Option<Sketch<Aim>> {
    let marks = match parts.has("marks") {
        true => read_marks(parts, MOST_MARKS, aim)?,
        false => vec![],
    };
    let board = match parts.has("board") {
        true => Some(read_board(inner(parts.0.remove("board")?)?)?),
        false => None,
    };
    (!marks.is_empty() || board.is_some()).then_some(Sketch { marks, board })
}

fn read_board(mut parts: Parts) -> Option<Board> {
    let marks = match parts.has("marks") {
        true => read_marks(&mut parts, MOST_ON_BOARD, on_board)?,
        false => vec![],
    };
    let (letters, lines) = match marks.is_empty() {
        true => LONGEST_TEXT,
        false => LONGEST_TEXT_BELOW,
    };
    let board = Board {
        title: short(&mut parts, "title", LONGEST_TITLE)?,
        marks,
        text: short(&mut parts, "text", letters)?,
        corner: match parts.has("corner") {
            true => Some(one_of(&CORNERS, &parts.words("corner")?)?),
            false => None,
        },
    };
    let is_empty = board.title.is_empty() && board.marks.is_empty() && board.text.is_empty();
    let is_short = board.text.lines().count() <= lines;
    (!is_empty && is_short && parts.0.is_empty() && board.marks.iter().all(fits)).then_some(board)
}

/// Whether all of it lies on the board, and nobody has to guess where it comes from.
fn fits(mark: &Mark<Place>) -> bool {
    let is_on = |(x, y): Spot| (0.0..=BOARD.0).contains(&x) && (0.0..=BOARD.1).contains(&y);
    let is_placed = |at: &Place| is_on((at.x, at.y)) && is_on((at.x + at.width, at.y + at.height));
    mark.shape.at().is_none_or(is_placed)
        && mark.shape.spots().into_iter().all(is_on)
        && !matches!(mark.shape, Shape::Arrow { from: None, .. })
}

fn read_marks<At>(
    parts: &mut Parts,
    most: usize,
    at: impl Fn(&mut Parts, bool) -> Option<At>,
) -> Option<Vec<Mark<At>>> {
    let Value::Array(marks) = parts.0.remove("marks")? else {
        return None;
    };
    if marks.len() > most {
        return None;
    }
    let marks = marks.into_iter().map(|mark| read_mark(inner(mark)?, &at));
    let marks: Vec<_> = marks.collect::<Option<_>>()?;
    let drawn = marks.iter().map(|mark| match &mark.shape {
        Shape::Lines(lines) => lines.len(),
        _ => 0,
    });
    (drawn.sum::<usize>() <= MOST_DRAWN).then_some(marks)
}

fn read_mark<At>(
    mut parts: Parts,
    at: impl Fn(&mut Parts, bool) -> Option<At>,
) -> Option<Mark<At>> {
    let shape = match parts.words("kind")?.as_str() {
        "box" => Shape::Frame(at(&mut parts, true)?),
        "circle" => Shape::Circle(at(&mut parts, true)?),
        "arrow" => Shape::Arrow {
            from: match parts.has("x") || parts.has("y") {
                true => Some(spot(&mut parts)?),
                false => None,
            },
            to: at(&mut parts, false)?,
        },
        "lines" => Shape::Lines(Drawing::read(&parts.words("lines")?)?.lines().to_vec()),
        "words" if parts.has("text") => {
            // The names in a drawing have them. Here every text has the same size.
            parts.0.remove("size");
            parts.0.remove("width");
            Shape::Words(spot(&mut parts)?)
        }
        _ => return None,
    };
    let mark = Mark {
        shape,
        color: match parts.has("color") {
            true => one_of(&COLORS, &parts.words("color")?)?,
            false => Color::default(),
        },
        words: short(&mut parts, "text", LONGEST_WORDS)?,
    };
    parts.0.is_empty().then_some(mark)
}

fn spot(parts: &mut Parts) -> Option<Spot> {
    Some((parts.point("x")?, parts.point("y")?))
}

/// A control, or a place in the picture. `is_area` if it goes from one corner to another, and not only to a point.
fn aim(parts: &mut Parts, is_area: bool) -> Option<Aim> {
    match parts.has("control") {
        true => Some(Aim::Control(parts.control("control")?)),
        false => on_board(parts, is_area).map(Aim::Picture),
    }
}

fn on_board(parts: &mut Parts, is_area: bool) -> Option<Place> {
    let to = |parts: &mut Parts| Some((parts.point("to_x")?, parts.point("to_y")?));
    if !is_area {
        let (x, y) = to(parts)?;
        return Some(Place {
            x,
            y,
            ..Place::default()
        });
    }
    let (from, to) = (spot(parts)?, to(parts)?);
    let place = Place {
        x: from.0.min(to.0),
        y: from.1.min(to.1),
        width: (from.0 - to.0).abs(),
        height: (from.1 - to.1).abs(),
    };
    (place.width > 0.0 && place.height > 0.0).then_some(place)
}

/// Empty if it is not there, and nothing if it is too long.
fn short(parts: &mut Parts, name: &str, longest: usize) -> Option<String> {
    if !parts.has(name) {
        return Some(String::new());
    }
    let text = parts.text(name)?.trim().to_string();
    (text.chars().count() <= longest).then_some(text)
}

/// An object in the step. Some models write `null` for a part that they leave out.
fn inner(value: Value) -> Option<Parts> {
    let Value::Object(mut parts) = value else {
        return None;
    };
    parts.retain(|_, value| !value.is_null());
    Some(Parts(parts))
}
