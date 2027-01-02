//! Cutting, with the mouse alone and with the keys alone.

use super::*;
use openctrl_core::film::List;

/// From choosing a part to the finished cut, and back, with nothing but the mouse.
#[gpui::test]
fn a_part_goes_by_mouse_alone(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    // A new part begins where the person is.
    for place in [desk.at(12_000, cx), desk.on_slide("To", 18.0 / 48.0, cx)] {
        desk.down(place, Modifiers::none(), cx);
        desk.up(place, cx);
    }
    let chosen = desk.chosen(cx).unwrap();
    assert!(near(chosen, part(12_000, 18_000)), "{chosen:?}");
    assert!(desk.host.kept.borrow().is_empty(), "nothing has changed");
    desk.click("Cut it out", cx);
    assert_eq!(desk.cuts(cx), [chosen]);
    assert_eq!(desk.host.kept.borrow().len(), 1);
    desk.click("Bring it back", cx);
    assert_eq!(desk.cuts(cx), []);
    desk.click("Undo", cx);
    assert_eq!(desk.cuts(cx), [chosen]);
    desk.click("Undo", cx);
    assert_eq!(desk.cuts(cx), []);
    desk.click("Redo", cx);
    assert_eq!(desk.cuts(cx), [chosen]);
    desk.click("Save", cx);
    assert_eq!(desk.host.used.borrow().len(), 1);
}

/// Quicker for whoever has a hand on the keys.
#[gpui::test]
fn with_shift_a_new_part_begins_where_the_mouse_goes_down(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let (from, to) = (desk.at(12_000, cx), desk.at(18_000, cx));
    desk.down(from, Modifiers::shift(), cx);
    desk.pull(desk.at(15_000, cx), cx);
    desk.pull(to, cx);
    desk.up(to, cx);
    let chosen = desk.chosen(cx).unwrap();
    assert!(near(chosen, part(12_000, 18_000)), "{chosen:?}");
}

/// Within one point of the timeline.
fn near(one: Part, other: Part) -> bool {
    one.from.0.abs_diff(other.from.0) < 60 && one.to.0.abs_diff(other.to.0) < 60
}

#[gpui::test]
fn a_part_goes_by_keys_alone(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.goes_to(12, cx);
    desk.keys("i", cx);
    assert_eq!(desk.chosen(cx), Some(part(12_000, 48_000)));
    desk.keys("shift-right shift-right shift-right", cx);
    assert_eq!(desk.time(), Millis(15_000));
    desk.keys("o", cx);
    assert_eq!(desk.chosen(cx), Some(part(12_000, 15_000)));
    desk.keys("delete", cx);
    assert_eq!(desk.cuts(cx), [part(12_000, 15_000)]);
    desk.keys("secondary-z", cx);
    assert_eq!(desk.cuts(cx), []);
    desk.keys("shift-secondary-z", cx);
    assert_eq!(desk.cuts(cx), [part(12_000, 15_000)]);
    desk.keys("secondary-z", cx);
    desk.keys("secondary-y", cx);
    assert_eq!(desk.cuts(cx), [part(12_000, 15_000)]);
}

/// A step that could be taken back for every move of the mouse would be a hundred of them.
#[gpui::test]
fn one_pull_is_one_step(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("cut from 12 to 18 seconds", cx).unwrap();
    desk.says("choose from 12 to 18 seconds", cx).unwrap();
    let was_told = desk.played.lock().changed;
    let (from, to) = (desk.at(18_000, cx), desk.at(24_000, cx));
    desk.down(from, Modifiers::default(), cx);
    for step in 1..=5 {
        desk.pull(desk.at(18_000 + step * 1_200, cx), cx);
    }
    // The person sees what they get, and nothing is written down yet.
    assert!(desk.played.lock().changed >= was_told + 5);
    assert_eq!(desk.host.kept.borrow().len(), 1);
    assert_eq!(desk.cuts(cx), [part(12_000, 18_000)]);
    assert!(desk.time().0.abs_diff(24_000) < 60, "the picture follows");
    desk.up(to, cx);
    assert_eq!(desk.host.kept.borrow().len(), 2);
    let cuts = desk.cuts(cx);
    assert_eq!(cuts.len(), 1, "it is the same cut, and not a second one");
    assert!(near(cuts[0], part(12_000, 24_000)), "{cuts:?}");
    assert_eq!(desk.chosen(cx), Some(cuts[0]));
    let plays = desk.played.lock().changes.clone();
    assert_eq!(plays.as_ref(), Some(&desk.host.kept.borrow()[1].0));
    desk.click("Undo", cx);
    assert_eq!(desk.cuts(cx), [part(12_000, 18_000)]);
}

#[gpui::test]
fn escape_while_pulling_leaves_everything_as_it_was(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("cut from 12 to 18 seconds", cx).unwrap();
    desk.says("choose from 12 to 18 seconds", cx).unwrap();
    let before = desk.played.lock().changes.clone();
    let far = desk.at(30_000, cx);
    desk.down(desk.at(18_000, cx), Modifiers::default(), cx);
    desk.pull(far, cx);
    assert_ne!(desk.played.lock().changes, before);
    desk.keys("escape", cx);
    assert_eq!(desk.played.lock().changes, before);
    desk.up(far, cx);
    assert_eq!(desk.cuts(cx), [part(12_000, 18_000)]);
    assert_eq!(desk.host.kept.borrow().len(), 1);
}

/// One thing after the other: first nothing is chosen any more, and the window stays.
#[gpui::test]
fn escape_chooses_nothing(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("choose from 12 to 18 seconds", cx).unwrap();
    desk.keys("escape", cx);
    assert_eq!(desk.chosen(cx), None);
    desk.keys("escape", cx);
    assert!(desk.host.kept.borrow().is_empty());
    assert!(desk.shows("Cut it out", cx));
}

/// Without a hand as well, and a hidden place that is chosen goes with it.
#[gpui::test]
fn a_word_lets_go_of_what_is_chosen(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    for words in ["choose nothing", "deselect it"] {
        desk.says("choose from 12 to 18 seconds", cx).unwrap();
        desk.says(words, cx).unwrap();
        assert_eq!(desk.chosen(cx), None, "{words}");
    }
    assert!(desk.host.kept.borrow().is_empty());
}

/// The sliders do the same as the handles.
#[gpui::test]
fn from_and_to_can_be_pulled_in_the_settings(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("choose from 12 to 18 seconds", cx).unwrap();
    let (from, to) = (desk.on_slide("To", 0.4, cx), desk.on_slide("To", 0.6, cx));
    desk.drag(from, to, cx);
    let chosen = desk.chosen(cx).unwrap();
    assert_eq!(chosen.from, Millis(12_000));
    assert!((28_000..32_000).contains(&chosen.to.0), "{chosen:?}");
    // It cannot go past the other end.
    let to = desk.on_slide("To", 0.0, cx);
    desk.drag(desk.on_slide("To", 0.6, cx), to, cx);
    assert_eq!(desk.chosen(cx), Some(part(12_000, 12_100)));
}

/// Each press of an arrow key is not a step of its own either.
#[gpui::test]
fn the_keys_on_a_slider_become_one_step(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let loudness = |film: &FilmWindow| film.shown().changes().voice.percent;
    let tabs = (0..80).find(|_| {
        desk.keys("tab left", cx);
        desk.read(cx, loudness) != 100
    });
    assert!(tabs.is_some(), "Tab reaches the slider");
    desk.keys("left left", cx);
    assert!(desk.host.kept.borrow().is_empty());
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(desk.host.kept.borrow().len(), 1);
    let voice = desk.host.kept.borrow()[0].0.voice;
    assert_eq!((voice.percent, voice.is_on), (85, true));
}

#[gpui::test]
fn the_ends_go_with_the_tool_for_them(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("Trim", cx);
    desk.drag(desk.at(0, cx), desk.at(3_000, cx), cx);
    desk.drag(desk.at(48_000, cx), desk.at(40_000, cx), cx);
    let (start, end) = desk.read(cx, |film| {
        let changes = film.cutter.changes();
        (changes.start, changes.end.unwrap())
    });
    assert!(
        near(part(start.0, end.0), part(3_000, 40_000)),
        "{start:?} {end:?}"
    );
    assert_eq!(desk.host.kept.borrow().len(), 2, "one for each pull");
    desk.click("Bring both ends back", cx);
    let ends = desk.read(cx, |film| {
        let changes = film.cutter.changes();
        (changes.start, changes.end)
    });
    assert_eq!(ends, (Millis(0), None));
    desk.goes_to(5, cx);
    desk.click("Start here", cx);
    assert_eq!(
        desk.read(cx, |film| film.cutter.changes().start),
        Millis(5_000)
    );
}

/// An end stops at what somebody most likely means, if it comes near.
#[gpui::test]
fn ends_snap_to_now_to_other_cuts_and_to_remembered_places(cx: &mut TestAppContext) {
    let recorded = Recorded {
        marks: List::from(vec![Millis(25_000)]),
        ..recorded()
    };
    let desk = Desk::changed(recorded, |it| it.cut_out(part(30_000, 33_000)), cx);
    desk.goes_to(21, cx);
    desk.says("choose from 12 to 18 seconds", cx).unwrap();
    for (near, exact) in [(21_150, 21_000), (24_850, 25_000), (29_800, 30_000)] {
        let end = desk.chosen(cx).unwrap().to.0;
        desk.goes_to(21, cx);
        desk.drag(desk.at(end, cx), desk.at(near, cx), cx);
        assert_eq!(desk.chosen(cx), Some(part(12_000, exact)));
    }
}

/// What is cut out stays visible, so one can press it and get it back.
#[gpui::test]
fn a_press_on_a_cut_chooses_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("cut from 12 to 18 seconds", cx).unwrap();
    desk.says("cut from 30 to 33 seconds", cx).unwrap();
    desk.click_at(desk.at(15_000, cx), cx);
    assert_eq!(desk.chosen(cx), Some(part(12_000, 18_000)));
    desk.click("Bring it back", cx);
    assert_eq!(desk.cuts(cx), [part(30_000, 33_000)]);
}

#[gpui::test]
fn what_was_said_to_openctrl_comes_back_with_one_switch(cx: &mut TestAppContext) {
    let recorded = Recorded {
        own_commands: List::from(vec![part(20_000, 22_000)]),
        ..recorded()
    };
    let desk = Desk::changed(recorded, |_| (), cx);
    assert_eq!(desk.cuts(cx), [part(20_000, 22_000)]);
    desk.click("Voice", cx);
    desk.click("What I said to openctrl", cx);
    assert_eq!(desk.cuts(cx), []);
    desk.click("What I said to openctrl", cx);
    assert_eq!(desk.cuts(cx), [part(20_000, 22_000)]);
}
