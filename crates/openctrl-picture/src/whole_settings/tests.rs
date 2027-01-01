use crate::sheet::{Background, Border, Light, SharedPicture, Spotlight, Watermark, Whole};
use crate::testing::{area, plain};
use openctrl_core::editor::{
    Amount, At, Color, Corner, EdgeForm, Effect, EffectSetting, FilterKind, Side, Sides,
};
use std::sync::Arc;

const PLACE: openctrl_core::editor::Area = openctrl_core::editor::Area {
    x: 20.0,
    y: 30.0,
    width: 100.0,
    height: 40.0,
};

fn with(effect: Effect, settings: &[EffectSetting]) -> Whole {
    let mut whole = Whole::default();
    whole.set(effect, settings, Some(PLACE));
    whole
}

/// How many effects are on.
fn count(whole: &Whole) -> usize {
    [
        whole.shadow.is_some(),
        whole.border.is_some(),
        whole.edges.is_some(),
        whole.caption.is_some(),
        whole.slant.is_some(),
        whole.curl.is_some(),
        whole.light.is_some(),
        whole.filter.is_some(),
        whole.replaced.is_some(),
        whole.spotlight.is_some(),
        whole.watermark.is_some(),
        whole.background.is_some(),
    ]
    .iter()
    .filter(|on| **on)
    .count()
}

#[test]
fn each_effect_goes_on_alone_and_comes_off_again() {
    for effect in Effect::ALL {
        let mut whole = with(effect, &[]);
        assert_eq!(count(&whole), 1, "{effect:?}");
        whole.take_off(effect);
        assert_eq!(whole, Whole::default(), "{effect:?}");
        whole.take_off(effect);
        assert_eq!(whole, Whole::default(), "{effect:?}");
    }
}

#[test]
fn taking_one_off_leaves_the_others() {
    let mut whole = Whole::default();
    for effect in Effect::ALL {
        whole.set(effect, &[], Some(PLACE));
    }
    assert_eq!(count(&whole), 12);
    whole.take_off(Effect::Slant);
    assert_eq!(count(&whole), 11);
    assert!(whole.slant.is_none());
}

#[test]
fn what_is_said_is_what_it_gets() {
    use EffectSetting as Is;
    let whole = with(
        Effect::Shadow,
        &[
            Is::Soft(Amount::To(30.0)),
            Is::Distance(Amount::To(5.0)),
            Is::Dark(Amount::To(70.0)),
        ],
    );
    let shadow = whole.shadow.unwrap();
    assert_eq!(
        (shadow.soft, shadow.distance, shadow.dark),
        (30.0, 5.0, 0.7)
    );

    let whole = with(
        Effect::Border,
        &[Is::Color(Color::RED), Is::Width(Amount::To(9.0))],
    );
    let red = Border {
        color: Color::RED,
        width: 9.0,
    };
    assert_eq!(whole.border, Some(red));

    let whole = with(
        Effect::Edges,
        &[
            Is::Edge(EdgeForm::Round),
            Is::Sides(Sides::Bottom),
            Is::Size(Amount::To(20.0)),
        ],
    );
    let edges = whole.edges.unwrap();
    assert_eq!(
        (edges.form, edges.sides, edges.size),
        (EdgeForm::Round, Sides::Bottom, 20.0)
    );

    let whole = with(
        Effect::Caption,
        &[Is::Date(false), Is::App(false), Is::Words("Lunch".into())],
    );
    let caption = whole.caption.unwrap();
    assert!(!caption.date && !caption.app);
    assert_eq!(caption.words, "Lunch");

    let whole = with(
        Effect::Slant,
        &[Is::To(Side::Left), Is::Much(Amount::To(50.0))],
    );
    let slant = whole.slant.unwrap();
    assert_eq!((slant.to, slant.much), (Side::Left, 0.5));

    let whole = with(
        Effect::PageCurl,
        &[Is::Corner(Corner::TopLeft), Is::Size(Amount::To(40.0))],
    );
    let curl = whole.curl.unwrap();
    assert_eq!((curl.corner, curl.size), (Corner::TopLeft, 0.4));
}

#[test]
fn what_is_said_about_colors_and_places_is_what_it_gets() {
    use EffectSetting as Is;
    let whole = with(
        Effect::LightAndColor,
        &[
            Is::Brightness(Amount::To(20.0)),
            Is::Contrast(Amount::To(-30.0)),
            Is::Colorful(Amount::To(100.0)),
            Is::Tone(Amount::To(-5.0)),
        ],
    );
    let light = Light {
        brightness: 0.2,
        contrast: -0.3,
        colorful: 1.0,
        tone: -0.05,
    };
    assert_eq!(whole.light, Some(light));

    let whole = with(
        Effect::Filter,
        &[
            Is::Filter(FilterKind::Pencil),
            Is::Strength(Amount::To(60.0)),
        ],
    );
    let filter = whole.filter.unwrap();
    assert_eq!((filter.kind, filter.strength), (FilterKind::Pencil, 0.6));

    let whole = with(
        Effect::ReplaceColor,
        &[
            Is::From(Color::RED),
            Is::Color(Color::GREEN),
            Is::Alike(Amount::To(30.0)),
        ],
    );
    let replaced = whole.replaced.unwrap();
    assert_eq!((replaced.from, replaced.to), (Color::RED, Color::GREEN));
    assert_eq!((replaced.alike, replaced.only_in), (0.3, Some(PLACE)));

    let whole = with(
        Effect::Spotlight,
        &[
            Is::Round(false),
            Is::Dark(Amount::To(80.0)),
            Is::Bigger(Amount::To(1.5)),
        ],
    );
    let spotlight = Spotlight {
        area: PLACE,
        round: false,
        dark: 0.8,
        bigger: 1.5,
    };
    assert_eq!(whole.spotlight, Some(spotlight));

    let whole = with(
        Effect::Background,
        &[
            Is::Color(Color::BLUE),
            Is::Room(Amount::To(40.0)),
            Is::Corners(Amount::To(0.0)),
        ],
    );
    let background = Background {
        color: Color::BLUE,
        room: 40.0,
        corners: 0.0,
    };
    assert_eq!(whole.background, Some(background));
}

#[test]
fn a_change_keeps_what_was_not_said() {
    let mut whole = with(
        Effect::Border,
        &[
            EffectSetting::Color(Color::RED),
            EffectSetting::Width(Amount::To(9.0)),
        ],
    );
    whole.set(
        Effect::Border,
        &[EffectSetting::Width(Amount::Steps(1.0))],
        None,
    );
    let border = whole.border.unwrap();
    assert_eq!(border.color, Color::RED);
    assert!(border.width > 9.0);
}

#[test]
fn a_little_is_half_a_step_and_less_goes_back() {
    let bright = |steps: f32| {
        let settings = [EffectSetting::Brightness(Amount::Steps(steps))];
        with(Effect::LightAndColor, &settings)
            .light
            .unwrap()
            .brightness
    };
    assert!(bright(0.5) > 0.0);
    assert!((bright(1.0) - 2.0 * bright(0.5)).abs() < 1e-6);
    assert!((bright(-1.0) + bright(1.0)).abs() < 1e-6);

    let mut whole = with(Effect::Shadow, &[]);
    let before = whole.shadow;
    for steps in [1.0, -1.0] {
        whole.set(
            Effect::Shadow,
            &[
                EffectSetting::Soft(Amount::Steps(steps)),
                EffectSetting::Dark(Amount::Steps(steps)),
            ],
            None,
        );
    }
    let (before, after) = (before.unwrap(), whole.shadow.unwrap());
    assert!((before.soft - after.soft).abs() < 1e-4);
    assert!((before.dark - after.dark).abs() < 1e-4);
}

/// Every setting that takes an amount.
fn amounts(amount: Amount) -> Vec<EffectSetting> {
    use EffectSetting as Is;
    vec![
        Is::Width(amount),
        Is::Soft(amount),
        Is::Distance(amount),
        Is::Dark(amount),
        Is::Size(amount),
        Is::Much(amount),
        Is::Brightness(amount),
        Is::Contrast(amount),
        Is::Colorful(amount),
        Is::Tone(amount),
        Is::Strength(amount),
        Is::Alike(amount),
        Is::Bigger(amount),
        Is::SeeThrough(amount),
        Is::Room(amount),
        Is::Corners(amount),
    ]
}

/// Every number in it, to look for one that makes no sense.
fn numbers(whole: &Whole) -> Vec<f32> {
    let said = format!("{whole:?}");
    assert!(!said.contains("NaN") && !said.contains("inf"), "{said}");
    let words = said.split(|sign: char| !(sign.is_ascii_digit() || "-.e".contains(sign)));
    words.filter_map(|word| word.parse().ok()).collect()
}

#[test]
fn no_amount_leads_to_nonsense() {
    let odd = [
        f32::NAN,
        f32::INFINITY,
        -f32::INFINITY,
        1e30,
        -1e30,
        0.0,
        -5.0,
        1e-30,
    ];
    for effect in Effect::ALL {
        for value in odd {
            for amount in [Amount::To(value), Amount::Steps(value)] {
                let mut whole = with(effect, &amounts(amount));
                whole.set(effect, &amounts(amount), None);
                assert_eq!(count(&whole), 1);
                let all = numbers(&whole);
                assert!(
                    all.iter().all(|number| (-1.0..=500.0).contains(number)),
                    "{effect:?} {amount:?}: {whole:?}"
                );
            }
        }
    }
}

#[test]
fn a_number_that_is_none_changes_nothing() {
    for effect in Effect::ALL {
        let before = with(effect, &[]);
        for amount in [Amount::To(f32::NAN), Amount::Steps(f32::NAN)] {
            assert_eq!(with(effect, &amounts(amount)), before, "{effect:?}");
        }
    }
}

#[test]
fn a_setting_that_belongs_to_another_effect_is_passed_over() {
    let before = with(Effect::Slant, &[]);
    let after = with(
        Effect::Slant,
        &[
            EffectSetting::Color(Color::RED),
            EffectSetting::Words("no".into()),
            EffectSetting::Round(true),
            EffectSetting::At(At::Everything),
        ],
    );
    assert_eq!(before, after);
}

#[test]
fn a_spotlight_keeps_its_place_until_there_is_another_one() {
    let mut whole = Whole::default();
    whole.set(Effect::Spotlight, &[], Some(PLACE));
    whole.set(Effect::Spotlight, &[EffectSetting::Round(false)], None);
    for odd in [
        area(5.0, 5.0, 0.0, 10.0),
        area(f32::NAN, 5.0, 10.0, 10.0),
        area(5.0, 5.0, f32::INFINITY, 10.0),
    ] {
        whole.set(Effect::Spotlight, &[], Some(odd));
        assert_eq!(whole.spotlight.unwrap().area, PLACE, "{odd:?}");
    }
    let other = area(0.0, 0.0, 10.0, 10.0);
    whole.set(Effect::Spotlight, &[], Some(other));
    let now = whole.spotlight.unwrap();
    assert_eq!((now.area, now.round), (other, false));
}

#[test]
fn a_spotlight_without_a_place_shines_on_the_middle() {
    let ground = plain(200, 100, Color::WHITE);
    let mut sheet = crate::testing::sheet(ground, 1.0, Whole::default());
    sheet.whole.set(Effect::Spotlight, &[], None);
    let drawn = crate::Painter::new(crate::Letters::new()).draw(&sheet, 1.0);
    let bright = |x, y| crate::testing::at(&drawn, x, y)[0];
    assert_eq!(bright(100, 50), 255);
    assert!(bright(2, 2) < 150);
}

#[test]
fn a_color_is_replaced_in_a_part_and_then_everywhere() {
    let mut whole = with(Effect::ReplaceColor, &[]);
    whole.set(Effect::ReplaceColor, &[], None);
    assert_eq!(whole.replaced.unwrap().only_in, Some(PLACE));
    whole.set(
        Effect::ReplaceColor,
        &[EffectSetting::At(At::Everything)],
        None,
    );
    assert_eq!(whole.replaced.unwrap().only_in, None);
}

#[test]
fn a_watermark_is_words_or_a_picture() {
    let stamp = SharedPicture(Arc::new(plain(4, 4, Color::RED)));
    let words = Watermark::default().with(&EffectSetting::Words("Draft".into()));
    assert_eq!(words.words, "Draft");
    let picture = words.with_picture(stamp.clone());
    assert_eq!(picture.picture, Some(stamp));
    assert!(
        picture.size >= 40.0,
        "a picture as small as letters says nothing"
    );
    let words = picture.with(&EffectSetting::Words("Final".into()));
    assert_eq!((words.picture, words.words.as_str()), (None, "Final"));
}

#[test]
fn every_effect_can_be_seen_as_soon_as_it_is_on() {
    for effect in Effect::ALL {
        // These wait for what only the person can say.
        if matches!(effect, Effect::LightAndColor | Effect::Watermark) {
            continue;
        }
        let ground =
            crate::testing::picture(
                160,
                120,
                |x, _| {
                    if x < 80 { Color::WHITE } else { Color::GREEN }
                },
            );
        let mut sheet = crate::testing::sheet(ground.clone(), 1.0, Whole::default());
        sheet
            .whole
            .set(effect, &[], Some(area(20.0, 20.0, 40.0, 30.0)));
        let drawn = crate::Painter::new(crate::Letters::new()).draw(&sheet, 1.0);
        assert_ne!(drawn.data(), ground.data(), "{effect:?}");
    }
}
