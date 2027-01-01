//! The settings of each effect, as the design lists them.

use super::EDGES;
use super::KINDS;
use crate::editor::said::amount::{Measure, measured, number, percent, steps, times};
use crate::editor::said::color::color;
use crate::editor::said::phrase::Phrase;
use crate::editor::said::place::spot;
use crate::editor::{Amount, At, Corner, Effect, EffectSetting, FilterKind, Side, Sides, Spot};

const fn measure(noun: &'static str, [more, much, less, little]: [&'static str; 4]) -> Measure {
    Measure {
        noun,
        more,
        much,
        less,
        little,
    }
}

const WIDTH: Measure = measure(
    "width|thickness|size",
    [
        "thicker|wider|broader|bigger",
        "thick|wide|broad|big",
        "thinner|narrower|smaller",
        "thin|narrow|small|fine",
    ],
);
const SOFT: Measure = measure(
    "softness|soft|blur",
    [
        "softer|blurrier",
        "soft|blurry",
        "harder|sharper",
        "hard|sharp",
    ],
);
const DISTANCE: Measure = measure(
    "distance",
    [
        "further away|farther away|further|longer|bigger|larger",
        "away|far away|long|big",
        "closer|nearer|shorter|smaller",
        "close|near|short|small",
    ],
);
const DARK: Measure = measure(
    "darkness|dark|strength",
    [
        "darker|stronger",
        "dark|strong",
        "lighter|weaker",
        "light|weak",
    ],
);
const SIZE: Measure = measure(
    "size",
    [
        "bigger|larger|deeper",
        "big|large|deep",
        "smaller|finer",
        "small|fine|tiny",
    ],
);
const MUCH: Measure = measure(
    "slant|much|strength",
    [
        "stronger|further|more slanted",
        "strong|strongly|slanted",
        "weaker",
        "weak",
    ],
);
const BRIGHTNESS: Measure = measure(
    "brightness|light",
    ["brighter|lighter", "bright", "darker|dimmer", "dark"],
);
const CONTRAST: Measure = measure("contrast", ["", "", "", ""]);
const COLORFUL: Measure = measure(
    "color|colors|colour|colours|saturation",
    [
        "more colorful|more colourful",
        "colorful|colourful",
        "paler|less colorful|less colourful",
        "pale",
    ],
);
const TONE: Measure = measure(
    "tone|warmth|warm",
    ["warmer", "warm", "colder|cooler", "cold|cool"],
);
const STRENGTH: Measure = measure(
    "strength|strong",
    ["stronger|sharper", "strong", "weaker", "weak"],
);
const ALIKE: Measure = measure(
    "how alike|alike|similarity|similar",
    ["", "alike|similar", "", ""],
);
const BIGGER: Measure = measure("size", ["bigger|larger", "big|large", "smaller", "small"]);
const SEE_THROUGH: Measure = measure(
    "see through|transparency|transparent|seethrough",
    [
        "fainter|paler",
        "see through|transparent|faint",
        "",
        "strong",
    ],
);
const ROOM: Measure = measure("room|space|margin|padding", ["", "", "", ""]);
const CORNERS: Measure = measure(
    "corners|corner radius",
    [
        "rounder corners|rounder",
        "round corners|rounded corners|round",
        "",
        "",
    ],
);

/// One thing about this effect. Some words say two.
pub(super) fn setting(p: &mut Phrase, effect: Effect) -> Option<Vec<EffectSetting>> {
    p.read(|p| {
        // What a name or a place begins with, such as "in the corner", is read with it.
        let found = plain(p, effect);
        found.or_else(|| {
            p.skip("with|in|to|be|look|away|by|and");
            p.skip("the|a|an|its");
            p.skip("with|in|to");
            plain(p, effect)
        })
    })
}

fn plain(p: &mut Phrase, effect: Effect) -> Option<Vec<EffectSetting>> {
    use EffectSetting as Set;
    let mut of = |measure: &Measure, set: fn(Amount) -> EffectSetting| {
        p.read(|p| {
            let found = measured(p, measure)?;
            p.skip("of it|of the picture|around it|around the picture|around");
            Some(set(found))
        })
    };
    let one = match effect {
        Effect::Shadow => of(&SOFT, Set::Soft)
            .or_else(|| of(&DARK, Set::Dark))
            .or_else(|| of(&DISTANCE, Set::Distance)),
        Effect::Border => of(&WIDTH, Set::Width)
            .or_else(|| p.read(points).map(Set::Width)).or_else(|| colored(p).map(Set::Color)),
        Effect::Edges => {
            let form = p.one_of(EDGES).map(Set::Edge);
            form.or_else(|| sides(p).map(Set::Sides))
                .or_else(|| measured(p, &SIZE).map(Set::Size))
        }
        Effect::Caption => return caption(p),
        Effect::Slant => slant(p),
        Effect::PageCurl => of(&SIZE, Set::Size).or_else(|| corner(p).map(Set::Corner)),
        Effect::LightAndColor => light(p),
        Effect::Filter => of(&STRENGTH, Set::Strength)
            .or_else(|| p.read(|p| percent(p).map(|it| Set::Strength(Amount::To(it)))))
            .or_else(|| {
                let gray = [("gray|grey", FilterKind::Gray)];
                p.one_of(KINDS).or_else(|| p.one_of(&gray)).map(Set::Filter)
            }),
        Effect::ReplaceColor => of(&ALIKE, Set::Alike).or_else(|| {
            let here = "only here|in the chosen part|in the chosen area|inside the chosen area|only in the chosen area|\
                only in the chosen part|only inside the chosen area|here only|inside the selection|only in the selection|here";
            p.eat(here).then_some(Set::At(At::Free))
        }),
        Effect::Spotlight => spotlight(p),
        Effect::Watermark => of(&SEE_THROUGH, Set::SeeThrough)
            .or_else(|| of(&SIZE, Set::Size))
            .or_else(|| corner(p).map(Set::Corner)),
        Effect::Background => of(&CORNERS, Set::Corners)
            .or_else(|| of(&ROOM, Set::Room))
            .or_else(|| {
                let sharp = "square corners|sharp corners|no round corners|corners square";
                p.eat(sharp).then_some(Set::Corners(Amount::To(0.0)))
            })
            .or_else(|| colored(p).map(Set::Color)),
    };
    one.map(|one| vec![one])
}

fn colored(p: &mut Phrase) -> Option<crate::editor::Color> {
    p.skip("color|colour");
    p.skip("to|of|is");
    color(p)
}

/// "Of 10 points".
fn points(p: &mut Phrase) -> Option<Amount> {
    p.skip("of");
    let found = number(p)?;
    p.eat("points|point|pixels|pixel")
        .then_some(Amount::To(found))
}

/// "All around", "only at the bottom".
pub(super) fn sides(p: &mut Phrase) -> Option<Sides> {
    p.skip("only");
    p.skip("at|on|along");
    p.skip("the");
    let found = p.one_of(&[
        ("all around|all sides|every side|around|all", Sides::All),
        ("top", Sides::Top),
        ("bottom", Sides::Bottom),
    ])?;
    p.skip("side|only|edge");
    Some(found)
}

fn caption(p: &mut Phrase) -> Option<Vec<EffectSetting>> {
    let is_on = !p.eat("without|no|not");
    p.skip("the|todays");
    if p.eat("date|time|date and time|date and the time|day|time and date") {
        return Some(vec![EffectSetting::Date(is_on)]);
    }
    if p.eat(
        "app|site|name of the app|app name|name of the site|website|address of the site|app or site|name of the window|page",
    ) {
        return Some(vec![EffectSetting::App(is_on)]);
    }
    None
}

fn slant(p: &mut Phrase) -> Option<EffectSetting> {
    p.skip("away");
    let side = p.read(|p| {
        p.skip("to|towards");
        p.skip("the");
        let side = p.one_of(&[
            ("left", Side::Left),
            ("right", Side::Right),
            ("top|back", Side::Above),
        ])?;
        p.skip("side");
        Some(EffectSetting::To(side))
    });
    side.or_else(|| measured(p, &MUCH).map(EffectSetting::Much))
        .or_else(|| {
            let percent = p.read(|p| percent(p).map(Amount::To));
            percent.map(EffectSetting::Much)
        })
        .or_else(|| {
            // "A little to the left" and "a little more".
            let many = steps(p)?;
            p.skip("more");
            Some(EffectSetting::Much(Amount::Steps(many)))
        })
}

/// "In the bottom right corner", "in the middle", "the left corner".
fn corner(p: &mut Phrase) -> Option<Corner> {
    p.skip("in|at|on|into");
    let only_side = p.read(|p| {
        p.skip("the");
        let found = p.one_of(&[("left", Corner::BottomLeft), ("right", Corner::BottomRight)])?;
        p.eat("corner").then_some(found)
    });
    only_side.or_else(|| {
        Some(match spot(p)? {
            Spot::TopLeft => Corner::TopLeft,
            Spot::TopRight => Corner::TopRight,
            Spot::BottomLeft => Corner::BottomLeft,
            Spot::BottomRight => Corner::BottomRight,
            Spot::Middle => Corner::Middle,
            _ => return None,
        })
    })
}

fn light(p: &mut Phrase) -> Option<EffectSetting> {
    // "The colors stronger" is the same as "more colorful".
    let stronger = p.read(|p| {
        p.skip("the");
        p.eat("colors|colours").then_some(())?;
        let many = steps(p).unwrap_or(1.0);
        let way = p.one_of(&[
            ("stronger|brighter|more intense|richer", 1.0),
            ("weaker|paler|softer", -1.0),
        ])?;
        Some(EffectSetting::Colorful(Amount::Steps(many * way)))
    });
    stronger
        .or_else(|| measured(p, &CONTRAST).map(EffectSetting::Contrast))
        .or_else(|| measured(p, &COLORFUL).map(EffectSetting::Colorful))
        .or_else(|| measured(p, &TONE).map(EffectSetting::Tone))
        .or_else(|| measured(p, &BRIGHTNESS).map(EffectSetting::Brightness))
}

fn spotlight(p: &mut Phrase) -> Option<EffectSetting> {
    if let Some(round) = p.one_of(&[
        ("round|as a circle|circle|a circle", true),
        ("as a box|box|a box|square", false),
    ]) {
        return Some(EffectSetting::Round(round));
    }
    if let Some(found) = measured(p, &DARK) {
        return Some(EffectSetting::Dark(found));
    }
    let bigger = p.read(|p| {
        let found = times(p).or_else(|| p.eat("bigger by").then(|| number(p))?)?;
        p.skip("times");
        p.skip("as big|bigger|larger|the size|as large");
        Some(Amount::To(found))
    });
    bigger
        .or_else(|| measured(p, &BIGGER))
        .map(EffectSetting::Bigger)
}
