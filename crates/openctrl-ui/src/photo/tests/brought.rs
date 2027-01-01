//! Pictures that the app brings into the window.

use super::*;
use crate::photo::host::Another;
use openctrl_core::editor::{Area, At, Effect, Setting, Symbol};
use openctrl_picture::Pixmap;

fn add(number: Option<usize>) -> Order {
    Order::AddPicture(number)
}

/// The app answers the first who waits.
fn brings(desk: &Desk, answer: Result<(Pixmap, f32), String>, cx: &mut TestAppContext) {
    let waits = desk.host.brought.borrow_mut().remove(0);
    assert!(waits.send(answer).is_ok());
    cx.run_until_parked();
}

fn size(desk: &Desk, cx: &mut TestAppContext) -> (u32, u32) {
    let ground = desk.sheet(cx).ground;
    (ground.width(), ground.height())
}

#[gpui::test]
fn another_picture_comes_beside_this_one_and_the_rest_waits(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let border = Order::Effect(Effect::Border, Vec::new());
    let done = desk.hear(vec![add(Some(3)), border], cx);
    assert!(matches!(done, Done::Changed(_)));
    assert_eq!(*desk.host.wanted.borrow(), [Another::Number(3)]);
    assert!(desk.sheet(cx).whole.border.is_none(), "it still waits");
    let red = one_color(300, 520, [255, 0, 0, 255]);
    brings(&desk, Ok((red, 1.0)), cx);
    let (width, height) = size(&desk, cx);
    assert!(width >= 1080 && height >= 520, "{width} x {height}");
    assert!(desk.sheet(cx).whole.border.is_some());
    desk.click("Undo", cx);
    assert_eq!(size(&desk, cx), (780, 520));
    assert!(desk.sheet(cx).whole.border.is_none(), "one sentence");
}

#[gpui::test]
fn a_picture_that_does_not_come_is_told(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.hear(
        vec![add(None), Order::Effect(Effect::Border, Vec::new())],
        cx,
    );
    assert_eq!(*desk.host.wanted.borrow(), [Another::Last]);
    let why = "There is no other picture yet. Take one, then say it again.";
    brings(&desk, Err(why.into()), cx);
    assert_eq!(*desk.host.told.borrow(), [why]);
    assert!(
        desk.sheet(cx).whole.border.is_none(),
        "it was about that one"
    );
    // The person closed the window for files. That needs no words.
    desk.click("The whole picture", cx);
    // High enough for all rows, so nobody has to scroll.
    desk.view(cx)
        .simulate_resize(gpui::size(px(1440.0), px(2000.0)));
    desk.click("Several pictures in one", cx);
    desk.click("One from a file", cx);
    assert_eq!(desk.host.wanted.borrow()[1], Another::File);
    drop(desk.host.brought.borrow_mut().remove(0));
    cx.run_until_parked();
    assert_eq!(desk.host.told.borrow().len(), 1);
}

#[gpui::test]
fn a_picture_for_another_sheet_comes_too_late(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.hear(vec![add(None)], cx);
    desk.window
        .update(cx, |editor, window, cx| {
            editor.show(sheet(300, 200), window, cx)
        })
        .unwrap();
    cx.run_until_parked();
    let waits = desk.host.brought.borrow_mut().remove(0);
    let _ = waits.send(Ok((one_color(50, 50, [255, 0, 0, 255]), 1.0)));
    cx.run_until_parked();
    assert_eq!(size(&desk, cx), (300, 200));
}

#[gpui::test]
fn a_picture_of_the_person_is_drawn_as_a_symbol_and_as_a_watermark(cx: &mut TestAppContext) {
    let host = FakeHost::default();
    host.own.borrow_mut().push("Our sign".into());
    let desk = Desk::with(sheet(780, 520), host, cx);
    let at = At::Area(Area {
        x: 100.0,
        y: 100.0,
        width: 90.0,
        height: 60.0,
    });
    let own = Setting::Symbol(Symbol::Own("Our sign".into()));
    let order = Order::Put {
        tool: Tool::Symbol,
        settings: vec![own],
        at,
    };
    desk.hear(vec![order], cx);
    let red = |cx: &mut TestAppContext| {
        desk.read(cx, |editor| editor.screen.clone())
            .read_with(cx, |screen, _| {
                let picture = screen.shown().unwrap().picture.clone();
                let bytes = picture.as_bytes(0).unwrap();
                // Blue comes first on the screen.
                let pixels = bytes.as_chunks::<4>().0.iter();
                pixels.filter(|it| **it == [0, 0, 255, 255]).count()
            })
    };
    let symbol = red(cx);
    assert!(symbol > 500, "{symbol}");
    use openctrl_core::editor::EffectSetting;
    let picture = EffectSetting::Picture("our sign".into());
    let done = desk.hear(vec![Order::Effect(Effect::Watermark, vec![picture])], cx);
    assert!(matches!(done, Done::Changed(_)), "{done:?}");
}
