//! Pictures that the app brings into the window.

use super::*;
use crate::photo::host::{Another, Host};
use openctrl_core::editor::{Area, At, Behind, Effect, Form, Setting, Shift, Symbol, Tool, Which};
use openctrl_picture::{Neighbor, Pixmap};
use std::sync::Arc;

fn add(number: Option<usize>) -> Order {
    Order::AddPicture(number)
}

/// The app answers the first who waits.
fn brings(desk: &Desk, answer: Result<(Pixmap, f32), String>, cx: &mut TestAppContext) {
    let waits = desk.host.brought.borrow_mut().remove(0);
    assert!(waits.send(answer.map(neighbor)).is_ok());
    cx.run_until_parked();
}

/// Without a word in it.
fn neighbor((picture, scale): (Pixmap, f32)) -> Neighbor {
    Neighbor {
        picture: Arc::new(picture),
        scale,
        things: Some(Arc::new([])),
    }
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
    assert_eq!(done, [Done::AddPicture(Some(3))]);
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
fn the_app_hears_what_came_of_the_rest(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let red = || Ok((one_color(50, 40, [255, 0, 0, 255]), 1.0));
    let went_on = |desk: &Desk| {
        let mut all = desk.host.went_on.take();
        assert_eq!(all.len(), 1, "one answer for each picture");
        all.remove(0)
    };
    let orders = vec![add(Some(3)), Order::Repeat(Which::Chosen)];
    desk.hear(orders.clone(), cx);
    desk.orders();
    brings(&desk, red(), cx);
    assert_eq!(
        went_on(&desk).len(),
        2,
        "the picture, and what was said after it"
    );
    assert_eq!(desk.orders(), [Order::Repeat(Which::Chosen)]);
    // There is none with this number.
    desk.hear(orders.clone(), cx);
    desk.orders();
    brings(&desk, Err("There is none.".into()), cx);
    assert_eq!(went_on(&desk), [Done::Not("There is none.".into())]);
    assert_eq!(desk.orders(), []);
    // The next sentence may be about the picture, so it waits as well. It takes the place of the rest.
    let marks = desk.sheet(cx).marks.len();
    desk.hear(orders, cx);
    assert!(desk.hear(vec![Order::Undo(1)], cx).is_empty(), "it waits");
    desk.orders();
    brings(&desk, red(), cx);
    assert_eq!(desk.orders(), [Order::Undo(1)]);
    assert_eq!(desk.sheet(cx).marks.len(), marks, "only the new one went");
}

/// The mouse does not wait, and what it did is a step of its own.
#[gpui::test]
fn whoever_draws_in_the_meantime_takes_back_one_thing_after_the_other(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Shape, cx);
    desk.hear(vec![add(None), Order::Repeat(Which::Chosen)], cx);
    desk.drag((100.0, 100.0), (200.0, 160.0), cx);
    assert_eq!(desk.sheet(cx).marks.len(), 1);
    brings(&desk, Ok((one_color(300, 520, [255, 0, 0, 255]), 1.0)), cx);
    assert_eq!(
        desk.sheet(cx).marks.len(),
        2,
        "nothing is repeated any more"
    );
    desk.click("Undo", cx);
    assert_eq!(desk.sheet(cx).marks.len(), 1);
    desk.click("Undo", cx);
    assert!(desk.sheet(cx).marks.is_empty());
}

/// Looking for a file can take minutes.
#[gpui::test]
fn nothing_waits_for_somebody_who_chooses_a_file(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.window
        .update(cx, |editor, window, cx| {
            editor.press(crate::photo::rows::Press::AddFile, window, cx);
        })
        .unwrap();
    assert_eq!(*desk.host.wanted.borrow(), [Another::File]);
    desk.take(Tool::Shape, cx);
    desk.drag((100.0, 100.0), (200.0, 160.0), cx);
    assert!(!desk.read(cx, PhotoWindow::waits_for_a_picture));
    assert_eq!(desk.hear(vec![Order::Repeat(Which::Chosen)], cx).len(), 1);
    assert_eq!(desk.sheet(cx).marks.len(), 2);
    brings(&desk, Ok((one_color(300, 520, [255, 0, 0, 255]), 1.0)), cx);
    assert_eq!(desk.sheet(cx).marks.len(), 3);
}

/// It has nothing to do with what was said in the meantime.
#[gpui::test]
fn whoever_chooses_no_file_loses_nothing(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    for answer in [None, Some(Err("This is no picture.".to_owned()))] {
        desk.window
            .update(cx, |editor, window, cx| {
                editor.press(crate::photo::rows::Press::AddFile, window, cx);
            })
            .unwrap();
        let border = Order::Effect(Effect::Border, Vec::new());
        desk.hear(vec![add(Some(3)), border], cx);
        let file = desk.host.brought.borrow_mut().remove(0);
        if let Some(answer) = answer {
            assert!(file.send(answer.map(neighbor)).is_ok());
        }
        cx.run_until_parked();
        brings(&desk, Ok((one_color(300, 520, [255, 0, 0, 255]), 1.0)), cx);
        assert!(desk.sheet(cx).whole.border.is_some(), "it still happens");
        desk.click("Undo", cx);
        assert_eq!(size(&desk, cx), (780, 520), "and is one sentence");
    }
    assert_eq!(*desk.host.told.borrow(), ["This is no picture."]);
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
            editor.show(sheet(300, 200).into(), desk.host.clone(), window, cx)
        })
        .unwrap();
    cx.run_until_parked();
    let waits = desk.host.brought.borrow_mut().remove(0);
    let _ = waits.send(Ok(neighbor((one_color(50, 50, [255, 0, 0, 255]), 1.0))));
    cx.run_until_parked();
    assert_eq!(size(&desk, cx), (300, 200));
}

#[gpui::test]
fn a_picture_of_the_person_is_drawn_as_a_symbol_and_as_a_watermark(cx: &mut TestAppContext) {
    let host = FakeHost::default();
    host.add_own_picture();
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
    assert!(matches!(done[..], [Done::Changed(_)]), "{done:?}");
}

/// The list calls an arrow after what stands on a part, as the editor does when the person speaks of it.
#[gpui::test]
fn an_arrow_on_a_part_has_the_name_of_what_it_points_to(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let book = || At::Named("Book".into());
    let orders = vec![
        Order::Area(Form::Box, book()),
        Order::Lift(Behind::FilledIn),
        Order::Move(Which::Chosen, Shift::By(-200.0, -200.0)),
        Order::Put {
            tool: Tool::Arrow,
            settings: Vec::new(),
            at: book(),
        },
    ];
    let done = desk.hear(orders, cx);
    assert_eq!(done.len(), 4, "{done:?}");
    desk.click("2, Arrow to Book", cx);
}
