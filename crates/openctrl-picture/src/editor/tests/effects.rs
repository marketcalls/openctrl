//! What changes the whole picture.

use super::*;
use openctrl_core::editor::{Amount, Corner, Effect, EffectSetting, FilterKind, Form};

fn on(effect: Effect, settings: &[EffectSetting]) -> Order {
    Order::Effect(effect, settings.to_vec())
}

#[test]
fn each_goes_on_and_off_again() {
    let mut editor = page(1.0);
    for effect in Effect::ALL {
        let settings = match effect {
            Effect::ReplaceColor => vec![
                EffectSetting::From(Color::WHITE),
                EffectSetting::Color(Color::BLUE),
            ],
            Effect::Watermark => vec![EffectSetting::Words("Draft".into())],
            _ => Vec::new(),
        };
        refuses(&mut editor, Order::TakeOff(effect));
        assert_eq!(does(&mut editor, on(effect, &settings)), effect.name());
    }
    let whole = editor.sheet().whole.clone();
    assert!(whole.shadow.is_some() && whole.replaced.is_some() && whole.spotlight.is_some());
    let caption = whole.caption.unwrap();
    assert!(caption.date && caption.app);
    for effect in Effect::ALL {
        does(&mut editor, Order::TakeOff(effect));
    }
    assert_eq!(editor.sheet().whole, Whole::default());
}

#[test]
fn an_effect_begins_as_the_design_shows_it() {
    let mut editor = page(1.0);
    for effect in [Effect::PageCurl, Effect::Background, Effect::Border] {
        does(&mut editor, on(effect, &[]));
    }
    let whole = editor.sheet().whole.clone();
    // A quarter of the picture, and not a quarter of a point or 60 times its size.
    assert_eq!(whole.curl.unwrap().size, 0.25);
    let larger = EffectSetting::Size(Amount::To(40.0));
    does(&mut editor, on(Effect::PageCurl, &[larger]));
    assert_eq!(editor.sheet().whole.curl.unwrap().size, 0.4);
    let background = whole.background.unwrap();
    assert_eq!((background.room, background.corners), (26.0, 10.0));
    assert_eq!(whole.border.unwrap().width, 6.0);
}

#[test]
fn a_caption_says_only_what_was_wanted() {
    let mut editor = page(1.0);
    let words = EffectSetting::Words("At the lake".into());
    does(&mut editor, on(Effect::Caption, &[words]));
    let caption = editor.sheet().whole.caption.clone().unwrap();
    assert!(!caption.date && !caption.app && caption.words == "At the lake");
}

#[test]
fn a_setting_changes_what_is_on_and_keeps_the_rest() {
    let mut editor = page(1.0);
    let wide = EffectSetting::Width(Amount::To(12.0));
    does(&mut editor, on(Effect::Border, std::slice::from_ref(&wide)));
    does(
        &mut editor,
        on(Effect::Border, &[EffectSetting::Color(Color::RED)]),
    );
    let border = editor.sheet().whole.border.unwrap();
    assert_eq!((border.width, border.color), (12.0, Color::RED));
    refuses(&mut editor, on(Effect::Border, &[wide]));
    does(
        &mut editor,
        on(Effect::Filter, &[EffectSetting::Filter(FilterKind::Old)]),
    );
    assert_eq!(editor.sheet().whole.filter.unwrap().kind, FilterKind::Old);
}

#[test]
fn no_number_gets_outside_of_its_limits() {
    for value in [f32::NAN, f32::INFINITY, -1e20, 1e20] {
        for by in [Amount::To(value), Amount::Steps(value)] {
            let settings = [
                EffectSetting::Width(by),
                EffectSetting::Soft(by),
                EffectSetting::Distance(by),
                EffectSetting::Dark(by),
                EffectSetting::Size(by),
                EffectSetting::Much(by),
                EffectSetting::Brightness(by),
                EffectSetting::Contrast(by),
                EffectSetting::Colorful(by),
                EffectSetting::Tone(by),
                EffectSetting::Strength(by),
                EffectSetting::Alike(by),
                EffectSetting::Bigger(by),
                EffectSetting::SeeThrough(by),
                EffectSetting::Room(by),
                EffectSetting::Corners(by),
                EffectSetting::From(Color::RED),
                EffectSetting::Color(Color::BLUE),
                EffectSetting::Words("Draft".into()),
            ];
            let mut editor = page(1.0);
            for effect in Effect::ALL {
                does(&mut editor, on(effect, &settings));
            }
            let whole = editor.sheet().whole.clone();
            let part = |value: f32| (0.0..=1.0).contains(&value);
            let both = |value: f32| (-1.0..=1.0).contains(&value);
            let size = |value: f32| (0.0..=400.0).contains(&value);
            let (shadow, light) = (whole.shadow.unwrap(), whole.light.unwrap());
            assert!(part(shadow.dark) && size(shadow.soft) && size(shadow.distance));
            assert!(both(light.brightness) && both(light.contrast));
            assert!(both(light.colorful) && both(light.tone));
            assert!(part(whole.slant.unwrap().much) && part(whole.filter.unwrap().strength));
            assert!(part(whole.replaced.unwrap().alike));
            let spotlight = whole.spotlight.unwrap();
            assert!(part(spotlight.dark) && (1.0..=4.0).contains(&spotlight.bigger));
            let watermark = whole.watermark.unwrap();
            assert!(part(watermark.see_through) && size(watermark.size));
            let background = whole.background.unwrap();
            assert!(size(background.room) && size(background.corners));
            assert!(size(whole.border.unwrap().width) && size(whole.curl.unwrap().size));
            assert!(size(whole.edges.unwrap().size));
        }
    }
}

#[test]
fn a_spotlight_is_on_what_was_named_or_chosen() {
    let light = |editor: &Editor| editor.sheet().whole.spotlight.unwrap().area;
    let mut editor = page(1.0);
    does(
        &mut editor,
        on(Effect::Spotlight, &[EffectSetting::At(named("Save"))]),
    );
    same_area(&light(&editor), &SAVE);
    does(
        &mut editor,
        on(Effect::Spotlight, &[EffectSetting::Round(false)]),
    );
    same_area(&light(&editor), &SAVE);
    let mut editor = page(1.0);
    does(&mut editor, Order::Area(Form::Box, named("Cancel")));
    does(&mut editor, on(Effect::Spotlight, &[]));
    same_area(&light(&editor), &CANCEL);
    refuses(
        &mut editor,
        on(Effect::Spotlight, &[EffectSetting::At(named("Invoice"))]),
    );
}

#[test]
fn a_color_is_replaced_only_in_the_chosen_part() {
    let mut editor = page(1.0);
    let both = [
        EffectSetting::From(Color::WHITE),
        EffectSetting::Color(Color::BLUE),
    ];
    refuses(&mut editor, on(Effect::ReplaceColor, &both[..1]));
    does(&mut editor, Order::Area(Form::Box, named("Save")));
    does(&mut editor, on(Effect::ReplaceColor, &both));
    let only_in = |editor: &Editor| editor.sheet().whole.replaced.unwrap().only_in;
    same_area(&only_in(&editor).unwrap(), &SAVE);
    does(
        &mut editor,
        on(Effect::ReplaceColor, &[EffectSetting::At(At::Everything)]),
    );
    assert_eq!(only_in(&editor), None);
}

#[test]
fn a_watermark_has_words_or_a_picture_that_is_known() {
    let mut editor = page(1.0);
    refuses(&mut editor, on(Effect::Watermark, &[]));
    let sign = || EffectSetting::Picture("my sign".into());
    refuses(&mut editor, on(Effect::Watermark, &[sign()]));
    editor.know_picture("Sign", Arc::new(Pixmap::new(4, 4).unwrap()));
    does(
        &mut editor,
        on(
            Effect::Watermark,
            &[sign(), EffectSetting::Corner(Corner::Middle)],
        ),
    );
    let mark = editor.sheet().whole.watermark.clone().unwrap();
    assert!(mark.picture.is_some() && mark.corner == Corner::Middle);
}
