//! Very long and very small pictures, and what is drawn of them when somebody looks closely.

use super::*;
use crate::photo::draw::Drawing;
use crate::photo::view::Placed;
use gpui::Entity;
use openctrl_core::editor::{Amount, Area, At, Color, Cover, Effect, Setting, Tool, Which};
use openctrl_picture::Kind;

fn zoom(to: f32) -> Order {
    Order::Zoom(Some(Amount::To(to)))
}

fn placed(desk: &Desk, cx: &mut TestAppContext) -> Placed {
    desk.window
        .update(cx, |editor, window, _| editor.placed(window))
        .unwrap()
}

/// What is drawn last: its part of the picture, its zoom and its size in pixels. And whether the whole picture lies below it.
struct Seen {
    part: Option<Area>,
    zoom: f32,
    size: (i32, i32),
    above_the_whole: bool,
}

fn seen(desk: &Desk, cx: &mut TestAppContext) -> Seen {
    let screen: Entity<Drawing> = desk.read(cx, |editor| editor.screen.clone());
    screen.read_with(cx, |screen, _| {
        let shown = screen.shown().unwrap();
        let size = shown.picture.size(0);
        Seen {
            part: shown.part,
            zoom: shown.zoom(),
            size: (size.width.0, size.height.0),
            above_the_whole: screen.layers().count() == 2,
        }
    })
}

/// The color that is drawn at a pixel of the sheet, as red, green and blue.
fn color_at(desk: &Desk, (x, y): (f32, f32), cx: &mut TestAppContext) -> [u8; 3] {
    let screen: Entity<Drawing> = desk.read(cx, |editor| editor.screen.clone());
    screen.read_with(cx, |screen, _| {
        let shown = screen.shown().unwrap();
        let corner = shown.part.unwrap_or_default();
        let pixel = |at: f32, corner: f32| ((at - corner) * shown.zoom()) as usize;
        let width = shown.picture.size(0).width.0 as usize;
        let at = (pixel(y, corner.y) * width + pixel(x, corner.x)) * 4;
        let bytes = shown.picture.as_bytes(0).unwrap();
        [bytes[at + 2], bytes[at + 1], bytes[at]]
    })
}

fn holds(part: &Area, seen: &Area) -> bool {
    part.with(seen) == *part
}

#[gpui::test]
fn a_long_page_is_sharp_where_somebody_looks(cx: &mut TestAppContext) {
    let desk = Desk::with(sheet(1600, 30_000), FakeHost::default(), cx);
    let whole = seen(&desk, cx);
    assert_eq!((whole.part, whole.above_the_whole), (None, false));
    for scale in [1.0, 1.25, 1.5, 2.0] {
        desk.view(cx).simulate_scale_factor_change(scale);
        desk.hear(vec![Order::Zoom(None), zoom(1.0)], cx);
        let (now, placed) = (seen(&desk, cx), placed(&desk, cx));
        let part = now.part.expect("only a part of it");
        assert_eq!(now.zoom, placed.zoom, "a pixel for a pixel at {scale}");
        let pixels = (part.width * now.zoom, part.height * now.zoom);
        assert!((now.size.0 as f32 - pixels.0).abs() <= 1.0);
        assert!((now.size.1 as f32 - pixels.1).abs() <= 1.0);
        let in_view = placed.seen().shared_with(&placed_sheet()).unwrap();
        assert!(holds(&part, &in_view), "{part:?} {in_view:?}");
        let pixels_of_a_part = now.size.0 * now.size.1;
        assert!(pixels_of_a_part < 24_000_000, "{:?}", now.size);
        assert!(now.above_the_whole);
    }
}

fn placed_sheet() -> Area {
    Area {
        x: 0.0,
        y: 0.0,
        width: 1600.0,
        height: 30_000.0,
    }
}

#[gpui::test]
fn a_mark_is_drawn_and_moved_in_the_middle_of_a_long_page(cx: &mut TestAppContext) {
    let desk = Desk::with(sheet(1600, 30_000), FakeHost::default(), cx);
    desk.hear(vec![zoom(1.0)], cx);
    let set = vec![Setting::Inside(Some(Color(200, 20, 30)))];
    desk.take(Tool::Shape, cx);
    desk.hear(
        vec![Order::Set {
            which: Which::Chosen,
            settings: set,
        }],
        cx,
    );
    let (x, y) = {
        let middle = placed(&desk, cx).seen().center();
        (middle.x.round(), middle.y.round())
    };
    assert!(y > 10_000.0, "in the middle of the page, not at {y}");
    desk.drag((x - 200.0, y - 200.0), (x - 100.0, y - 120.0), cx);
    assert_eq!(color_at(&desk, (x - 150.0, y - 160.0), cx), [200, 20, 30]);
    desk.drag((x - 130.0, y - 180.0), (x + 70.0, y + 20.0), cx);
    assert_eq!(color_at(&desk, (x + 50.0, y + 40.0), cx), [200, 20, 30]);
    assert_ne!(color_at(&desk, (x - 150.0, y - 160.0), cx), [200, 20, 30]);
    let Kind::Shape(area) = desk.sheet(cx).marks[0].kind else {
        panic!("no shape");
    };
    assert!(
        (area.x - x).abs() < 2.0 && (area.y - y).abs() < 2.0,
        "{area:?}"
    );
}

#[gpui::test]
fn what_comes_into_view_is_drawn_and_small_steps_draw_nothing(cx: &mut TestAppContext) {
    let desk = Desk::with(sheet(1600, 30_000), FakeHost::default(), cx);
    desk.hear(vec![zoom(1.0)], cx);
    let first = seen(&desk, cx).part.unwrap();
    let push = |by: f32, cx: &mut TestAppContext| {
        desk.window
            .update(cx, |editor, window, cx| {
                let (placed, room) = (editor.placed(window), editor.room(window));
                editor.view.move_by((0.0, by), &placed, &room);
                cx.notify();
            })
            .unwrap();
        desk.view(cx).run_until_parked();
    };
    push(-20.0, cx);
    assert_eq!(seen(&desk, cx).part, Some(first));
    push(-700.0, cx);
    let part = seen(&desk, cx).part.unwrap();
    let in_view = placed(&desk, cx)
        .seen()
        .shared_with(&placed_sheet())
        .unwrap();
    assert!(part != first && holds(&part, &in_view));
    // All of it again, and nothing lies below it any more.
    desk.hear(vec![Order::Zoom(None)], cx);
    let now = seen(&desk, cx);
    assert_eq!((now.part, now.above_the_whole), (None, false));
}

#[gpui::test]
fn the_picture_from_before_something_was_hidden_is_not_left_below(cx: &mut TestAppContext) {
    let desk = Desk::with(sheet(1600, 30_000), FakeHost::default(), cx);
    desk.hear(vec![zoom(1.0)], cx);
    assert!(seen(&desk, cx).above_the_whole);
    let at = placed(&desk, cx).seen().center();
    let area = Area {
        x: at.x,
        y: at.y,
        width: 200.0,
        height: 80.0,
    };
    let hide = Order::Put {
        tool: Tool::Hide,
        settings: vec![Setting::Cover(Cover::BlackOut)],
        at: At::Area(area),
    };
    desk.hear(vec![hide], cx);
    assert!(!seen(&desk, cx).above_the_whole);
    let place = (at.x + 100.0, at.y + 40.0);
    let Color(red, green, blue) = Color::INK;
    assert_eq!(color_at(&desk, place, cx), [red, green, blue]);
}

#[gpui::test]
fn with_a_border_the_whole_picture_is_drawn(cx: &mut TestAppContext) {
    let desk = Desk::with(sheet(1600, 30_000), FakeHost::default(), cx);
    desk.hear(vec![Order::Effect(Effect::Border, vec![]), zoom(1.0)], cx);
    let now = seen(&desk, cx);
    assert_eq!(now.part, None);
    assert!(now.zoom < 1.0 && now.size.1 <= 16_384, "{:?}", now.size);
}

#[gpui::test]
fn a_very_small_picture_can_be_worked_on(cx: &mut TestAppContext) {
    let desk = Desk::with(sheet(200, 40), FakeHost::default(), cx);
    desk.hear(vec![zoom(4.0)], cx);
    for tool in Tool::ALL.into_iter().filter(|tool| tool.leaves_a_mark()) {
        let _ = desk.hear(
            vec![Order::Put {
                tool,
                settings: vec![],
                at: At::Free,
            }],
            cx,
        );
    }
    assert!(
        desk.sheet(cx).marks.len() >= 8,
        "{}",
        desk.sheet(cx).marks.len()
    );
    desk.take(Tool::Shape, cx);
    let count = desk.sheet(cx).marks.len();
    desk.drag((20.0, 5.0), (60.0, 30.0), cx);
    let sheet = desk.sheet(cx);
    assert_eq!(sheet.marks.len(), count + 1);
    let Kind::Shape(area) = sheet.marks[count].kind else {
        panic!("no shape");
    };
    assert!((area.width - 40.0).abs() < 2.0, "{area:?}");
}
