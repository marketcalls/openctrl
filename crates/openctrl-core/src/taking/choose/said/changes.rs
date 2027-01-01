//! How an area is to change: "wider", "a little lower", "more on the left", "the top edge 50 pixels up". The words come in any order.

use crate::answer::only_number;
use crate::taking::choose::{Change, Much, Order, Sides};

/// What is known so far of "make it a little wider on the left".
#[derive(Default)]
struct Wanted {
    much: Option<Much>,
    /// To the right and down.
    way: Option<(f32, f32)>,
    /// How much of the width and the height is added.
    grows: Option<(f32, f32)>,
    side: Option<Side>,
    /// More or less of it, which needs a side.
    more: Option<f32>,
    is_once_more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Top,
    Right,
    Bottom,
}

/// Which way, how far and which side, in any order.
pub(super) fn change(words: &[&str]) -> Option<Order> {
    let mut wanted = Wanted::default();
    let mut rest = match words {
        [
            "make" | "move" | "push" | "pull" | "shift" | "bring" | "drag",
            "it" | "this" | "that" | "area",
            rest @ ..,
        ]
        | [
            "make" | "move" | "push" | "pull" | "shift" | "bring" | "drag" | "go",
            rest @ ..,
        ]
        | ["it", rest @ ..]
        | rest => rest,
    };
    while !rest.is_empty() {
        rest = wanted.next(rest)?;
    }
    wanted.order()
}

impl Wanted {
    /// What the next words say, and the words behind them. Nothing if one of them has no meaning here.
    fn next<'a>(&mut self, words: &'a [&'a str]) -> Option<&'a [&'a str]> {
        if let Some((side, rest)) = side(words) {
            return once(&mut self.side, side, rest);
        }
        if let Some((much, rest)) = much(words) {
            return once(&mut self.much, much, rest);
        }
        if let Some((way, rest)) = way(words) {
            return once(&mut self.way, way, rest);
        }
        let (word, rest) = words.split_first()?;
        let grows = match *word {
            "bigger" | "larger" | "greater" | "enlarge" | "grow" => (1.0, 1.0),
            "smaller" | "tighter" | "shrink" => (-1.0, -1.0),
            "wider" => (1.0, 0.0),
            "narrower" | "thinner" => (-1.0, 0.0),
            "taller" | "longer" => (0.0, 1.0),
            "shorter" | "flatter" => (0.0, -1.0),
            "more" | "further" | "farther" | "out" | "outwards" => {
                return once(&mut self.more, 1.0, rest);
            }
            "less" | "in" | "inwards" => return once(&mut self.more, -1.0, rest),
            "again" | "even" | "still" | "some" => {
                self.is_once_more = true;
                return Some(rest);
            }
            _ => return None,
        };
        once(&mut self.grows, grows, rest)
    }

    fn order(self) -> Option<Order> {
        let much = self.much.unwrap_or(Much::ONE);
        let change = match (self.side, self.way, self.grows, self.more) {
            (None, Some((right, down)), None, None | Some(1.0)) => Change::moved(right, down, much),
            (None, None, Some((width, height)), None) => Change::grown(width, height, much),
            (Some(side), way, grows, more) => {
                let outside = match (way, grows, more) {
                    (Some(way), None, None | Some(1.0)) => side.follows(way)?,
                    (None, Some((width, height)), None) => {
                        let by = if width == 0.0 { height } else { width };
                        side.out(by)
                    }
                    (None, None, Some(more)) => side.out(more),
                    _ => return None,
                };
                Change {
                    sides: outside,
                    much,
                }
            }
            (None, None, None, more) if more == Some(1.0) || self.is_once_more => {
                // "A little more", after something that was changed.
                return Some(Order::More(much));
            }
            _ => return None,
        };
        Some(Order::Change(change))
    }
}

/// Said twice, nobody knows which one is meant.
fn once<'a, T>(place: &mut Option<T>, it: T, rest: &'a [&'a str]) -> Option<&'a [&'a str]> {
    place.replace(it).is_none().then_some(rest)
}

impl Side {
    fn of(word: &str) -> Option<Side> {
        match word {
            "left" => Some(Side::Left),
            "right" => Some(Side::Right),
            "top" | "upper" => Some(Side::Top),
            "bottom" | "lower" => Some(Side::Bottom),
            _ => None,
        }
    }

    /// Away from the middle, or towards it with less than nothing.
    pub(super) fn out(self, by: f32) -> Sides {
        let mut sides = Sides::default();
        match self {
            Side::Left => sides.left = -by,
            Side::Top => sides.top = -by,
            Side::Right => sides.right = by,
            Side::Bottom => sides.bottom = by,
        }
        sides
    }

    /// Nothing if it cannot go there, such as the left side upwards.
    fn follows(self, (right, down): (f32, f32)) -> Option<Sides> {
        let by = match self {
            Side::Left | Side::Right => right,
            Side::Top | Side::Bottom => down,
        };
        let out = match self {
            Side::Left | Side::Top => -by,
            Side::Right | Side::Bottom => by,
        };
        (by != 0.0).then(|| self.out(out))
    }
}

/// "On the left", "at the top", "the left edge".
fn side<'a>(words: &'a [&'a str]) -> Option<(Side, &'a [&'a str])> {
    match words {
        ["on" | "at", side, "side" | "edge", rest @ ..]
        | ["on" | "at", side, rest @ ..]
        | [side, "side" | "edge" | "border", rest @ ..] => Some((Side::of(side)?, rest)),
        _ => None,
    }
}

fn much<'a>(words: &'a [&'a str]) -> Option<(Much, &'a [&'a str])> {
    let words = words.strip_prefix(&["by"]).unwrap_or(words);
    Some(match words {
        ["a", "little" | "tiny", "bit", rest @ ..]
        | ["a", "little" | "bit" | "tad" | "touch", rest @ ..]
        | ["slightly" | "little" | "bit" | "somewhat", rest @ ..] => (Much::LITTLE, rest),
        ["a", "lot", rest @ ..] | ["much" | "far" | "way" | "lots", rest @ ..] => (Much::FAR, rest),
        words => {
            let at = words
                .iter()
                .position(|it| matches!(*it, "pixels" | "pixel" | "px"))?;
            let count = only_number(&words[..at])?;
            (Much::Pixels(count as f32), &words[at + 1..])
        }
    })
}

/// "To the left", "lower" and "up".
fn way<'a>(words: &'a [&'a str]) -> Option<((f32, f32), &'a [&'a str])> {
    let words = match words {
        ["to" | "towards", rest @ ..] => match rest {
            ["left" | "right", ..] => rest,
            _ => return None,
        },
        words => words,
    };
    let (word, rest) = words.split_first()?;
    let way = match *word {
        "left" | "leftwards" => (-1.0, 0.0),
        "right" | "rightwards" => (1.0, 0.0),
        "up" | "upwards" | "higher" => (0.0, -1.0),
        "down" | "downwards" | "lower" => (0.0, 1.0),
        _ => return None,
    };
    Some((way, rest))
}
