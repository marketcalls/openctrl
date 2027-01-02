//! What is said from outside, and what the window says itself.

use super::*;
use openctrl_core::film::{Format, Size, Use};

/// Whoever says something sees in the settings what came of it.
#[gpui::test]
fn the_settings_follow_what_was_said(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    assert_eq!(desk.read(cx, |film| film.tool), Tool::CutOut);
    desk.says("no sound", cx).unwrap();
    assert_eq!(desk.read(cx, |film| film.tool), Tool::Sound);
    desk.says("make the camera small", cx).unwrap();
    assert_eq!(desk.read(cx, |film| film.tool), Tool::Camera);
    desk.says("play", cx).unwrap();
    assert_eq!(
        desk.read(cx, |film| film.tool),
        Tool::Camera,
        "to watch needs no settings"
    );
}

/// How it is saved, how large that will be, and that everything the person did is in it.
#[gpui::test]
fn it_is_saved_as_the_settings_say(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.stands_still(cx);
    assert_eq!(*desk.host.sizes.borrow(), [(Format::Mp4, Size::Usual)]);
    desk.click("Moving GIF", cx);
    desk.stands_still(cx);
    assert_eq!(
        desk.host.sizes.borrow().last(),
        Some(&(Format::Gif, Size::Usual))
    );
    desk.keys("secondary-s", cx);
    desk.click("Save as GIF", cx);
    desk.click("GIF size: Small", cx);
    desk.click("Save the GIF", cx);
    desk.click("Video", cx);
    desk.click("Save", cx);
    desk.keys("secondary-c", cx);
    desk.click("Send", cx);
    let small = Size::Within(400, 400);
    let wanted = [
        Use::Save(Format::Gif, Size::Usual),
        Use::Save(Format::Gif, small),
        Use::Save(Format::Mp4, Size::Usual),
        Use::Copy,
        Use::Insert,
    ];
    assert_eq!(*desk.host.used.borrow(), wanted);
}

/// A change that this openctrl does not know could be anything, also something that hides. So nothing is made of it.
#[gpui::test]
fn what_a_newer_openctrl_made_can_only_be_watched(cx: &mut TestAppContext) {
    let newer = |it: &mut Changes| {
        it.unknown.insert("speed up".into(), 3.into());
    };
    let desk = Desk::changed(recorded(), newer, cx);
    desk.click("Play", cx);
    assert!(desk.played.lock().plays);
    for button in ["Save", "Copy", "Send"] {
        desk.click(button, cx);
    }
    desk.keys("i delete secondary-s secondary-z", cx);
    let told = desk.host.told.borrow().clone();
    assert!(told.len() >= 4, "{told:?}");
    assert!(
        told.iter().all(|it| it.contains("newer openctrl")),
        "{told:?}"
    );
    assert!(desk.host.used.borrow().is_empty());
    assert!(desk.host.kept.borrow().is_empty());
    assert!(desk.says("cut from 12 to 18 seconds", cx).is_err());
    assert!(desk.says("go to 20 seconds", cx).is_ok());
    for name in ["Cut it out", "Moving GIF"] {
        assert!(!desk.shows(name, cx), "{name} would promise something");
    }
}

/// Whoever does not use the mouse gets to everything, and not into a corner from which there is no way on.
#[gpui::test]
fn tab_reaches_everything_and_comes_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("choose from 12 to 18 seconds", cx).unwrap();
    let mut reached = Vec::new();
    loop {
        desk.keys("tab", cx);
        let now = desk
            .view(cx)
            .update(|window, cx| window.focused(cx).unwrap());
        if reached.first() == Some(&now) {
            break;
        }
        assert!(!reached.contains(&now), "stuck after {}", reached.len());
        reached.push(now);
    }
    let (window, title, tools, card) = (1, 7, 9, 4);
    let cut_out = ["From", "To", "Cut it out", "Listen first"].len();
    let sound = ["My voice", "Computer", "No sound at all"].len();
    let picture = ["Pointer and clicks", "Camera", "Small", "Medium", "Big"].len();
    let save = ["Video", "Moving GIF", "This moment as a picture"].len();
    let settings = cut_out + sound + picture + save;
    assert_eq!(reached.len(), window + title + tools + card + settings);
}

/// Return presses what has the keyboard, and Tab goes on from there.
#[gpui::test]
fn whoever_uses_tab_stays_where_they_are(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let (title, tools) = (7, 9);
    desk.keys(&"tab ".repeat(title + 1), cx);
    let enter = |cx: &mut TestAppContext| {
        let keystroke = gpui::Keystroke::parse("enter").unwrap();
        desk.keys("enter", cx);
        desk.view(cx).simulate_event(gpui::KeyUpEvent { keystroke });
    };
    enter(cx);
    assert_eq!(desk.read(cx, |film| film.tool), Tool::Trim);
    desk.keys("tab tab", cx);
    enter(cx);
    assert_eq!(desk.read(cx, |film| film.tool), Tool::Frame);
    let timeline = [
        "Play",
        "One picture back",
        "One picture further",
        "Timeline",
    ]
    .len();
    desk.keys(&"tab ".repeat(tools - 3 + timeline), cx);
    desk.keys("space", cx);
    assert!(desk.played.lock().plays);
    desk.keys("shift-right", cx);
    assert_eq!(desk.time(), Millis(1_000));
}

/// Whoever rests with the mouse on something sees what they can say instead.
#[gpui::test]
fn a_button_says_what_one_can_say(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    for name in ["Cut it out", "Play", "Save", "Hide", "No sound at all"] {
        assert!(!desk.shows("tip", cx));
        let at = desk.middle(name, cx);
        desk.view(cx)
            .simulate_mouse_move(at, None, Modifiers::default());
        for _ in 0..3 {
            cx.executor().advance_clock(Duration::from_secs(1));
            cx.run_until_parked();
        }
        assert!(desk.shows("tip", cx), "{name}");
        let away = desk.middle("desk", cx);
        desk.view(cx)
            .simulate_mouse_move(away, None, Modifiers::default());
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
}

#[gpui::test]
fn the_bar_at_the_top_goes_to_the_library(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click("Library", cx);
    desk.click("Take", cx);
    assert_eq!(*desk.host.went.borrow(), ["library", "take"]);
    let detail = desk.read(cx, |film| film.detail());
    assert_eq!(detail, "Video, 0:48, taken yesterday at 10:42");
}

#[gpui::test]
fn another_video_begins_anew(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("cut from 12 to 18 seconds", cx).unwrap();
    desk.click("Trim", cx);
    desk.down(desk.at(0, cx), Modifiers::default(), cx);
    desk.pull(desk.at(5_000, cx), cx);
    let played = Played::default();
    let (film, host) = (to_cut("The lake", &played), Rc::new(FakeHost::default()));
    let for_it = host.clone();
    desk.window
        .update(cx, |it, _, cx| it.show(film, for_it, cx))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(
        desk.host.kept.borrow().len(),
        2,
        "what was pulled belongs to the first"
    );
    assert!(host.kept.borrow().is_empty());
    assert_eq!(desk.cuts(cx), []);
    assert_eq!(desk.read(cx, |it| it.name.clone()), "The lake");
}
