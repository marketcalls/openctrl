//! A dark screen that does not go away is worse than no picture.

use super::*;
use std::sync::atomic::Ordering;

/// Every error comes back as a line, and nothing stays over the screen.
fn is_gone(desk: &Desk, name: &str, cx: &mut TestAppContext) {
    cx.run_until_parked();
    assert!(areas(cx).is_empty(), "{name}");
    assert!(!is_open(desk, cx), "{name}");
    assert!(took(desk).is_empty(), "{name}");
}

fn says_why(desk: &Desk, name: &str, cx: &mut TestAppContext) {
    is_gone(desk, name, cx);
    let Some(Scene::Problem { title, text, .. }) = desk.shown(cx) else {
        panic!("{name}: {:?}", desk.shown(cx));
    };
    assert_eq!(title, NO_AREA);
    assert!(!text.is_empty(), "{name}");
}

#[gpui::test]
fn an_error_before_the_windows_says_why(cx: &mut TestAppContext) {
    let desk = desk(cx);
    let by_hand = || Take::of(What::AreaByHand);
    *desk.pictures.fails.lock().unwrap() = Some("Allow it in the settings.".into());
    wants_area(&desk, by_hand(), cx);
    says_why(&desk, "it may not look", cx);
    *desk.pictures.fails.lock().unwrap() = None;
    SCREENS.set(Vec::new());
    wants_area(&desk, by_hand(), cx);
    says_why(&desk, "no display", cx);
    SCREENS.set(vec![display((0.0, 0.0), (1440.0, 900.0), 1.0); 2]);
    wants_area(&desk, by_hand(), cx);
    says_why(&desk, "one display more than the camera sees", cx);
    SCREENS.set(vec![display((500.0, 0.0), (1440.0, 900.0), 1.0)]);
    wants_area(&desk, by_hand(), cx);
    says_why(&desk, "another display", cx);
    desk.pictures.has_a_fault.store(true, Ordering::Relaxed);
    wants_area(&desk, by_hand(), cx);
    says_why(&desk, "a fault", cx);
}

#[gpui::test]
fn a_screen_that_does_not_answer_is_not_waited_for(cx: &mut TestAppContext) {
    let desk = desk(cx);
    let never = cx.background_spawn(std::future::pending());
    desk.studio.update(cx, |studio, cx| {
        let take = Take::of(What::AreaByHand);
        studio.area_opens_with(never, take, String::new(), cx);
    });
    cx.run_until_parked();
    assert!(is_open(&desk, cx), "so that it can be left");
    cx.executor().advance_clock(LONGEST_LOOK);
    says_why(&desk, "too slow", cx);
}

/// The first window is there already when the second one fails.
#[gpui::test]
fn one_window_that_does_not_open_closes_the_others(cx: &mut TestAppContext) {
    let desk = desk(cx);
    has_two_displays(&desk);
    desk.studio.update(cx, |studio, _| {
        studio.area.system.opens = |chooser, screen, cx| match screen {
            0 => AreaWindow::open(chooser, screen, cx),
            _ => Task::ready(Err(std::io::Error::other("no room").into())),
        };
    });
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    says_why(&desk, "the second one", cx);
}

fn after(time: Duration, cx: &mut TestAppContext) {
    let steps = time.as_millis() / LOOK_AGAIN.as_millis();
    for _ in 0..=steps {
        cx.executor().advance_clock(LOOK_AGAIN);
        cx.run_until_parked();
    }
}

#[gpui::test]
fn somebody_who_does_nothing_gets_the_screen_back(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    after(STAY / 2, cx);
    assert!(is_open(&desk, cx));
    desk.hears("window one", cx);
    after(STAY / 2, cx);
    assert!(is_open(&desk, cx), "it counts from what they did last");
    after(STAY / 2, cx);
    is_gone(&desk, "a minute", cx);
    assert_eq!(desk.line(cx), TOO_LONG);
}

#[gpui::test]
fn other_displays_end_it(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    after(LOOK_AGAIN, cx);
    assert!(is_open(&desk, cx));
    // A dock that comes is no other display.
    let mut with_dock = display((0.0, 0.0), (1440.0, 900.0), 1.0);
    with_dock.area.size.height -= px(80.0);
    SCREENS.set(vec![with_dock]);
    after(LOOK_AGAIN, cx);
    assert!(is_open(&desk, cx));
    SCREENS.set(vec![display((0.0, 0.0), (1920.0, 1080.0), 1.0)]);
    after(LOOK_AGAIN, cx);
    is_gone(&desk, "another size", cx);
    assert_eq!(desk.line(cx), OTHER_SCREENS);
}

/// It would press buttons below the dark windows, and nobody could see it.
#[gpui::test]
fn a_task_that_begins_ends_it(cx: &mut TestAppContext) {
    let desk = desk(cx);
    desk.engine.works.set(true);
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    after(LOOK_AGAIN, cx);
    assert!(is_open(&desk, cx), "one that runs already has asked for it");
    desk.engine.works.set(false);
    after(LOOK_AGAIN, cx);
    assert!(is_open(&desk, cx));
    desk.engine.works.set(true);
    after(LOOK_AGAIN, cx);
    is_gone(&desk, "a task", cx);
}

#[gpui::test]
fn no_window_stays_without_the_studio(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    assert_eq!(areas(cx).len(), 1);
    let bar = desk.bar(cx);
    bar.update(cx, |_, window, _| window.remove_window())
        .unwrap();
    drop(desk);
    after(LOOK_AGAIN, cx);
    assert!(areas(cx).is_empty());
}

/// Whatever closed it, the other one does not stay alone.
#[gpui::test]
fn a_window_that_is_gone_takes_the_others_with_it(cx: &mut TestAppContext) {
    let desk = desk(cx);
    has_two_displays(&desk);
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    let first = areas(cx).remove(0);
    let closes = first.update(cx, |_, window, _| window.remove_window());
    closes.unwrap();
    assert_eq!(areas(cx).len(), 1);
    after(LOOK_AGAIN, cx);
    is_gone(&desk, "one is gone", cx);
}

/// The second question replaces the first one, and there is never a window that nobody knows.
#[gpui::test]
fn asked_twice_there_is_one_window(cx: &mut TestAppContext) {
    let desk = desk(cx);
    for _ in 0..3 {
        desk.studio.update(cx, |studio, cx| {
            let take = Take::of(What::AreaByHand);
            studio.chooses_area(take, String::new(), cx);
        });
    }
    cx.run_until_parked();
    assert_eq!(areas(cx).len(), 1);
    desk.hears("cancel", cx);
    is_gone(&desk, "cancel", cx);
    // Also while they are being opened.
    desk.studio.update(cx, |studio, cx| {
        let take = Take::of(What::AreaByHand);
        studio.chooses_area(take, String::new(), cx);
        studio.area_leaves(cx);
    });
    is_gone(&desk, "at once", cx);
}

/// Esc and the arrows would do something in another app, and nobody would know why nothing happens here.
#[gpui::test]
fn whoever_gets_no_keys_hears_what_works(cx: &mut TestAppContext) {
    let desk = desk(cx);
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    for area in areas(cx) {
        VisualTestContext::from_window(area.into(), cx).deactivate_window();
    }
    for _ in 0..TRIES {
        cx.executor().advance_clock(LOOK_AGAIN);
        cx.run_until_parked();
    }
    let says = format!("{:?}", desk.shown(cx));
    assert!(says.contains("with the mouse"), "{says}");
    assert!(is_open(&desk, cx), "it goes on all the same");
}
