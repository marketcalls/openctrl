//! "A soft blue shadow to the bottom right, 5 points away".

use super::About;
use crate::editor::said::amount::{Measure, measured, steps};
use crate::editor::said::color::color;
use crate::editor::said::phrase::Phrase;
use crate::editor::said::place::spot;
use crate::editor::{Amount, Direction, Setting, ShadowSetting, Spot};

const SOFT: Measure = Measure {
    noun: "softness|soft",
    more: "softer|blurrier",
    much: "soft|blurry",
    less: "harder|sharper",
    little: "hard|sharp",
};
const DISTANCE: Measure = Measure {
    noun: "distance|how far",
    more: "further away|farther away|further|longer",
    much: "away|far away|long",
    less: "closer|nearer|shorter",
    little: "close|near|short",
};

pub(super) fn shadow(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    if p.eat("no shadow|without a shadow|without shadow|without the shadow|without any shadow|no shadow at all") {
        return Some(vec![Setting::Shadow(ShadowSetting::On(false))]);
    }
    let is_new = !p.eat("the|its");
    p.skip("a|an|some");
    let mut found = Vec::new();
    while !p.begins("shadow|drop shadow") {
        found.push(one(p)?);
    }
    p.skip("drop");
    p.eat("shadow");
    about.owned(p);
    if is_new {
        found.insert(0, ShadowSetting::On(true));
    }
    while let Some(next) = p.read(|p| {
        p.skip("and|with|a|thats|that is|which is|falling|that falls|fall|falls|in|to be|to");
        one(p).or_else(|| direction(p).map(ShadowSetting::Direction))
    }) {
        found.push(next);
    }
    (!found.is_empty()).then(|| found.into_iter().map(Setting::Shadow).collect())
}

fn one(p: &mut Phrase) -> Option<ShadowSetting> {
    if let Some(color) = color(p) {
        return Some(ShadowSetting::Color(color));
    }
    let bigger = |p: &mut Phrase| {
        let many = steps(p).unwrap_or(1.0);
        let way = p.one_of(&[("bigger|larger|big|large", 1.0), ("smaller|small", -1.0)])?;
        Some(Amount::Steps(many * way))
    };
    measured(p, &SOFT)
        .map(ShadowSetting::Soft)
        .or_else(|| measured(p, &DISTANCE).map(ShadowSetting::Distance))
        .or_else(|| p.read(bigger).map(ShadowSetting::Distance))
}

fn direction(p: &mut Phrase) -> Option<Direction> {
    let sides = [
        (
            "below|under it|down|downwards|underneath",
            Direction::Bottom,
        ),
        ("above|up|upwards", Direction::Top),
        (
            "around|all around|all around it|around it|on all sides|evenly|evenly around",
            Direction::Around,
        ),
    ];
    if let Some(found) = p.one_of(&sides) {
        return Some(found);
    }
    p.skip("to|on|at|towards|in");
    Some(match spot(p)? {
        Spot::TopLeft => Direction::TopLeft,
        Spot::Top => Direction::Top,
        Spot::TopRight => Direction::TopRight,
        Spot::Left => Direction::Left,
        Spot::Middle => Direction::Around,
        Spot::Right => Direction::Right,
        Spot::BottomLeft => Direction::BottomLeft,
        Spot::Bottom => Direction::Bottom,
        Spot::BottomRight => Direction::BottomRight,
    })
}
