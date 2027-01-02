//! An area from the first word to the order for the picture, without a real screen.

mod sound;
mod stays;
mod video;

use super::*;
use crate::studio::tests::Desk;
use gpui::{
    Bounds, KeyDownEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, TestAppContext,
    VisualTestContext, px, size,
};
use openctrl_core::screen::{Place, Running};
use openctrl_core::taking::choose::{self, Kind};
use openctrl_core::taking::{self, ShownWindow, Then, What};
use openctrl_core::{Action, ForStudio, Scene};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    static SCREENS: RefCell<Vec<Display>> = const { RefCell::new(Vec::new()) };
    static POINTER: Cell<(f32, f32)> = const { Cell::new((700.0, 500.0)) };
}

fn displays() -> Vec<Display> {
    SCREENS.with_borrow(Clone::clone)
}

fn pointer() -> Point<Pixels> {
    let (x, y) = POINTER.get();
    point(px(x), px(y))
}

/// In units of the system.
fn display(at: (f32, f32), (width, height): (f32, f32), scale: f32) -> Display {
    let all = Bounds::new(point(px(at.0), px(at.1)), size(px(width), px(height)));
    Display {
        area: all,
        all,
        scale,
    }
}

/// The one display that `FakePictures` knows, whatever this computer has.
pub fn has_one_display(studio: &mut Studio) {
    SCREENS.set(vec![display((0.0, 0.0), (1440.0, 900.0), 1.0)]);
    POINTER.set((700.0, 500.0));
    studio.area.system = System {
        displays,
        pointer,
        ..System::default()
    };
}

pub fn shown(number: u64, app: &str, [x, y, width, height]: [f32; 4]) -> ShownWindow {
    ShownWindow {
        number,
        app: Running {
            name: app.into(),
            id: format!("com.example.{app}"),
            pid: 1,
        },
        title: String::new(),
        is_beside: false,
        place: Place {
            x,
            y,
            width,
            height,
        },
    }
}

fn notes() -> ShownWindow {
    shown(11, "Notes", [100.0, 60.0, 600.0, 500.0])
}

fn browser() -> ShownWindow {
    shown(12, "Browser", [500.0, 200.0, 800.0, 640.0])
}

fn desk(cx: &mut TestAppContext) -> Desk {
    let desk = Desk::new(cx);
    desk.pictures.shown.lock().unwrap().windows = vec![notes(), browser()];
    desk
}

fn wants_area(desk: &Desk, take: Take, cx: &mut TestAppContext) {
    desk.says("take a picture of an area", cx);
    let more = "put an arrow on Save".into();
    desk.engine_shows(Scene::Studio(ForStudio::ChooseArea { take, more }), cx);
}

/// With the windows over the displays.
fn chooses(cx: &mut TestAppContext) -> Desk {
    let desk = desk(cx);
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    assert!(is_open(&desk, cx));
    desk
}

fn is_open(desk: &Desk, cx: &mut TestAppContext) -> bool {
    desk.studio.read_with(cx, |studio, _| studio.area.is_open())
}

fn areas(cx: &TestAppContext) -> Vec<WindowHandle<AreaWindow>> {
    let windows = cx.windows().into_iter();
    windows.filter_map(|it| it.downcast()).collect()
}

/// The window over this display, as large as it, so that the mouse finds everything.
fn over(screen: usize, cx: &mut TestAppContext) -> VisualTestContext {
    let is_it = |it: &WindowHandle<AreaWindow>| {
        let window = it.read_with(cx, |it, cx| (it.screen, it.size(cx)));
        let (place, size) = window.unwrap();
        (place == screen).then_some((AnyWindowHandle::from(*it), size))
    };
    let (window, size) = areas(cx).iter().find_map(is_it).unwrap();
    cx.simulate_window_resize(window, size);
    let cx = VisualTestContext::from_window(window, cx);
    cx.run_until_parked();
    cx
}

/// What the chooser holds.
fn chosen<T>(desk: &Desk, cx: &mut TestAppContext, read: impl FnOnce(&choose::Choice) -> T) -> T {
    desk.studio.read_with(cx, |studio, cx| {
        let open = studio.area.open.as_ref().unwrap();
        read(&open.chooser.as_ref().unwrap().read(cx).choice)
    })
}

/// Its edges, in units of the system.
fn area(desk: &Desk, cx: &mut TestAppContext) -> Option<[f32; 4]> {
    let area = chosen(desk, cx, |choice| choice.area());
    area.map(|it| [it.x, it.y, it.width, it.height])
}

fn took(desk: &Desk) -> Vec<(Take, String)> {
    desk.engine.takes.take()
}

fn after(time: Duration, cx: &mut TestAppContext) {
    let steps = time.as_millis() / LOOK_AGAIN.as_millis();
    for _ in 0..=steps {
        cx.executor().advance_clock(LOOK_AGAIN);
        cx.run_until_parked();
    }
}

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>, keys: Modifiers) {
    cx.simulate_mouse_move(from, None, keys);
    cx.simulate_mouse_down(from, MouseButton::Left, keys);
    cx.simulate_mouse_move(to, MouseButton::Left, keys);
    cx.simulate_mouse_up(to, MouseButton::Left, keys);
}

fn click(cx: &mut VisualTestContext, name: &'static str) {
    let place = cx.debug_bounds(name);
    let place = place.unwrap_or_else(|| panic!("there is no {name}"));
    cx.simulate_click(place.center(), Modifiers::none());
}

const FREELY: Modifiers = Modifiers {
    control: !cfg!(target_os = "macos"),
    platform: cfg!(target_os = "macos"),
    alt: false,
    shift: false,
    function: false,
};

/// No step of this waits for a clock, which stands still here.
#[gpui::test]
fn opens_at_once_and_takes_the_area_when_its_windows_are_gone(cx: &mut TestAppContext) {
    let desk = desk(cx);
    let began = std::time::Instant::now();
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    eprintln!("the windows came after {:?}", began.elapsed());
    assert_eq!(areas(cx).len(), 1);
    desk.hears("window two", cx);
    assert_eq!(area(&desk, cx), Some([500.0, 200.0, 800.0, 640.0]));
    assert_eq!(desk.line(cx), "window two");
    let (engine, early) = (desk.engine.clone(), Rc::new(Cell::new(0)));
    let seen = early.clone();
    let _watches = cx.update(|cx| {
        cx.on_window_closed(move |_, _| seen.set(seen.get() + engine.takes.borrow().len()))
    });
    desk.hears("take it", cx);
    assert!(areas(cx).is_empty());
    assert_eq!(early.get(), 0, "the dark window would be in the picture");
    let What::Area(place) = took(&desk).remove(0).0.what else {
        panic!("the area is known now");
    };
    assert_eq!(place, browser().place);
    assert!(!is_open(&desk, cx));
    assert!(desk.pictures.did().contains(&"rests".into()));
}

/// Everything that they have said before is still there.
#[gpui::test]
fn what_was_said_before_goes_on_with_the_picture(cx: &mut TestAppContext) {
    let desk = desk(cx);
    let take = Take {
        pointer: true,
        then: Then::Copy,
        ..Take::of(What::AreaByHand)
    };
    wants_area(&desk, take, cx);
    desk.hears("the left half", cx);
    desk.hears("in five seconds", cx);
    desk.hears("take it", cx);
    let (take, more) = took(&desk).remove(0);
    assert_eq!(more, "put an arrow on Save");
    assert!(take.pointer);
    assert_eq!(take.then, Then::Copy);
    assert_eq!(take.wait, Duration::from_secs(5));
    let left = Place {
        width: 720.0,
        height: 900.0,
        ..Place::default()
    };
    assert_eq!(take.what, What::Area(left));
}

/// From the first word to the last, without a hand.
#[gpui::test]
fn everything_can_be_said(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    for (words, expected) in [
        ("window one", [100.0, 60.0, 600.0, 500.0]),
        (
            "from the first to the second window",
            [100.0, 60.0, 1200.0, 780.0],
        ),
        ("the browser window", [500.0, 200.0, 800.0, 640.0]),
        ("top right corner", [720.0, 0.0, 720.0, 450.0]),
        ("the whole screen", [0.0, 0.0, 1440.0, 900.0]),
        ("முழு ஸ்கிரீன்", [0.0, 0.0, 1440.0, 900.0]),
        ("बायाँ आधा", [0.0, 0.0, 720.0, 900.0]),
    ] {
        desk.hears(words, cx);
        assert_eq!(area(&desk, cx), Some(expected), "{words}");
    }
    desk.hears("window one", cx);
    // Whether what was said came of it, from the area before and the one now.
    type Right = fn([f32; 4], [f32; 4]) -> bool;
    let changes: [(&str, Right); 4] = [
        ("bigger", |was, is| is[2] > was[2] && is[3] > was[3]),
        ("a little lower", |was, is| {
            is[1] > was[1] && is[3] == was[3]
        }),
        ("wider", |was, is| is[2] > was[2] && is[3] == was[3]),
        ("undo that", |was, is| is[2] < was[2]),
    ];
    for (words, is_right) in changes {
        let before = area(&desk, cx).unwrap();
        desk.hears(words, cx);
        assert!(is_right(before, area(&desk, cx).unwrap()), "{words}");
    }
    desk.hears("with the pointer", cx);
    assert!(chosen(&desk, cx, |it| it.pointer()));
    desk.hears("a long page", cx);
    assert_eq!(chosen(&desk, cx, |it| it.kind()), Kind::LongPage);
    desk.hears("only the words", cx);
    assert_eq!(chosen(&desk, cx, |it| it.kind()), Kind::Words);
    assert!(
        desk.engine.submitted.borrow().len() == 1,
        "only the first one"
    );
    desk.hears("take it", cx);
    let (take, _) = took(&desk).remove(0);
    assert_eq!(take.then, Then::Words);
}

#[gpui::test]
fn every_way_to_leave_takes_no_picture_and_says_nothing(cx: &mut TestAppContext) {
    let desk = desk(cx);
    type Way = fn(&Desk, &mut TestAppContext);
    let ways: [(&str, Way); 11] = [
        ("cancel", |desk, cx| desk.hears("cancel", cx)),
        ("stop", |desk, cx| desk.hears("stop", cx)),
        ("everything", |desk, cx| desk.hears("stop everything", cx)),
        ("everything, in Hindi", |desk, cx| {
            desk.hears("सब कुछ रोको", cx);
        }),
        ("closed, in Hindi", |desk, cx| desk.hears("बंद करो", cx)),
        ("everything, in Tamil", |desk, cx| {
            desk.hears("எல்லாத்தையும் நிறுத்து", cx);
        }),
        ("the word on the button", |desk, cx| {
            desk.hears("window one", cx);
            desk.hears("stop", cx);
        }),
        ("the button", |desk, cx| {
            desk.hears("window one", cx);
            let press = |studio: &mut Studio, cx: &mut Context<Studio>| {
                assert!(studio.press(Action::Undo, cx));
            };
            desk.studio.update(cx, press);
        }),
        ("close it", |desk, cx| desk.hears("close the window", cx)),
        ("escape", |_, cx| over(0, cx).simulate_keystrokes("escape")),
        ("a right click", |_, cx| {
            let mut cx = over(0, cx);
            cx.simulate_mouse_down(at(400.0, 300.0), MouseButton::Right, Modifiers::none());
        }),
    ];
    for (name, leave) in ways {
        wants_area(&desk, Take::of(What::AreaByHand), cx);
        assert_eq!(areas(cx).len(), 1, "before {name}");
        let before = desk.shown(cx);
        leave(&desk, cx);
        cx.run_until_parked();
        assert!(!is_open(&desk, cx), "{name}: {:?}", desk.shown(cx));
        assert!(areas(cx).is_empty(), "{name}");
        assert!(took(&desk).is_empty(), "{name}");
        if matches!(name, "escape" | "a right click") {
            assert_eq!(desk.shown(cx), before, "{name}");
        }
    }
}

#[gpui::test]
fn the_mouse_draws_moves_and_pulls(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    let window = &mut over(0, cx);
    drag(window, at(200.0, 100.0), at(600.0, 400.0), FREELY);
    assert_eq!(area(&desk, window), Some([200.0, 100.0, 400.0, 300.0]));
    assert_eq!(window.debug_bounds("size").unwrap().origin, at(200.0, 60.0));
    // By the middle of it.
    drag(window, at(400.0, 250.0), at(410.0, 270.0), FREELY);
    assert_eq!(area(&desk, window), Some([210.0, 120.0, 400.0, 300.0]));
    // By the grip at the lower right corner, and by the left edge between two grips.
    drag(window, at(610.0, 420.0), at(710.0, 470.0), FREELY);
    assert_eq!(area(&desk, window), Some([210.0, 120.0, 500.0, 350.0]));
    drag(window, at(210.0, 200.0), at(160.0, 200.0), FREELY);
    assert_eq!(area(&desk, window), Some([160.0, 120.0, 550.0, 350.0]));
    // A click on a window chooses it, and a double click takes it.
    window.simulate_click(at(1200.0, 700.0), Modifiers::none());
    assert_eq!(area(&desk, window), Some([500.0, 200.0, 800.0, 640.0]));
    let twice = MouseDownEvent {
        button: MouseButton::Left,
        position: at(1200.0, 640.0),
        click_count: 2,
        ..MouseDownEvent::default()
    };
    window.simulate_event(twice);
    window.run_until_parked();
    assert_eq!(took(&desk).len(), 1);
    assert!(areas(cx).is_empty());
}

#[gpui::test]
fn an_edge_snaps_to_a_window_unless_a_key_is_down(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    let window = &mut over(0, cx);
    drag(window, at(103.0, 63.0), at(697.0, 557.0), Modifiers::none());
    assert_eq!(area(&desk, window), Some([100.0, 60.0, 600.0, 500.0]));
    desk.hears("window two", window);
    desk.hears("cancel", window);
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    let window = &mut over(0, cx);
    drag(window, at(103.0, 63.0), at(697.0, 557.0), FREELY);
    assert_eq!(area(&desk, window), Some([103.0, 63.0, 594.0, 494.0]));
}

#[gpui::test]
fn the_arrow_keys_move_and_return_takes(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    let window = &mut over(0, cx);
    window.simulate_keystrokes("enter");
    assert!(took(&desk).is_empty(), "nothing is chosen yet");
    assert!(desk.line(window).contains("window one"), "what to do");
    desk.hears("window one", window);
    // It sent the sentence in the bar, and is still down.
    window.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert!(took(&desk).is_empty());
    window.simulate_keystrokes("right shift-down left left shift-right up");
    assert_eq!(area(&desk, window), Some([109.0, 69.0, 600.0, 500.0]));
    let back = if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    };
    window.simulate_keystrokes(back);
    assert_eq!(area(&desk, window), Some([109.0, 70.0, 600.0, 500.0]));
    window.simulate_keystrokes("enter");
    assert_eq!(took(&desk).len(), 1);
}

/// The one on the left has twice as many units per point, as Windows counts, and lies before the first one.
fn has_two_displays(desk: &Desk) {
    SCREENS.set(vec![
        display((-3840.0, -100.0), (3840.0, 2160.0), 2.0),
        display((0.0, 0.0), (1600.0, 1060.0), 1.0),
    ]);
    let seen = |x, y, width, height, scale| taking::Display {
        place: Place {
            x,
            y,
            width,
            height,
        },
        scale,
    };
    let mut shown = desk.pictures.shown.lock().unwrap();
    shown.displays = vec![
        seen(0.0, 0.0, 1600.0, 1060.0, 1.0),
        seen(-3840.0, -100.0, 1920.0, 1080.0, 2.0),
    ];
    shown.windows = Vec::new();
}

#[gpui::test]
fn an_area_goes_over_two_displays(cx: &mut TestAppContext) {
    let desk = desk(cx);
    has_two_displays(&desk);
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    assert_eq!(areas(cx).len(), 2);
    let main = &mut over(0, cx);
    assert!(
        main.debug_bounds("bar for taking").is_some(),
        "with the pointer"
    );
    // It begins on the first one and ends on the other, 100 points from its right edge.
    drag(main, at(300.0, 400.0), at(-200.0, 100.0), FREELY);
    assert_eq!(area(&desk, main), Some([-200.0, 100.0, 500.0, 300.0]));
    assert_eq!(
        main.debug_bounds("area").unwrap().right(),
        px(301.0),
        "the frame lies around it"
    );
    let second = &mut over(1, cx);
    assert!(second.debug_bounds("bar for taking").is_none());
    let here = second.debug_bounds("area").unwrap();
    assert_eq!(here.origin, at(1820.0 - 1.0, 100.0 - 1.0));
    // The mouse counts there, too.
    drag(second, at(100.0, 200.0), at(400.0, 500.0), FREELY);
    assert_eq!(area(&desk, second), Some([-3640.0, 300.0, 600.0, 600.0]));
    desk.hears("the second screen", second);
    assert_eq!(area(&desk, second), Some([-3840.0, -100.0, 3840.0, 2160.0]));
    desk.hears("take it", second);
    assert!(areas(cx).is_empty(), "both are gone");
    assert_eq!(took(&desk).len(), 1);
}

/// Both bars can be seen, and the one that hears stands above the one with the buttons.
#[gpui::test]
fn the_bar_stands_above_the_bar_for_taking(cx: &mut TestAppContext) {
    let desk = desk(cx);
    has_two_displays(&desk);
    let corner = |cx: &mut TestAppContext| {
        desk.studio
            .read_with(cx, |studio, cx| studio.corner_of_bar(cx))
    };
    assert_eq!(corner(cx), None);
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    assert_eq!(corner(cx), Some(at(590.0 - 13.0, 764.0 - 13.0)));
    desk.hears("cancel", cx);
    POINTER.set((-1000.0, 300.0));
    wants_area(&desk, Take::of(What::AreaByHand), cx);
    // On the other display, in its units: 1920 x 1080 points, two units each.
    let (left, top) = (750.0 - 13.0, 1080.0 - 296.0 - 13.0);
    let there = at(-3840.0 + left * 2.0, -100.0 + top * 2.0);
    assert_eq!(corner(cx), Some(there));
    let buttons = over(1, cx).debug_bounds("bar for taking").unwrap();
    assert_eq!(
        buttons,
        Bounds::new(at(520.0, 854.0), size(px(880.0), px(140.0)))
    );
}

#[gpui::test]
fn the_buttons_do_what_their_words_say(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    let window = &mut over(0, cx);
    for (name, kind) in [
        ("Window", Kind::Window),
        ("Long page", Kind::LongPage),
        ("Whole screen", Kind::Screen),
        ("Words", Kind::Words),
        ("Area", Kind::Area),
    ] {
        click(window, name);
        assert_eq!(chosen(&desk, window, |it| it.kind()), kind, "{name}");
    }
    desk.hears("window one", window);
    let before = area(&desk, window);
    click(window, "Pointer");
    assert!(chosen(&desk, window, |it| it.pointer()));
    // A press beside a button is none on the screen below.
    let bar = window.debug_bounds("bar for taking").unwrap();
    let beside = bar.origin + point(px(700.0), px(30.0));
    drag(window, beside, beside + point(px(0.0), px(-300.0)), FREELY);
    assert_eq!(area(&desk, window), before);
    for (menu, option) in [
        ("How long to wait", "In 5 seconds"),
        ("What happens then", "Then copy it"),
    ] {
        click(window, menu);
        let place = window.debug_bounds(option).unwrap();
        assert!(place.bottom() < px(900.0), "the menu is on the screen");
        click(window, option);
    }
    assert_eq!(area(&desk, window), before, "a menu is no screen, either");
    click(window, "Take it");
    let (take, _) = took(&desk).remove(0);
    assert_eq!((take.wait, take.then), (Duration::from_secs(5), Then::Copy));
    assert!(take.pointer);
}

/// Somebody who cannot see them hears what they are.
#[gpui::test]
fn every_button_has_a_name_for_a_screen_reader(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    keeps_a_preset(&desk, cx);
    let window = &mut over(0, cx);
    window.simulate_accessibility_activation();
    window.update(|window, _| window.refresh());
    window.run_until_parked();
    let tree = window.update(|window, _| window.debug_a11y_tree_json());
    let tree = tree.expect("a screen reader is there");
    for name in [
        "Area",
        "Window",
        "Whole screen",
        "Long page",
        "Words",
        "Take it",
        "Pointer",
        "How long to wait",
        "What happens then",
        "Presets",
    ] {
        assert!(tree.contains(&format!("\"{name}")), "{name}: {tree}");
    }
}

#[gpui::test]
fn tab_reaches_the_buttons_and_the_keys_are_for_them_then(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    desk.hears("window one", cx);
    let window = &mut over(0, cx);
    let before = area(&desk, window);
    window.simulate_keystrokes("tab tab right");
    assert_eq!(area(&desk, window), before, "a button has the keys");
    window.simulate_keystrokes("enter");
    assert!(took(&desk).is_empty(), "Return was for the button");
    assert!(is_open(&desk, window));
    window.simulate_keystrokes("escape");
    assert!(!is_open(&desk, window));
}

fn keeps_a_preset(desk: &Desk, cx: &mut TestAppContext) {
    for words in ["window one", "with the pointer", "in three seconds"] {
        desk.hears(words, cx);
    }
    desk.hears("remember this as my report picture", cx);
}

#[gpui::test]
fn a_way_to_take_is_kept_and_used_again(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    keeps_a_preset(&desk, cx);
    assert!(desk.line(cx).contains("report"), "{}", desk.line(cx));
    let window = &mut over(0, cx);
    assert!(window.debug_bounds("Presets").is_some());
    desk.hears("without the pointer", window);
    desk.hears("no wait", window);
    assert_eq!(
        chosen(&desk, window, |it| it.preset().map(String::from)),
        None
    );
    click(window, "Presets");
    click(window, "My report picture");
    assert!(chosen(&desk, window, |it| it.pointer()));
    assert_eq!(
        chosen(&desk, window, |it| it.wait()),
        Duration::from_secs(3)
    );
    desk.hears("without the pointer", window);
    desk.hears("take my report picture", window);
    let (take, _) = took(&desk).remove(0);
    assert!(take.pointer);
    assert_eq!(take.wait, Duration::from_secs(3));
}

/// Nobody stays below a dark window with something that the engine does, and nobody loses the area over a cough.
#[gpui::test]
fn other_words_go_on_to_the_engine_only_if_they_mean_something(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    desk.hears("window one", cx);
    desk.hears("well the thing with", cx);
    assert!(is_open(&desk, cx));
    assert!(desk.line(cx).contains("cancel"), "{}", desk.line(cx));
    assert!(area(&desk, cx).is_some());
    desk.hears("move the bar to the top", cx);
    assert!(is_open(&desk, cx), "the bar lies above");
    desk.hears("the cabin window", cx);
    assert!(desk.line(cx).contains("cabin"), "no command, and no window");
    desk.hears("cancel", cx);
    desk.engine.submitted.take();
    // A command, and a part of the name of an app that the engine knows.
    for words in ["mute the sound", "calculator"] {
        wants_area(&desk, Take::of(What::AreaByHand), cx);
        desk.engine.submitted.take();
        desk.hears(words, cx);
        assert!(!is_open(&desk, cx), "{words}");
        assert!(areas(cx).is_empty(), "{words}");
        assert_eq!(*desk.engine.submitted.borrow(), [words]);
        assert!(took(&desk).is_empty());
    }
}

/// What comes out stands in the bar, which lies above the dark window.
#[gpui::test]
fn a_sum_is_answered_and_the_area_stays(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    desk.hears("window one", cx);
    desk.engine.submitted.take();
    // None of them is a window or a size.
    for (sum, answer) in [
        ("1 + 1", "1 + 1 = 2"),
        ("12 times 12", "12 × 12 = 144"),
        ("12 plus 30", "12 + 30 = 42"),
    ] {
        desk.hears(sum, cx);
        assert_eq!(desk.line(cx), answer);
    }
    assert!(is_open(&desk, cx));
    assert!(area(&desk, cx).is_some());
    assert!(desk.engine.submitted.borrow().is_empty());
}

#[gpui::test]
fn what_is_said_before_the_windows_are_there_is_not_lost(cx: &mut TestAppContext) {
    let desk = desk(cx);
    let slow = cx.executor().timer(Duration::from_secs(1));
    let all = desk.pictures.shown.lock().unwrap().clone();
    let slow = cx.background_spawn(async move {
        slow.await;
        Ok(all)
    });
    desk.studio.update(cx, |studio, cx| {
        let take = Take::of(What::AreaByHand);
        studio.area_opens_with(slow, Wanted::Picture(take), String::new(), cx);
    });
    desk.hears("window one", cx);
    assert!(is_open(&desk, cx));
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(area(&desk, cx), Some([100.0, 60.0, 600.0, 500.0]));
}
