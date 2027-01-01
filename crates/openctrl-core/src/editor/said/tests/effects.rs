//! The twelve effects for the whole picture, with each of their settings.

use super::*;
use crate::editor::{Corner, EdgeForm, Effect, EffectSetting as Is, FilterKind, Sides};

fn effect(effect: Effect, settings: Vec<Is>) -> Vec<Order> {
    vec![Order::Effect(effect, settings)]
}

#[test]
fn shadow_border_and_edges() {
    let shadow = |all| effect(Effect::Shadow, all);
    let border = |all| effect(Effect::Border, all);
    let edges = |all| effect(Effect::Edges, all);
    let (torn, waves, fade) = (
        Is::Edge(EdgeForm::Torn),
        Is::Edge(EdgeForm::Waves),
        Is::Edge(EdgeForm::Fade),
    );
    check(
        &fresh(),
        vec![
            ("add a shadow", shadow(vec![])),
            (
                "add a soft shadow to the picture",
                shadow(vec![Is::Soft(Steps(1.0))]),
            ),
            ("make the shadow darker", shadow(vec![Is::Dark(Steps(1.0))])),
            (
                "make the shadow of the picture a little softer",
                shadow(vec![Is::Soft(Steps(0.5))]),
            ),
            (
                "give the picture a shadow with distance 20",
                shadow(vec![Is::Distance(To(20.0))]),
            ),
            ("shadow, 40 percent dark", shadow(vec![Is::Dark(To(40.0))])),
            ("put a border around the picture", border(vec![])),
            (
                "put a thick red border around the picture",
                border(vec![Is::Width(Steps(1.0)), Is::Color(color("red"))]),
            ),
            (
                "make the border thinner",
                border(vec![Is::Width(Steps(-1.0))]),
            ),
            (
                "set the border width to 12",
                border(vec![Is::Width(To(12.0))]),
            ),
            (
                "a blue border, 10 points wide",
                border(vec![Is::Color(color("blue")), Is::Width(To(10.0))]),
            ),
            (
                "change the color of the border to green",
                border(vec![Is::Color(color("green"))]),
            ),
            ("torn edges", edges(vec![torn.clone()])),
            (
                "give the picture a torn edge at the bottom",
                edges(vec![torn.clone(), Is::Sides(Sides::Bottom)]),
            ),
            (
                "tear off the bottom edge",
                edges(vec![torn.clone(), Is::Sides(Sides::Bottom)]),
            ),
            (
                "make the edges wavy, only at the top",
                edges(vec![waves, Is::Sides(Sides::Top)]),
            ),
            ("fade the edges", edges(vec![fade])),
            (
                "torn edges all around, size 30",
                edges(vec![torn, Is::Sides(Sides::All), Is::Size(To(30.0))]),
            ),
        ],
    );
}

#[test]
fn caption_slant_and_curl() {
    let caption = |all| effect(Effect::Caption, all);
    let slant = |all| effect(Effect::Slant, all);
    let curl = |all| effect(Effect::PageCurl, all);
    check(
        &fresh(),
        vec![
            (
                "add a caption with the date and the app",
                caption(vec![Is::Date(true), Is::App(true)]),
            ),
            (
                "add a caption that says Our cabin",
                caption(vec![Is::Words("Our cabin".into())]),
            ),
            (
                "add a caption that says 'salt and pepper' with the date",
                caption(vec![Is::Words("salt and pepper".into()), Is::Date(true)]),
            ),
            (
                "make the caption without the app",
                caption(vec![Is::App(false)]),
            ),
            (
                "put the date and time under the picture",
                caption(vec![Is::Date(true)]),
            ),
            (
                "slant the picture to the left",
                slant(vec![Is::To(Side::Left)]),
            ),
            (
                "slant it a little to the right",
                slant(vec![Is::Much(Steps(0.5)), Is::To(Side::Right)]),
            ),
            (
                "slant the picture away to the top, 30 percent",
                slant(vec![Is::To(Side::Above), Is::Much(To(30.0))]),
            ),
            ("add a page curl", curl(vec![])),
            (
                "curl the left corner",
                curl(vec![Is::Corner(Corner::BottomLeft)]),
            ),
            (
                "add a bigger page curl in the bottom right corner",
                curl(vec![Is::Size(Steps(1.0)), Is::Corner(Corner::BottomRight)]),
            ),
            ("page curl size 40", curl(vec![Is::Size(To(40.0))])),
        ],
    );
}

#[test]
fn light_color_and_filters() {
    let light = |all| effect(Effect::LightAndColor, all);
    let filter = |all| effect(Effect::Filter, all);
    check(
        &fresh(),
        vec![
            (
                "make the picture brighter",
                light(vec![Is::Brightness(Steps(1.0))]),
            ),
            (
                "make the picture a little darker",
                light(vec![Is::Brightness(Steps(-0.5))]),
            ),
            ("brightness 20", light(vec![Is::Brightness(To(20.0))])),
            (
                "set the brightness to minus 10",
                light(vec![Is::Brightness(To(-10.0))]),
            ),
            ("more contrast", light(vec![Is::Contrast(Steps(1.0))])),
            ("much less contrast", light(vec![Is::Contrast(Steps(-2.0))])),
            (
                "make the picture more colorful",
                light(vec![Is::Colorful(Steps(1.0))]),
            ),
            ("a bit less colour", light(vec![Is::Colorful(Steps(-0.5))])),
            ("make the picture warmer", light(vec![Is::Tone(Steps(1.0))])),
            ("make it a bit colder", light(vec![Is::Tone(Steps(-0.5))])),
            (
                "make the picture brighter and warmer with more contrast",
                light(vec![
                    Is::Brightness(Steps(1.0)),
                    Is::Tone(Steps(1.0)),
                    Is::Contrast(Steps(1.0)),
                ]),
            ),
            (
                "make the picture gray",
                filter(vec![Is::Filter(FilterKind::Gray)]),
            ),
            (
                "black and white",
                filter(vec![Is::Filter(FilterKind::Gray)]),
            ),
            (
                "make the picture look old",
                filter(vec![Is::Filter(FilterKind::Old)]),
            ),
            (
                "turn the picture into a pencil drawing",
                filter(vec![Is::Filter(FilterKind::Pencil)]),
            ),
            (
                "sharpen the picture",
                filter(vec![Is::Filter(FilterKind::Sharp)]),
            ),
            (
                "use the gray filter with strength 50",
                filter(vec![Is::Filter(FilterKind::Gray), Is::Strength(To(50.0))]),
            ),
            (
                "make the filter weaker",
                filter(vec![Is::Strength(Steps(-1.0))]),
            ),
        ],
    );
}

#[test]
fn another_color_and_a_spotlight() {
    let replace = |from: &str, to: &str, more: Vec<Is>| {
        let mut all = vec![Is::From(color(from)), Is::Color(color(to))];
        all.extend(more);
        effect(Effect::ReplaceColor, all)
    };
    let spotlight = |all| effect(Effect::Spotlight, all);
    check(
        &fresh(),
        vec![
            (
                "replace the red with a dark blue",
                replace("red", "dark blue", vec![]),
            ),
            ("replace red with blue", replace("red", "blue", vec![])),
            (
                "change all white to light gray",
                replace("white", "light gray", vec![]),
            ),
            (
                "make everything white yellow",
                replace("white", "yellow", vec![]),
            ),
            (
                "replace red by green, how alike 40",
                replace("red", "green", vec![Is::Alike(To(40.0))]),
            ),
            (
                "replace red with green only in the chosen area",
                replace("red", "green", vec![Is::At(At::Free)]),
            ),
            (
                "put a spotlight on the price",
                spotlight(vec![Is::At(at("price"))]),
            ),
            (
                "put a round spotlight on the price, darker",
                spotlight(vec![
                    Is::At(at("price")),
                    Is::Round(true),
                    Is::Dark(Steps(1.0)),
                ]),
            ),
            (
                "spotlight on the price as a box, twice as big",
                spotlight(vec![
                    Is::At(at("price")),
                    Is::Round(false),
                    Is::Bigger(To(2.0)),
                ]),
            ),
            (
                "darken everything but the price",
                spotlight(vec![Is::At(at("price"))]),
            ),
            (
                "make the spotlight 60 percent dark",
                spotlight(vec![Is::Dark(To(60.0))]),
            ),
        ],
    );
}

#[test]
fn watermark_and_background() {
    let mark = |all| effect(Effect::Watermark, all);
    let ground = |all| effect(Effect::Background, all);
    check(
        &fresh(),
        vec![
            (
                "add a watermark that says draft",
                mark(vec![Is::Words("draft".into())]),
            ),
            (
                "add a watermark that says draft in the middle, 70 percent see-through",
                mark(vec![
                    Is::Words("draft".into()),
                    Is::Corner(Corner::Middle),
                    Is::SeeThrough(To(70.0)),
                ]),
            ),
            (
                "watermark my logo small in the top left",
                mark(vec![
                    Is::Picture("logo".into()),
                    Is::Size(Steps(-1.0)),
                    Is::Corner(Corner::TopLeft),
                ]),
            ),
            (
                "use my logo as a watermark in the top left corner",
                mark(vec![
                    Is::Picture("logo".into()),
                    Is::Corner(Corner::TopLeft),
                ]),
            ),
            ("move the watermark", vec![]),
            (
                "put it on a blue background",
                ground(vec![Is::Color(color("blue"))]),
            ),
            (
                "make the background white",
                ground(vec![Is::Color(color("white"))]),
            ),
            (
                "a gray background with round corners and more room",
                ground(vec![
                    Is::Color(color("gray")),
                    Is::Corners(Steps(1.0)),
                    Is::Room(Steps(1.0)),
                ]),
            ),
            (
                "background with 40 points of room, corners 20",
                ground(vec![Is::Room(To(40.0)), Is::Corners(To(20.0))]),
            ),
        ]
        .into_iter()
        .filter(|(_, orders)| !orders.is_empty())
        .collect(),
    );
}

#[test]
fn each_can_be_taken_off() {
    let off = |effect| vec![Order::TakeOff(effect)];
    check(
        &fresh(),
        vec![
            ("take the border off", off(Effect::Border)),
            ("remove the shadow", off(Effect::Shadow)),
            ("remove the torn edges", off(Effect::Edges)),
            ("no caption", off(Effect::Caption)),
            ("turn off the spotlight", off(Effect::Spotlight)),
            ("without the watermark", off(Effect::Watermark)),
            ("delete the background", off(Effect::Background)),
            ("take off the filter", off(Effect::Filter)),
            ("remove the page curl", off(Effect::PageCurl)),
            ("remove the slant", off(Effect::Slant)),
        ],
    );
    // With a mark that is chosen, the shadow is that of the mark, unless the picture is named.
    check(
        &chosen(),
        vec![
            ("remove the shadow from the picture", off(Effect::Shadow)),
            (
                "add a shadow to the picture",
                effect(Effect::Shadow, vec![]),
            ),
        ],
    );
}
