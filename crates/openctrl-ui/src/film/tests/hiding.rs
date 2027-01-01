//! Hide is the one mark for videos.

use super::*;
use openctrl_core::editor::Area;

#[gpui::test]
fn a_box_hides_what_is_in_it_and_one_press_shows_it_again(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("Hide", cx);
    desk.click("Play", cx);
    let (from, to) = (
        desk.on_picture(200.0, 300.0, cx),
        desk.on_picture(600.0, 400.0, cx),
    );
    desk.down(from, Modifiers::default(), cx);
    assert!(
        !desk.played.lock().plays,
        "nobody can draw around something that moves"
    );
    desk.pull(to, cx);
    desk.up(to, cx);
    let hidden = desk.hidden(cx);
    assert_eq!(hidden.len(), 1);
    assert_eq!(
        hidden[0].during,
        part(0, 48_000),
        "too much can be taken back"
    );
    let area = hidden[0].places[0].area;
    let wanted = Area {
        x: 200.0,
        y: 300.0,
        width: 400.0,
        height: 100.0,
    };
    for (is, was) in [
        (area.x, wanted.x),
        (area.y, wanted.y),
        (area.width, wanted.width),
        (area.height, wanted.height),
    ] {
        assert!((is - was).abs() < 2.5, "{area:?}");
    }
    assert!(
        desk.shows("Hidden 1", cx),
        "its number stands on the picture"
    );
    desk.click("Show it again", cx);
    assert!(desk.hidden(cx).is_empty());
    desk.click("Undo", cx);
    assert_eq!(desk.hidden(cx).len(), 1);
}

/// When it counts, with the sliders and with the handles in the timeline. The area stays as it was.
#[gpui::test]
fn from_when_to_when_it_is_black_can_be_pulled(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("Hide", cx);
    desk.drag(
        desk.on_picture(200.0, 300.0, cx),
        desk.on_picture(600.0, 400.0, cx),
        cx,
    );
    let area = desk.hidden(cx)[0].places[0].area;
    desk.drag(desk.at(0, cx), desk.at(10_000, cx), cx);
    let (from, to) = (desk.on_slide("To", 0.99, cx), desk.on_slide("To", 0.5, cx));
    desk.drag(from, to, cx);
    let hidden = desk.hidden(cx);
    assert_eq!(hidden.len(), 1);
    assert_eq!(hidden[0].places[0].area, area);
    let during = hidden[0].during;
    assert!(during.from.0.abs_diff(10_000) < 60, "{during:?}");
    assert!(during.to.0.abs_diff(24_000) < 1_500, "{during:?}");
    assert_eq!(desk.host.kept.borrow().len(), 3, "the box and two pulls");
    desk.keys("delete", cx);
    assert!(desk.hidden(cx).is_empty());
}

/// Nobody hides something by a press that was meant for something else.
#[gpui::test]
fn only_the_tool_for_it_draws(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let (from, to) = (
        desk.on_picture(200.0, 300.0, cx),
        desk.on_picture(600.0, 400.0, cx),
    );
    desk.drag(from, to, cx);
    assert!(desk.hidden(cx).is_empty());
    desk.click("Hide", cx);
    desk.click_at(from, cx);
    assert!(desk.hidden(cx).is_empty(), "a click is not a box");
}

/// Small pictures that were made before would still show it.
#[gpui::test]
fn what_is_hidden_is_gone_from_the_small_pictures_too(cx: &mut TestAppContext) {
    let played = Played::default();
    let ground = image::RgbaImage::from_pixel(390, 239, image::Rgba([90, 140, 200, 255]));
    played.lock().ground = Some(Arc::new(ground));
    played.lock().small = 48;
    let desk = Desk::with(to_cut("Our cabin", &played), played, cx);
    let before = desk.read(cx, |film| film.timeline.kept());
    let asked = std::mem::take(&mut desk.played.lock().small_asked);
    assert!(!asked.is_empty());
    desk.says("cut from 12 to 18 seconds", cx).unwrap();
    assert!(
        desk.played.lock().small_asked.is_empty(),
        "a cut changes none of them"
    );
    desk.click("Hide", cx);
    desk.drag(
        desk.on_picture(200.0, 300.0, cx),
        desk.on_picture(600.0, 400.0, cx),
        cx,
    );
    assert_eq!(desk.played.lock().small_asked, asked);
    assert!(before.iter().all(|it| it.upgrade().is_none()));
}
