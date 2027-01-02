//! The mouse and the keyboard on the picture.

use super::*;
use crate::photo::draw::Drawing;
use crate::photo::rows::AreaWay;
use gpui::{Entity, PinchEvent, ScrollDelta, ScrollEvent, TouchPhase};
use openctrl_core::editor::{
    Across, Amount, Area, At, Color, Crop, Form, Setting, Shift, Use, Which,
};
use openctrl_picture::{Kind, MarkId, Style};

fn shape(id: u32, x: f32, y: f32) -> std::sync::Arc<openctrl_picture::Mark> {
    std::sync::Arc::new(openctrl_picture::Mark {
        id: MarkId(id),
        kind: Kind::Shape(Area {
            x,
            y,
            width: 60.0,
            height: 40.0,
        }),
        style: Style::of(Tool::Shape),
        turned: 0.0,
        group: None,
        fixed: false,
    })
}

fn with_shapes(cx: &mut TestAppContext) -> Desk {
    let mut sheet = sheet(780, 520);
    sheet.marks = vec![shape(1, 50.0, 50.0), shape(2, 250.0, 150.0)];
    Desk::with(sheet, FakeHost::default(), cx)
}

#[gpui::test]
fn the_picture_lies_where_the_design_has_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    // 998 wide instead of 1000, because the design counts the line around the window.
    let corner = desk.at(0.0, 0.0, cx);
    assert_eq!((corner.x, corner.y), (px(258.0), px(92.0)));
}

#[gpui::test]
fn an_arrow_is_drawn_from_one_pixel_to_another(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Arrow, cx);
    desk.drag((100.0, 100.0), (400.0, 300.0), cx);
    let sheet = desk.sheet(cx);
    let Kind::Arrow { from, to, .. } = sheet.marks[0].kind else {
        panic!("no arrow");
    };
    assert_eq!((from.x, from.y), (100.0, 100.0));
    assert_eq!((to.x, to.y), (400.0, 300.0));
    assert!(desk.shows("1, Arrow", cx));
}

#[gpui::test]
fn the_same_place_is_the_same_pixel_on_every_display(cx: &mut TestAppContext) {
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let desk = Desk::new(cx);
        desk.view(cx).simulate_scale_factor_change(scale);
        desk.view(cx).run_until_parked();
        desk.take(Tool::Arrow, cx);
        desk.hear(vec![Order::Zoom(Some(Amount::Steps(2.0)))], cx);
        desk.drag((200.0, 100.0), (500.0, 250.0), cx);
        let sheet = desk.sheet(cx);
        let Kind::Arrow { from, to, .. } = sheet.marks[0].kind else {
            panic!("no arrow");
        };
        let near = |one: f32, other: f32| (one - other).abs() < 0.6;
        assert!(
            near(from.x, 200.0) && near(from.y, 100.0),
            "{scale}: {from:?}"
        );
        assert!(near(to.x, 500.0) && near(to.y, 250.0), "{scale}: {to:?}");
    }
}

#[gpui::test]
fn the_frame_follows_the_mouse_before_the_picture_is_drawn(cx: &mut TestAppContext) {
    let desk = with_shapes(cx);
    desk.down((80.0, 70.0), cx);
    desk.pull((180.0, 120.0), cx);
    let frame = desk.read(cx, |editor| editor.work.frames()[0].area);
    assert_eq!((frame.x, frame.y), (150.0, 100.0));
    desk.up((180.0, 120.0), cx);
    assert!(
        desk.orders().is_empty(),
        "the mouse goes to the editor itself"
    );
}

#[gpui::test]
fn letting_go_outside_of_the_window_ends_it(cx: &mut TestAppContext) {
    let desk = with_shapes(cx);
    desk.down((80.0, 70.0), cx);
    desk.pull((90.0, 70.0), cx);
    let at = desk.at(300.0, 300.0, cx);
    desk.view(cx)
        .simulate_mouse_move(at, None, Modifiers::default());
    let frame = desk.read(cx, |editor| editor.work.frames()[0].area);
    assert_eq!(frame.x, 60.0, "only as far as the button was down");
    assert!(desk.read(cx, |editor| matches!(
        editor.mouse,
        crate::photo::mouse::Mouse::Free
    )));
}

#[gpui::test]
fn a_press_beside_the_picture_moves_it_on_the_desk(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.drag((-60.0, 200.0), (-20.0, 230.0), cx);
    let corner = desk.at(0.0, 0.0, cx);
    assert!(corner.x > px(258.0) && corner.y > px(92.0));
    assert!(desk.orders().is_empty());
}

#[gpui::test]
fn the_wheel_zooms_around_the_mouse(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let at = desk.at(600.0, 400.0, cx);
    let zoom = |desk: &Desk, cx: &mut TestAppContext| {
        desk.window
            .update(cx, |editor, window, _| editor.placed(window).zoom)
            .unwrap()
    };
    desk.view(cx).simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(point(0.0, 3.0)),
        ..Default::default()
    });
    assert!(zoom(&desk, cx) > 1.2);
    let now = desk.at(600.0, 400.0, cx);
    assert!((now.x - at.x).abs() < px(1.5) && (now.y - at.y).abs() < px(1.5));
    desk.view(cx).simulate_event(PinchEvent {
        position: at,
        delta: 0.5,
        phase: TouchPhase::Moved,
        ..Default::default()
    });
    assert!(zoom(&desk, cx) > 1.8);
    desk.click("Show all of it", cx);
    assert_eq!(zoom(&desk, cx), 1.0);
    desk.click("Zoom in", cx);
    assert_eq!(zoom(&desk, cx), 1.25);
    desk.click("Zoom out", cx);
    assert_eq!(zoom(&desk, cx), 1.0);
}

#[gpui::test]
fn two_fingers_move_the_picture(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let at = desk.at(300.0, 300.0, cx);
    desk.view(cx).simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(-30.0), px(12.0))),
        ..Default::default()
    });
    let now = desk.at(300.0, 300.0, cx);
    assert_eq!((now.x - at.x, now.y - at.y), (px(-30.0), px(12.0)));
}

#[gpui::test]
fn a_click_on_something_in_the_picture_chooses_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click_at((650.0, 410.0), cx);
    let book = desk.sheet(cx).things[1].area;
    assert_eq!(
        desk.orders(),
        [Order::Area(Form::Box, At::Area(book))],
        "the button below the mouse"
    );
    // Without the switch a click only lets go.
    desk.click("Find things in the picture by itself", cx);
    desk.click_at((650.0, 410.0), cx);
    assert_eq!(desk.orders(), []);
}

#[gpui::test]
fn crop_keeps_what_was_marked(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Crop, cx);
    desk.drag((700.0, 400.0), (100.0, 50.0), cx);
    let area = |x, y, width, height| Area {
        x,
        y,
        width,
        height,
    };
    let crop = |area| Order::Crop(Crop::To(At::Area(area)));
    assert_eq!(desk.orders(), [crop(area(100.0, 50.0, 600.0, 350.0))]);
    // What lies outside of the picture does not count, and a click is no part.
    desk.drag((-40.0, -30.0), (200.0, 100.0), cx);
    assert_eq!(desk.orders(), [crop(area(0.0, 0.0, 200.0, 100.0))]);
    desk.click_at((300.0, 300.0), cx);
    assert!(desk.orders().is_empty());
}

#[gpui::test]
fn a_form_is_kept_while_cropping(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Crop, cx);
    desk.click("Shape: 1:1", cx);
    assert_eq!(
        desk.orders(),
        [Order::Crop(Crop::Ratio(openctrl_core::editor::Ratio(1, 1)))]
    );
    desk.drag((100.0, 100.0), (300.0, 150.0), cx);
    let [Order::Crop(Crop::To(At::Area(area)))] = desk.orders()[..] else {
        panic!("no crop");
    };
    assert_eq!((area.width, area.height), (200.0, 200.0));
}

#[gpui::test]
fn a_strip_goes_over_the_whole_picture(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::CutOut, cx);
    desk.drag((300.0, 100.0), (320.0, 180.0), cx);
    let [
        Order::CutOut {
            at: At::Area(at),
            across,
            gap,
            ..
        },
    ] = desk.orders()[..]
    else {
        panic!("no strip");
    };
    assert_eq!((at.x, at.width, at.y, at.height), (0.0, 780.0, 100.0, 80.0));
    assert_eq!((across, gap), (Across::LeftToRight, 8.0));
    desk.click("Direction: Down", cx);
    desk.drag((300.0, 100.0), (420.0, 180.0), cx);
    let [
        Order::CutOut {
            at: At::Area(at), ..
        },
    ] = desk.orders()[..]
    else {
        panic!("no strip");
    };
    assert_eq!(
        (at.x, at.width, at.y, at.height),
        (300.0, 120.0, 0.0, 448.0),
        "the first strip is gone already"
    );
}

#[gpui::test]
fn a_part_can_have_corners_or_be_drawn_by_hand(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Area, cx);
    desk.click("Corners", cx);
    assert_eq!(desk.ways(cx).area, AreaWay::Corners);
    for corner in [(100.0, 100.0), (300.0, 100.0), (200.0, 300.0)] {
        desk.click_at(corner, cx);
    }
    assert!(desk.orders().is_empty(), "it is still open");
    desk.click_at((101.0, 101.0), cx);
    let [Order::Corners(corners)] = &desk.orders()[..] else {
        panic!("no part");
    };
    assert_eq!(corners.len(), 3);
    // Return closes it, too, and Escape forgets it.
    for corner in [(100.0, 100.0), (300.0, 100.0), (200.0, 300.0)] {
        desk.click_at(corner, cx);
    }
    desk.keys("enter", cx);
    assert!(matches!(desk.orders()[..], [Order::Corners(_)]));
    desk.click_at((100.0, 100.0), cx);
    desk.keys("escape", cx);
    desk.keys("enter", cx);
    assert!(desk.orders().is_empty());
    desk.click("Freehand", cx);
    desk.drag((100.0, 100.0), (300.0, 200.0), cx);
    assert!(matches!(desk.orders()[..], [Order::Corners(_)]));
}

#[gpui::test]
fn a_new_text_waits_for_its_words(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Text, cx);
    desk.click_at((200.0, 100.0), cx);
    assert!(desk.shows("words", cx));
    desk.write("Our cabin", cx);
    assert_eq!(desk.sheet(cx).marks[0].style.words, "Our cabin");
    assert!(desk.shows("1, Our cabin", cx), "the list knows its words");
    desk.keys("enter", cx);
    assert!(!desk.shows("words", cx));
    assert_eq!(desk.sheet(cx).marks[0].style.words, "Our cabin");
    // The text and all its letters are one step.
    desk.keys("escape", cx);
    desk.hear(vec![Order::Undo(1)], cx);
    assert!(desk.sheet(cx).marks.is_empty());
    desk.hear(vec![Order::Redo(1)], cx);
    assert_eq!(desk.sheet(cx).marks[0].style.words, "Our cabin");
}

#[gpui::test]
fn a_text_without_words_does_not_stay(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Text, cx);
    desk.click_at((200.0, 100.0), cx);
    desk.keys("escape", cx);
    assert!(desk.sheet(cx).marks.is_empty());
    assert!(!desk.read(cx, |editor| editor.work.can_undo()), "no trace");
    desk.take_for_good(Tool::Text, cx);
    desk.click_at((200.0, 100.0), cx);
    desk.write("a", cx);
    desk.keys("backspace", cx);
    desk.click_at((500.0, 300.0), cx); // a click elsewhere ends it, too
    assert_eq!(desk.sheet(cx).marks.len(), 1, "only the new one");
}

#[gpui::test]
fn typing_on_a_chosen_text_goes_on_with_its_words(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Text, cx);
    desk.click_at((200.0, 100.0), cx);
    desk.write("Our", cx);
    desk.keys("enter", cx);
    assert!(!desk.shows("words", cx));
    desk.keys("s", cx);
    assert!(desk.shows("words", cx));
    assert_eq!(desk.sheet(cx).marks[0].style.words, "Ours");
    desk.keys("enter", cx);
    desk.keys("enter", cx); // and Return opens it again
    assert!(desk.shows("words", cx));
}

#[gpui::test]
fn keys_do_what_buttons_do(cx: &mut TestAppContext) {
    let main = if crate::editors::MAC { "cmd" } else { "ctrl" };
    let desk = with_shapes(cx);
    desk.keys(&format!("{main}-a"), cx);
    desk.keys("delete", cx);
    desk.keys(&format!("{main}-z {main}-shift-z {main}-z"), cx);
    desk.keys(&format!("{main}-c {main}-s"), cx);
    assert_eq!(
        desk.orders(),
        [
            Order::Choose(Which::All),
            Order::Delete(Which::Chosen),
            Order::Undo(1),
            Order::Redo(1),
            Order::Undo(1),
        ]
    );
    let used: Vec<Use> = desk
        .host
        .used
        .borrow()
        .iter()
        .map(|used| used.0.clone())
        .collect();
    assert_eq!(used.len(), 2);
    assert!(used.contains(&Use::Copy) && used.contains(&Use::Save(None)));
    desk.keys(&format!("{main}-="), cx);
    desk.keys(&format!("{main}-w"), cx);
    assert!(
        desk.window.update(cx, |_, _, _| ()).is_err(),
        "it is closed"
    );
    assert_eq!(desk.host.closed.borrow().len(), 1);
}

#[gpui::test]
fn a_held_arrow_key_is_one_step_to_take_back(cx: &mut TestAppContext) {
    let desk = with_shapes(cx);
    desk.click_at((80.0, 70.0), cx);
    desk.keys("right right shift-down right", cx);
    let place = |desk: &Desk, cx: &mut TestAppContext| match desk.sheet(cx).marks[0].kind {
        Kind::Shape(area) => (area.x, area.y),
        _ => (0.0, 0.0),
    };
    assert_eq!(place(&desk, cx), (53.0, 60.0));
    desk.hear(vec![Order::Undo(1)], cx);
    assert_eq!(place(&desk, cx), (50.0, 50.0));
}

#[gpui::test]
fn without_anything_chosen_the_keys_move_and_delete_nothing(cx: &mut TestAppContext) {
    let desk = with_shapes(cx);
    desk.keys("right delete backspace up", cx);
    assert!(desk.orders().is_empty());
}

#[gpui::test]
fn delete_takes_a_chosen_part_out_of_the_picture(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click_at((650.0, 410.0), cx);
    desk.orders();
    desk.keys("delete", cx);
    assert!(matches!(desk.orders()[..], [Order::TakeOut(_)]));
}

#[gpui::test]
fn escape_goes_back_one_thing_after_the_other(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take_for_good(Tool::Shape, cx);
    desk.drag((50.0, 50.0), (110.0, 90.0), cx);
    desk.click("The whole picture", cx);
    desk.keys("escape", cx);
    assert!(!desk.ways(cx).whole && desk.orders().is_empty());
    desk.keys("escape", cx);
    desk.keys("escape", cx);
    desk.keys("escape", cx);
    assert_eq!(desk.orders(), [Order::LetGo, Order::Take(Tool::Move)]);
}

#[gpui::test]
fn several_marks_have_one_frame_and_a_bar_to_line_them_up(cx: &mut TestAppContext) {
    let desk = with_shapes(cx);
    assert!(!desk.shows("lining", cx));
    desk.hear(vec![Order::Choose(Which::All)], cx);
    desk.orders();
    for (button, order) in [
        (
            "Line up on the left",
            Order::LineUp(Which::Chosen, openctrl_core::editor::LineUp::Left),
        ),
        ("Group", Order::Group(Which::Chosen, true)),
        ("Fix it to the picture", Order::Fix(Which::Chosen, true)),
    ] {
        desk.click(button, cx);
        assert_eq!(desk.orders(), [order]);
    }
}

#[gpui::test]
fn several_marks_are_pulled_together_and_one_corner_stays(cx: &mut TestAppContext) {
    let desk = with_shapes(cx);
    desk.hear(vec![Order::Choose(Which::All)], cx);
    // At the corner on the bottom right, which is 8 away from the last mark.
    let pull = |to, cx: &mut TestAppContext| {
        desk.down((318.0, 198.0), cx);
        desk.pull((400.0, 200.0), cx);
        desk.pull(to, cx);
        desk.up(to, cx);
    };
    pull((594.0, 354.0), cx);
    let near = |place: usize, wanted: [f32; 4], cx: &mut TestAppContext| {
        let Kind::Shape(area) = desk.sheet(cx).marks[place].kind else {
            panic!("no shape");
        };
        let found = [area.x, area.y, area.width, area.height];
        let far = found
            .iter()
            .zip(wanted)
            .map(|(one, other)| (one - other).abs());
        assert!(far.fold(0.0, f32::max) < 2.0, "{found:?} {wanted:?}");
    };
    // Twice as far from the corner that stays, which is at (42, 42).
    near(0, [58.0, 58.0, 120.0, 80.0], cx);
    near(1, [458.0, 258.0, 120.0, 80.0], cx);
    desk.hear(vec![Order::Undo(1)], cx);
    near(0, [50.0, 50.0, 60.0, 40.0], cx);
    // Much smaller than a tenth is no larger again.
    pull((46.0, 44.0), cx);
    let Kind::Shape(area) = desk.sheet(cx).marks[1].kind else {
        panic!("no shape");
    };
    assert!(area.width < 6.0, "{area:?}");
}

#[gpui::test]
fn a_color_can_be_taken_from_the_picture(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Fill, cx);
    desk.click("Take a color from the picture", cx);
    desk.click_at((300.0, 300.0), cx);
    let gray = Setting::Color(Color(200, 210, 220));
    assert_eq!(
        desk.orders(),
        [Order::Set {
            which: Which::Chosen,
            settings: vec![gray],
        }]
    );
    assert_eq!(desk.ways(cx).takes_color, None, "only once");
    // Beside the picture there is no color.
    desk.click("Take a color from the picture", cx);
    desk.click_at((-20.0, 300.0), cx);
    assert!(desk.orders().is_empty());
}

#[gpui::test]
fn old_drawings_leave_the_graphics_card(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let screen: Entity<Drawing> = desk.read(cx, |editor| editor.screen.clone());
    let shown = |cx: &mut TestAppContext| {
        screen.read_with(cx, |screen, _| screen.shown().unwrap().picture.clone())
    };
    let first = shown(cx);
    desk.click("Zoom in", cx);
    let second = shown(cx);
    assert_ne!(first.id, second.id);
    let kept = |picture: &gpui::RenderImage, cx: &mut TestAppContext| {
        desk.window
            .update(cx, |_, window, _| window.has_image_atlas_entry(picture))
            .unwrap()
    };
    desk.view(cx).run_until_parked();
    assert!(!kept(&first, cx) && kept(&second, cx));
}

#[gpui::test]
fn moving_by_arrow_keys_is_in_points(cx: &mut TestAppContext) {
    let desk = with_shapes(cx);
    desk.click_at((80.0, 70.0), cx);
    desk.keys("left", cx);
    let by = Order::Move(Which::Chosen, Shift::By(-1.0, 0.0));
    assert_eq!(desk.orders(), [by]);
}

#[gpui::test]
fn escape_stops_a_cut_that_is_not_finished(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Crop, cx);
    desk.down((100.0, 100.0), cx);
    desk.pull((300.0, 300.0), cx);
    desk.keys("escape", cx);
    desk.up((300.0, 300.0), cx);
    assert_eq!(desk.orders(), []);
}
