//! The size of the whole picture, its canvas, turning and mirroring it, and other pictures beside it.

use super::amount::{count, percent, times};
use super::change::{a_mark_is_meant, degrees};
use super::color::color;
use super::phrase::Phrase;
use crate::editor::{Order, Turn};

/// What people call the whole picture.
pub(super) const PICTURE: &str = "the picture|the image|the screenshot|this picture|this image|this screenshot|\
    the whole picture|the whole image|the whole screenshot|the entire picture|picture|image|the photo|my picture|whole picture";

pub(super) fn read(p: Phrase) -> Option<Vec<Order>> {
    const READERS: [fn(Phrase) -> Option<Order>; 6] =
        [trim, canvas, size, turn, mirror, add_picture];
    READERS.iter().find_map(|read| read(p)).map(|one| vec![one])
}

fn trim(mut p: Phrase) -> Option<Order> {
    const EDGES: &str = "the empty edges|empty edges|the edges|edges|the empty edge|the empty border|the empty space|\
        empty space|the empty space around it|the empty edges around it|the white edges|the empty borders|the margins|\
        the empty margins";
    let is_trim = p.eat("trim|trim off|trim away");
    if is_trim {
        p.skip("it|the picture|the image");
        p.skip(EDGES);
        return p.over(Order::TrimEdges);
    }
    p.eat("cut off|remove|take off|cut away|crop|crop off|get rid of|cut")
        .then_some(())?;
    // "Remove the edges" can be about the torn ones.
    p.contains("empty|margins").then_some(())?;
    p.eat(EDGES).then_some(())?;
    p.skip("off|away");
    p.over(Order::TrimEdges)
}

/// "800 by 600", "800 wide", "width 800", and the units behind it.
fn sides(p: &mut Phrase) -> Option<(Option<u32>, Option<u32>)> {
    const WIDE: &str = "wide|in width|across";
    const HIGH: &str = "high|tall|in height";
    const UNITS: &str = "pixels|pixel|points";
    let one = |p: &mut Phrase| {
        if let Some(is_width) = p.one_of(&[
            ("width|a width|the width", true),
            ("height|a height|the height", false),
        ]) {
            p.skip("of|to|is|at");
            let found = count(p)?;
            p.skip(UNITS);
            return Some((found, Some(is_width)));
        }
        let found = count(p)?;
        p.skip(UNITS);
        let way = p.one_of(&[(WIDE, true), (HIGH, false)]);
        Some((found, way))
    };
    let (first, way) = one(p)?;
    let second = p.read(|p| {
        p.eat("by|times|and|x").then_some(())?;
        one(p)
    });
    match (way, second) {
        (Some(true), None) => Some((Some(first), None)),
        (Some(false), None) => Some((None, Some(first))),
        (None | Some(true), Some((second, None | Some(false)))) => {
            Some((Some(first), Some(second)))
        }
        (Some(false), Some((second, Some(true)))) => Some((Some(second), Some(first))),
        _ => None,
    }
}

fn size(mut p: Phrase) -> Option<Order> {
    let has_verb = p.eat("make|scale|resize|set|change|shrink|enlarge|reduce");
    let is_named = p.eat("the size of the picture|the picture size|picture size|size of the picture|the size of the image|\
        image size");
    // With nothing on it, "make it 800 pixels wide" is about the picture.
    let has_marks = a_mark_is_meant(p) || p.now.has_marks || p.now.has_part;
    if !is_named && !p.eat(PICTURE) && (has_marks || !p.eat("it")) {
        return None;
    }
    p.skip("to|by|is");
    if let Some((width, height)) = p.read(|p| {
        let found = sides(p)?;
        p.over(found)
    }) {
        return Some(Order::PictureSize(width, height));
    }
    if let Some(part) = p.read(super::looks::part_of_its_size) {
        return p.over(Order::PicturePercent(part));
    }
    // "Scale the picture to 50 percent", and "make the picture half".
    let part = percent(&mut p).or_else(|| times(&mut p).map(|times| times * 100.0));
    let part = part.filter(|it| *it > 0.0 && has_verb)?;
    p.over(Order::PicturePercent(part))
}

/// "Make the canvas 1200 by 800 and white".
fn canvas(mut p: Phrase) -> Option<Order> {
    let has_verb = p.eat("make|set|change|give me|add|i want|use|color|colour|fill");
    let begin = p;
    p.skip("the|a|an");
    let mut shade = color(&mut p);
    p.skip("size of the|color of the|colour of the|width of the|height of the");
    p.eat("canvas").then_some(())?;
    p.skip("size|color|colour");
    let (mut width, mut height) = (None, None);
    while !p.is_over() {
        p.skip_and();
        p.skip("to|in|with|of|is|at|a|size");
        if let Some(found) = color(&mut p) {
            shade = Some(found);
            continue;
        }
        let is_height = begin.begins("the height") || begin.begins("height");
        let found = p.read(sides).or_else(|| {
            let only = count(&mut p)?;
            p.skip("pixels|pixel|points");
            let has_side = begin.begins("the width|width") || is_height;
            has_side.then_some(if is_height {
                (None, Some(only))
            } else {
                (Some(only), None)
            })
        })?;
        (width, height) = found;
    }
    let says_something = shade.is_some() || width.is_some() || height.is_some();
    (says_something && (has_verb || !begin.is_empty())).then_some(Order::Canvas {
        width,
        height,
        color: shade,
    })
}

/// "It" is the picture as long as no mark is chosen.
fn whole(p: &mut Phrase) -> bool {
    p.eat(PICTURE) || p.eat("everything|it all") || !p.now.is_chosen && p.eat("it|this")
}

fn turn(mut p: Phrase) -> Option<Order> {
    p.eat("turn|rotate").then_some(())?;
    let is_named = whole(&mut p);
    if !is_named && p.now.is_chosen {
        return None;
    }
    let found = degrees(&mut p)?;
    p.over(Order::TurnPicture(match found {
        90.0 => Turn::Right,
        -90.0 => Turn::Left,
        found => Turn::Degrees(found),
    }))
}

/// "Mirror it left and right", "flip the picture upside down".
fn mirror(mut p: Phrase) -> Option<Order> {
    p.eat("mirror|flip").then_some(())?;
    let is_named = whole(&mut p);
    // Only the picture can be mirrored, so nobody is to lose an arrow by a word that was heard wrong.
    if !is_named && p.now.is_chosen {
        return None;
    }
    p.skip("from");
    let ways = [
        (
            "left and right|left to right|horizontally|sideways|left right|across|right to left",
            Turn::MirrorAcross,
        ),
        (
            "top and bottom|top to bottom|vertically|upside down|down|up and down|bottom to top|top bottom",
            Turn::MirrorDown,
        ),
    ];
    let way = p.one_of(&ways).unwrap_or(Turn::MirrorAcross);
    p.over(Order::TurnPicture(way))
}

/// "Add picture 3", "put the last picture next to this one".
fn add_picture(mut p: Phrase) -> Option<Order> {
    const THERE: &str = "next to this one|beside this one|next to it|beside it|to this one|next to this picture|to it|\
        beside this picture|below it|below this one|to this picture|here|from the library|too";
    p.eat("add|put|insert|place").then_some(())?;
    if p.eat("another picture|one more picture|the last picture|the other picture|the last one from the library|\
        the picture before|a second picture|the previous picture|the last image|another image")
    {
        p.skip(THERE);
        return p.over(Order::AddPicture(None));
    }
    p.skip("the");
    p.eat("picture|image").then_some(())?;
    p.skip("number");
    let found = usize::try_from(count(&mut p)?).ok()?;
    p.skip(THERE);
    p.over(Order::AddPicture(Some(found)))
}
