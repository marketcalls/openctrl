//! What changes the whole picture: "a thick red border", "torn edges at the bottom", "a spotlight on the price".

mod setting;

use super::change::a_mark_is_meant;
use super::color::color;
use super::open::written;
use super::part::EDGES;
use super::phrase::{Phrase, Sentence};
use super::picture::PICTURE;
use super::place::{Wanted, thing};
use crate::editor::{Amount, At, EdgeForm, Effect, EffectSetting, FilterKind, Order, Sides};
use setting::{setting, sides};

/// The word for each, and the same as a thing that somebody puts on.
const NAMES: &[(&str, Effect)] = &[
    ("shadow|drop shadow", Effect::Shadow),
    ("border|frame", Effect::Border),
    ("edges|edge", Effect::Edges),
    ("caption", Effect::Caption),
    ("slant", Effect::Slant),
    ("page curl|curl|curled corner|curled page", Effect::PageCurl),
    ("filter", Effect::Filter),
    ("spotlight|spot light", Effect::Spotlight),
    ("watermark|water mark", Effect::Watermark),
    ("background", Effect::Background),
];

const VERBS: &str = "add|put|put on|give it|give the picture|give this|make|make it|set|use|apply|i want|with|draw|turn on|\
    switch on|show|change|give|insert|create|have";

pub(super) fn read(p: Phrase) -> Option<Vec<Order>> {
    const READERS: [fn(Phrase) -> Option<Order>; 10] = [
        replace, light, filter, tear, slant, curl, spotlight, watermark, caption, named,
    ];
    let one = || READERS.iter().find_map(|read| read(p));
    take_off(p).or_else(|| one().map(|one| vec![one]))
}

/// "The border" is one, unless something in the picture is called so.
pub(super) fn is_an_effect(at: &At) -> bool {
    let At::Named(name) = at else { return false };
    let mut names = NAMES.iter().flat_map(|(names, _)| names.split('|'));
    names.any(|known| name.eq_ignore_ascii_case(known))
}

/// The words that say that all of the picture is meant.
fn target(p: &mut Phrase) -> bool {
    p.read(|p| {
        p.skip("to|on|of|around|for|from|under|below|over|across|behind|in|at");
        let is_it = p.eat(PICTURE) || !p.now.is_chosen && p.eat("it|this|everything|all of it");
        is_it.then_some(())
    })
    .is_some()
}

/// One of them, or several: "remove the border and the shadow".
fn take_off(mut p: Phrase) -> Option<Vec<Order>> {
    let is_taken = p.eat(
        "take off|remove|delete|turn off|switch off|get rid of|no|without|clear|take away|take",
    );
    p.skip("the|a|an|any|its");
    let known = [
        ("light and color|light and colour", Effect::LightAndColor),
        (
            "color replacement|replaced color|replaced colour",
            Effect::ReplaceColor,
        ),
        ("torn edges|torn edge|wavy edges|faded edges", Effect::Edges),
        (
            "black and white|gray filter|grey filter|sharpening",
            Effect::Filter,
        ),
        ("slanting", Effect::Slant),
    ];
    let name = p;
    let found = p.one_of(&known).or_else(|| p.one_of(NAMES))?;
    let is_off = p.eat("off|away|off again|again");
    if !is_taken && !is_off {
        return None;
    }
    p.skip("again");
    let is_named = target(&mut p);
    // Both are also something that a mark has.
    let can_be_a_mark =
        found == Effect::Shadow || found == Effect::Edges && name.begins("edge|edges");
    let is_for_a_mark = can_be_a_mark && !is_named && a_mark_is_meant(p);
    p.skip("off|away|again");
    if is_for_a_mark {
        return None;
    }
    let mut all = vec![Order::TakeOff(found)];
    while let Some(next) = p.read(|p| {
        p.skip_and();
        p.skip("the|any|its");
        p.one_of(NAMES)
    }) {
        all.push(Order::TakeOff(next));
        p.skip("off|away");
    }
    p.over(all)
}

/// The settings up to the end. Nothing if one word is not understood.
fn settings(mut p: Phrase, effect: Effect) -> Option<Vec<EffectSetting>> {
    let mut all = Vec::new();
    while !p.is_over() {
        p.skip_and();
        p.skip("make it|with it|but|only|thats|that is|which is");
        // A spotlight is for a part of it, and "this" can be that part.
        if effect != Effect::Spotlight && target(&mut p) {
            continue;
        }
        all.extend(setting(&mut p, effect)?);
    }
    Some(all)
}

/// "A thick red border around the picture", "background blue", "make the shadow softer".
fn named(mut p: Phrase) -> Option<Order> {
    /// More words than these do not stand before the name of an effect.
    const MOST: usize = 8;
    if let Some(found) = of_an_effect(p) {
        return Some(found);
    }
    let has_verb = p.eat(VERBS);
    let has_target = has_verb && p.sentence.words[p.at - 1].plain != "it" && target(&mut p);
    p.skip("to|in|into|on");
    p.skip("the|a|an|some");
    (0..=MOST.min(p.rest().len())).find_map(|before| {
        let mut behind = p.from(p.at + before);
        let effect = behind.one_of(NAMES)?;
        let mut all = settings(p.until(p.at + before), effect)?;
        // "The color of the border" and "the width of the border" stand before it, too.
        let more = settings(behind, effect)?;
        let is_about_the_picture = has_target || targets(behind);
        all.extend(more);
        let is_certain = match effect {
            Effect::Shadow => is_about_the_picture || !a_mark_is_meant(p),
            // "The edge" is a part of a mark. Torn ones are not.
            Effect::Edges => all.iter().any(|it| matches!(it, EffectSetting::Edge(_))),
            // "Give it a border" with a mark that is chosen can mean either.
            _ => is_about_the_picture || !has_it(p) || !p.now.is_chosen,
        };
        is_certain.then_some(Order::Effect(effect, all))
    })
}

/// "Change the color of the border to green" is the same as "border color green".
fn of_an_effect(mut p: Phrase) -> Option<Order> {
    p.skip("change|set|make|turn");
    p.skip("the");
    let what = p.next()?;
    p.eat("of").then_some(())?;
    p.skip("the|my");
    let effect = p.one_of(NAMES)?;
    p.skip("to|into|at");
    let words = [what].into_iter().chain(p.rest());
    let sentence = Sentence::of(words.cloned().collect(), p.sentence);
    let all = settings(sentence.all(p.now), effect)?;
    (!all.is_empty()).then_some(Order::Effect(effect, all))
}

fn has_it(p: Phrase) -> bool {
    let before = p.sentence.words[..p.at].iter();
    before.rev().take(3).any(|word| word.plain == "it")
}

fn targets(p: Phrase) -> bool {
    (p.at..p.end).any(|at| target(&mut p.from(at)))
}

/// "Replace red with blue", "make everything white yellow".
fn replace(mut p: Phrase) -> Option<Order> {
    let has_verb = p.eat("replace|swap|change|turn|exchange");
    if !has_verb && !p.eat("make") {
        return None;
    }
    let is_all = p.eat("all the|all of the|all|every|everything that is|everything thats|everything|the color|the colour|\
        a color");
    (has_verb || is_all).then_some(())?;
    p.skip("the");
    let from = color(&mut p)?;
    p.skip("parts|things|pixels|areas|letters");
    let has_word = p.eat("with|by|to|into|for");
    (has_word || !has_verb).then_some(())?;
    p.skip("a|an|the");
    let to = color(&mut p)?;
    (from != to).then_some(())?;
    let mut all = vec![EffectSetting::From(from), EffectSetting::Color(to)];
    all.extend(settings(p, Effect::ReplaceColor)?);
    Some(Order::Effect(Effect::ReplaceColor, all))
}

/// "Make the picture brighter", "more contrast", "brightness 20".
fn light(mut p: Phrase) -> Option<Order> {
    p.skip("make|set|change|give|i want|turn|add|increase|raise");
    let is_named = target(&mut p) || p.begins("colors|colours|the colors|the colours");
    // A mark becomes lighter or darker itself, and nobody knows which of both is meant.
    if !is_named && p.now.is_chosen && p.contains("brighter|darker|lighter|dimmer") {
        return None;
    }
    let all = settings(p, Effect::LightAndColor)?;
    (!all.is_empty()).then_some(Order::Effect(Effect::LightAndColor, all))
}

const KINDS: &[(&str, FilterKind)] = &[
    (
        "black and white|grayscale|greyscale|gray scale|grey scale|colorless|without color|without colors|without colour",
        FilterKind::Gray,
    ),
    (
        "old|vintage|sepia|like an old photo|an old photo|like an old picture|antique",
        FilterKind::Old,
    ),
    (
        "pencil|a pencil drawing|pencil drawing|like a pencil drawing|like a drawing|a drawing|a pencil sketch|pencil sketch|\
         like drawn with a pencil|like a pencil sketch|drawn with a pencil",
        FilterKind::Pencil,
    ),
    ("sharp|sharper", FilterKind::Sharp),
];
/// With the word "filter", or if the whole picture is named. A mark can be gray as well.
const GRAY: &[(&str, FilterKind)] = &[("gray|grey", FilterKind::Gray)];

fn filter(mut p: Phrase) -> Option<Order> {
    let on = |kind, more: Vec<EffectSetting>| {
        let mut all = vec![EffectSetting::Filter(kind)];
        all.extend(more);
        Some(Order::Effect(Effect::Filter, all))
    };
    if p.eat("sharpen") {
        target(&mut p);
        return on(FilterKind::Sharp, settings(p, Effect::Filter)?);
    }
    let has_verb = p.eat("make|turn|put|use|add|give|show|apply|change|set");
    let is_named = target(&mut p);
    p.skip("look|into|to|in|be");
    p.skip("the|a|an");
    let strength = p.read(|p| {
        let many = super::amount::steps(p)?;
        p.begins("sharper")
            .then_some(EffectSetting::Strength(Amount::Steps(many)))
    });
    let kind = p.one_of(KINDS).or_else(|| {
        let kind = p.read(|p| p.one_of(GRAY));
        kind.filter(|_| is_named || p.begins("filter"))
    })?;
    let has_filter = p.eat("filter");
    // "Old" and "sharp" alone are words like any other.
    (has_filter || has_verb || is_named || kind == FilterKind::Gray || p.contains("sharper"))
        .then_some(())?;
    let mut more: Vec<_> = strength.into_iter().collect();
    more.extend(settings(p, Effect::Filter)?);
    on(kind, more)
}

/// "Tear off the bottom edge", "fade the edges", "torn at the bottom".
fn tear(mut p: Phrase) -> Option<Order> {
    let form = p.one_of(&[
        ("tear|tear off|rip|rip off", EdgeForm::Torn),
        ("fade|fade out", EdgeForm::Fade),
    ])?;
    p.skip("the");
    let side = sides(&mut p);
    p.skip("of");
    p.skip("the");
    if !p.eat("edges|edge|borders") && side.is_none() {
        return None;
    }
    let mut all = vec![EffectSetting::Edge(form)];
    all.extend(
        side.filter(|side| *side != Sides::All)
            .map(EffectSetting::Sides),
    );
    all.extend(settings(p, Effect::Edges)?);
    Some(Order::Effect(Effect::Edges, all))
}

/// "Slant the picture a little to the left".
fn slant(mut p: Phrase) -> Option<Order> {
    let is_verb = p.eat("slant|lean|make it slanted|slanted");
    is_verb.then_some(())?;
    target(&mut p);
    Some(Order::Effect(Effect::Slant, settings(p, Effect::Slant)?))
}

/// "Curl the right corner".
fn curl(mut p: Phrase) -> Option<Order> {
    p.eat("curl|curl up|bend").then_some(())?;
    target(&mut p);
    let all = settings(p, Effect::PageCurl)?;
    Some(Order::Effect(Effect::PageCurl, all))
}

/// "Spotlight on the price", "darken everything but the price".
fn spotlight(mut p: Phrase) -> Option<Order> {
    const OTHERS: &str = "darken everything but|darken everything except|darken everything around|darken all but|\
        make everything dark but|make everything darker except|make everything dark except|make everything dark around|\
        make everything darker but|darken the rest around|dim everything but|dim everything except|dim everything around|\
        shine a light on";
    let effect = Effect::Spotlight;
    let mut round = None;
    if !p.eat(OTHERS) {
        p.skip(VERBS);
        p.skip("the|a|an");
        round = p.one_of(&[("round", true), ("square|box", false)]);
        p.eat("spotlight|spot light").then_some(())?;
    }
    let round = round.map(EffectSetting::Round).into_iter();
    // "Make the spotlight darker" says nothing about where it is.
    if let Some(found) = settings(p, effect) {
        return Some(Order::Effect(effect, round.chain(found).collect()));
    }
    p.skip("on|onto|at|for|over|around");
    let at = thing(&mut p, Wanted::ONE, &|rest| {
        settings(rest, effect).is_some()
    })?;
    (at != At::Everything).then_some(())?;
    let all = [EffectSetting::At(at)].into_iter().chain(round);
    Some(Order::Effect(
        effect,
        all.chain(settings(p, effect)?).collect(),
    ))
}

const SAYS: &str =
    "that says|saying|which says|with the words|with the text|with the word|that reads|with";

/// "My logo" is one. "My name" is a text that somebody else has to know.
fn is_a_picture(p: Phrase) -> bool {
    p.begins("logo|picture|image|photo|symbol|icon|sign|stamp")
}

/// "A watermark that says draft in the corner", "put my logo on it as a watermark".
fn watermark(mut p: Phrase) -> Option<Order> {
    let effect = Effect::Watermark;
    let has_verb = p.eat("add|put|use|make|set|i want|insert|give it|give the picture|write");
    let ends = |rest: Phrase| settings(rest, effect).is_some();
    let as_one = |mut p: Phrase| {
        target(&mut p);
        p.eat("as a watermark|as the watermark|as watermark|as a water mark")
            .then_some(())?;
        settings(p, effect)
    };
    let begin = p;
    p.skip("the|a|an|my");
    let mut all = Vec::new();
    if p.eat("watermark|water mark") {
        if let Some(found) = settings(p, effect) {
            return Some(Order::Effect(effect, found));
        }
        let has_picture = p.read(|p| {
            p.eat("with my|with the|from my|my|with my own")
                .then_some(())?;
            is_a_picture(*p).then_some(())
        });
        if has_picture.is_some() {
            let words = written(&mut p, &ends)?;
            all.push(EffectSetting::Picture(words.into()));
        } else {
            target(&mut p);
            p.skip(SAYS);
            let words = written(&mut p, &ends)?;
            all.push(EffectSetting::Words(words.into()));
        }
        all.extend(settings(p, effect)?);
        return Some(Order::Effect(effect, all));
    }
    has_verb.then_some(())?;
    p = begin;
    let is_picture = p.eat("my|the") && is_a_picture(p);
    // Nobody here knows what "my name" is.
    if p.at > begin.at && !is_picture {
        return None;
    }
    let words = written(&mut p, &|rest| as_one(rest).is_some())?;
    all.push(match is_picture {
        true => EffectSetting::Picture(words.into()),
        false => EffectSetting::Words(words.into()),
    });
    all.extend(as_one(p)?);
    Some(Order::Effect(effect, all))
}

/// "Put the date under the picture", "a caption with the date and the app that says our cabin".
fn caption(mut p: Phrase) -> Option<Order> {
    let effect = Effect::Caption;
    let ends = |rest: Phrase| settings(rest, effect).is_some();
    let has_verb = p.eat("add|put|write|show|make|set|use|i want|insert|give it|give the picture");
    let begin = p;
    p.skip("the|a|an");
    if p.eat("caption") {
        if let Some(found) = settings(p, effect) {
            return Some(Order::Effect(effect, found));
        }
        target(&mut p);
        p.skip(SAYS);
        let words = written(&mut p, &ends)?;
        let mut all = vec![EffectSetting::Words(words.into())];
        all.extend(settings(p, effect)?);
        return Some(Order::Effect(effect, all));
    }
    has_verb.then_some(())?;
    // Without the word itself, it has to be said that it stands on the picture or below it.
    let p = begin;
    targets(p).then_some(())?;
    let all = settings(p, effect)?;
    (!all.is_empty()).then_some(Order::Effect(effect, all))
}
