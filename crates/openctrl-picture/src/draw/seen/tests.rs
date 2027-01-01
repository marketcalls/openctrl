use super::*;
use crate::editor::Editor;
use crate::testing::{self, area};
use openctrl_core::editor::{
    Amount, At, Color, Cover, Effect, EffectSetting, Order, Setting, Tool,
};

/// Every kind of mark on a page with a pattern, so that each pixel that is at another place is noticed.
fn page(letters: &Letters) -> Sheet {
    let mut ground = Pixmap::new(400, 900).unwrap();
    for (at, pixel) in ground
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        let (x, y) = (at % 400, at / 400);
        let dark = if (x / 10 + y / 10) % 2 == 0 { 40 } else { 0 };
        *pixel = [200 - dark, (y / 5) as u8, 120 + (x / 5) as u8, 255];
    }
    let mut editor = Editor::new(
        testing::sheet(ground, 1.0, Whole::default()),
        letters.clone(),
    );
    let tools = [
        (Tool::Shape, Setting::Color(Color::RED)),
        (Tool::Text, Setting::Words("Our cabin".into())),
        (Tool::Bubble, Setting::Words("Free".into())),
        (Tool::Marker, Setting::Color(Color::YELLOW)),
        (Tool::Steps, Setting::Color(Color::BLUE)),
        (Tool::Magnify, Setting::Color(Color::GREEN)),
        (Tool::Hide, Setting::Cover(Cover::BlackOut)),
        (Tool::Hide, Setting::Cover(Cover::Squares)),
        (Tool::Arrow, Setting::Curved(true)),
    ];
    for (number, (tool, setting)) in tools.into_iter().enumerate() {
        let at = At::Area(area(60.0, 60.0 + number as f32 * 85.0, 120.0, 40.0));
        let order = Order::Put {
            tool,
            settings: vec![setting],
            at,
        };
        let done = editor.carry_out(&order);
        assert!(
            matches!(done, crate::Done::Changed(_)),
            "{tool:?}: {done:?}"
        );
    }
    editor.carry_out(&Order::Rotate(
        openctrl_core::editor::Which::Numbers(vec![1]),
        20.0,
    ));
    editor.carry_out(&Order::Effect(
        Effect::LightAndColor,
        vec![EffectSetting::Contrast(Amount::To(20.0))],
    ));
    editor.sheet().clone()
}

#[test]
fn a_part_looks_as_it_does_in_the_whole_picture() {
    let letters = Letters::new();
    let sheet = page(&letters);
    let whole = Painter::new(letters.clone()).draw(&sheet, 1.0);
    let mut painter = Painter::new(letters.clone());
    for top in [0.0, 110.0, 333.0, 600.0, 760.0] {
        let seen = area(20.0, top, 300.0, 120.0);
        let part = Painter::needed_for(&sheet, &seen, &letters).unwrap();
        assert!(is_in(&part, &seen), "{part:?}");
        let drawn = painter.draw_part(&sheet, &part, 1.0).unwrap();
        let same = |x: u32, y: u32| {
            let here = drawn.pixel(x - part.x as u32, y - part.y as u32).unwrap();
            let there = whole.pixel(x, y).unwrap();
            let pairs = [
                (here.red(), there.red()),
                (here.green(), there.green()),
                (here.blue(), there.blue()),
            ];
            pairs.iter().all(|(one, other)| one.abs_diff(*other) <= 3)
        };
        let places = (top as u32..top as u32 + 120).flat_map(|y| (20..320).map(move |x| (x, y)));
        let other = places.filter(|(x, y)| !same(*x, *y)).count();
        assert!(other < 20, "{other} pixels are others at {top}");
    }
}

#[test]
fn an_effect_around_the_picture_needs_all_of_it() {
    let letters = Letters::new();
    let sheet = page(&letters);
    let mut editor = Editor::new(sheet, letters.clone());
    editor.carry_out(&Order::Effect(Effect::Border, Vec::new()));
    let seen = area(0.0, 0.0, 100.0, 100.0);
    assert_eq!(Painter::needed_for(editor.sheet(), &seen, &letters), None);
    editor.carry_out(&Order::TakeOff(Effect::Border));
    assert!(Painter::needed_for(editor.sheet(), &seen, &letters).is_some());
    let beside = area(900.0, 0.0, 100.0, 100.0);
    assert_eq!(Painter::needed_for(editor.sheet(), &beside, &letters), None);
}
