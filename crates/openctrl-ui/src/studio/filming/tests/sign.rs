//! The sign of a recording, on a screen that is only numbers.

use super::*;
use crate::studio::filming::seen::Mark;
use crate::studio::filming::sign::{SMALLEST, Sign};
use gpui::{AnyWindowHandle, AppContext, Modifiers, Task, VisualTestContext, WindowHandle};
use openctrl_core::film::{Note, Phase, Source};
use std::sync::atomic::Ordering;
use std::time::Instant;

pub fn signs(cx: &TestAppContext) -> Vec<WindowHandle<Sign>> {
    let windows = cx.windows().into_iter();
    windows.filter_map(|it| it.downcast()).collect()
}

fn sign(cx: &TestAppContext) -> WindowHandle<Sign> {
    let signs = signs(cx);
    assert_eq!(signs.len(), 1, "one recording has one sign");
    signs[0]
}

/// As large as it can be.
fn window(cx: &mut TestAppContext) -> VisualTestContext {
    let window = AnyWindowHandle::from(sign(cx));
    cx.simulate_window_resize(window, size(SMALLEST.width, px(140.0)));
    let cx = VisualTestContext::from_window(window, cx);
    cx.run_until_parked();
    cx
}

fn read<T>(cx: &TestAppContext, what: impl FnOnce(&Sign) -> T) -> T {
    sign(cx).read_with(cx, |sign, _| what(sign)).unwrap()
}

fn looks_again(cx: &TestAppContext) {
    cx.executor().advance_clock(LOOK_AGAIN);
    cx.run_until_parked();
}

fn becomes(film: &FakeFilm, phase: Phase, cx: &TestAppContext) {
    film.state.lock().unwrap().phase = phase;
    looks_again(cx);
}

fn press(name: &'static str, cx: &mut VisualTestContext) {
    let button = cx.debug_bounds(name);
    let button = button.unwrap_or_else(|| panic!("there is no {name}"));
    cx.simulate_click(button.center(), Modifiers::none());
}

#[gpui::test]
fn it_is_there_from_the_countdown_to_the_end(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    assert!(signs(cx).is_empty());
    let film = records(&desk, usual(), cx);
    for (phase, mark) in [
        (Phase::GetsReady(3), Mark::GetsReady),
        (Phase::Records, Mark::Records),
        (Phase::Paused, Mark::Paused),
        (Phase::Ends, Mark::Ends),
    ] {
        becomes(&film, phase, cx);
        assert_eq!(read(cx, |sign| sign.seen().mark), mark);
    }
    assert!(film.told.lock().unwrap().is_empty(), "nothing ended it");
    is_over(&film, kept(), cx);
    assert!(signs(cx).is_empty());
    let again = records(&desk, usual(), cx);
    assert_eq!(signs(cx).len(), 1);
    is_over(&again, Became::Nothing(None), cx);
    assert!(signs(cx).is_empty());
}

#[gpui::test]
fn the_mouse_alone_is_enough(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let told = || std::mem::take(&mut *film.told.lock().unwrap());
    film.state.lock().unwrap().phase = Phase::GetsReady(3);
    looks_again(cx);
    let window = &mut window(cx);
    assert!(window.debug_bounds("Pause").is_none());
    press("Cancel", window);
    assert_eq!(told(), [During::Stop]);
    becomes(&film, Phase::Records, window);
    press("Pause", window);
    press("Stop", window);
    assert_eq!(told(), [During::Pause, During::Stop]);
    becomes(&film, Phase::Paused, window);
    press("Go on", window);
    assert_eq!(told(), [During::GoOn]);
    becomes(&film, Phase::Ends, window);
    for name in ["Cancel", "Pause", "Stop", "Go on"] {
        assert!(window.debug_bounds(name).is_none(), "{name}");
    }
}

/// It says nothing that is not true.
#[gpui::test]
fn without_the_keys_it_does_not_speak_of_them(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let window = &mut window(cx);
    let with_keys = window.debug_bounds("Stop").unwrap().size.width;
    film.has_no_keys.store(true, Ordering::SeqCst);
    film.state.lock().unwrap().length = Millis::of_seconds(1);
    looks_again(window);
    let without = window.debug_bounds("Stop").unwrap().size.width;
    assert!(without < with_keys);
}

/// Somebody types a password, and the system hides the keys until they are done. Nothing else on the sign changes with that.
#[gpui::test]
fn it_speaks_of_the_keys_only_as_long_as_they_do_something(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    becomes(&film, Phase::Paused, cx);
    let window = &mut window(cx);
    let width = |cx: &mut VisualTestContext| cx.debug_bounds("Stop").unwrap().size.width;
    let with_keys = width(window);
    film.has_no_keys.store(true, Ordering::SeqCst);
    looks_again(window);
    assert!(width(window) < with_keys);
    film.has_no_keys.store(false, Ordering::SeqCst);
    looks_again(window);
    assert_eq!(width(window), with_keys);
}

fn ends_by(end: End) -> Became {
    Became::Kept {
        id: id(),
        length: Millis::of_seconds(3600),
        end,
    }
}

/// Without this the person would show something for hours that is not recorded any more.
fn says_why_it_ended(desk: &Desk, film: &FakeFilm, cx: &mut TestAppContext) {
    is_over(film, ends_by(End::TimeUp), cx);
    for _ in 0..140 {
        looks_again(cx);
    }
    let seen = read(cx, |sign| sign.seen().clone());
    assert_eq!((seen.mark, &*seen.line), (Mark::Ends, "Video kept"));
    assert_eq!(seen.told.unwrap().words, End::TimeUp.in_words());
    assert!(!desk.studio.read_with(cx, |studio, _| studio.is_recording()));
    for _ in 0..20 {
        looks_again(cx);
    }
}

/// The bar belongs to the task, and that can take hours.
#[gpui::test]
fn beside_a_long_task_the_sign_says_why_it_ended(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.works(cx);
    says_why_it_ended(&desk, &film, cx);
    assert_eq!(signs(cx).len(), 1, "nothing else says it");
    desk.engine.works.set(false);
    for _ in 0..15 {
        looks_again(cx);
    }
    assert!(signs(cx).is_empty(), "now the bar does");
}

/// Each of its calls takes the bar again.
#[gpui::test]
fn beside_an_agent_the_sign_says_why_it_ended(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    desk.engine.has_agent.set(true);
    says_why_it_ended(&desk, &film, cx);
    assert!(signs(cx).is_empty(), "long enough to read it");
}

#[gpui::test]
fn the_sign_goes_at_once_if_they_know_it_or_something_new_is_recorded(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    is_over(&film, ends_by(End::TimeUp), cx);
    assert!(signs(cx).is_empty(), "the bar says it");
    desk.engine.has_agent.set(true);
    let film = records(&desk, usual(), cx);
    is_over(&film, ends_by(End::Stopped), cx);
    assert!(signs(cx).is_empty(), "they did it");
    let film = records(&desk, usual(), cx);
    is_over(&film, ends_by(End::Gone), cx);
    assert_eq!(signs(cx).len(), 1);
    records(&desk, usual(), cx);
    looks_again(cx);
    assert_eq!(read(cx, |sign| sign.seen().mark), Mark::Records);
}

/// Each of them ends the recording, and the person hears why it is over.
#[gpui::test]
fn without_a_sign_nothing_is_recorded(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let ends = |film: &FakeFilm, name: &str, cx: &mut TestAppContext| {
        for _ in 0..30 {
            looks_again(cx);
        }
        let told = film.told.lock().unwrap().clone();
        assert_eq!(told, [During::Stop], "{name}: once");
    };
    let film = records(&desk, usual(), cx);
    let gone = sign(cx).update(cx, |_, window, _| window.remove_window());
    gone.unwrap();
    ends(&film, "it is gone", cx);
    assert!(
        film.unnoticed().is_some(),
        "they may still explain something"
    );
    is_over(&film, kept(), cx);
    let Some(Scene::Offer { text, .. }) = desk.shown(cx) else {
        panic!("{:?}", desk.shown(cx));
    };
    assert!(text.contains("could not show"), "{text}");
    for (name, opens) in [
        (
            "it does not open",
            (|_, _| Task::ready(Err(std::io::Error::other("no room").into())))
                as fn(Sign, &mut gpui::App) -> Task<gpui::Result<WindowHandle<Sign>>>,
        ),
        ("it never comes", |_, cx| {
            cx.background_spawn(std::future::pending())
        }),
    ] {
        desk.studio
            .update(cx, |studio, _| studio.filming.system.opens = opens);
        let film = records(&desk, usual(), cx);
        ends(&film, name, cx);
        is_over(&film, Became::Nothing(None), cx);
        let Some(Scene::Problem { text, .. }) = desk.shown(cx) else {
            panic!("{name}: {:?}", desk.shown(cx));
        };
        assert!(text.contains("could not show"), "{text}");
    }
}

/// Then there is nothing to end, and nothing to explain.
#[gpui::test]
fn a_sign_that_goes_while_the_files_are_completed_is_no_reason(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    becomes(&film, Phase::Ends, cx);
    let gone = sign(cx).update(cx, |_, window, _| window.remove_window());
    gone.unwrap();
    looks_again(cx);
    assert!(film.told.lock().unwrap().is_empty());
    is_over(&film, kept(), cx);
    let Some(Scene::Offer { text, .. }) = desk.shown(cx) else {
        panic!("{:?}", desk.shown(cx));
    };
    assert_eq!(text, "Video kept, 0:48");
}

/// The recording begins three seconds after it was asked for, and then the sign is there or the recording is over.
#[test]
fn nobody_waits_for_the_sign_longer_than_the_countdown() {
    let waits = standing::LONGEST_LOOK + standing::LONGEST_OPENING;
    assert!(waits < openctrl_core::film::COUNTDOWN);
}

/// An hour of it costs next to nothing. This is ten minutes, and the numbers are for whoever wants to know.
#[gpui::test]
fn it_is_drawn_only_when_something_changes(cx: &mut TestAppContext) {
    const SECONDS: u64 = 600;
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    looks_again(cx);
    let drawn = |cx: &TestAppContext| read(cx, |sign| sign.drawn);
    let before = drawn(cx);
    let began = Instant::now();
    for second in 1..=SECONDS {
        film.state.lock().unwrap().length = Millis::of_seconds(second);
        for _ in 0..10 {
            looks_again(cx);
        }
    }
    let took = began.elapsed();
    let recording = drawn(cx) - before;
    assert_eq!(recording as u64, SECONDS, "once for each second in silence");
    let looks = u32::try_from(SECONDS * 10).unwrap();
    eprintln!(
        "{recording} drawings and {looks} looks took {took:?}, {:?} each",
        took / looks
    );
    becomes(&film, Phase::Paused, cx);
    let before = drawn(cx);
    for paused in 0..SECONDS {
        film.state.lock().unwrap().paused = Millis::of_seconds(paused);
        looks_again(cx);
    }
    assert_eq!(drawn(cx), before, "nothing changes in a pause");
}

#[gpui::test]
fn what_the_person_has_to_know_stands_below_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let window = &mut window(cx);
    assert!(window.debug_bounds("note").is_none());
    let small = window.debug_bounds("sign").unwrap();
    assert_eq!(small.size, SMALLEST);
    film.state.lock().unwrap().notes.push(Note {
        about: Source::Voice,
        words: "No microphone is connected".into(),
    });
    looks_again(window);
    let large = window.debug_bounds("sign").unwrap();
    assert!(large.size.height > small.size.height);
    assert!(window.debug_bounds("note").is_some());
    assert_eq!(read(window, Sign::size), large.size, "so its window grows");
}

/// It covers what they show, and nobody has to take the mouse for that. At the lower half of the screen, it grows to the top.
#[gpui::test]
fn it_goes_where_they_say(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.hears("move the sign to the top", cx);
    assert_eq!(
        desk.engine.submitted.take(),
        ["move the sign to the top"],
        "there is none"
    );
    records(&desk, usual(), cx);
    for (words, is_low) in [
        ("move the sign to the top", false),
        ("put the sign at the bottom", true),
        ("undo that", false),
        ("you are in the way", true),
        ("साइन को ऊपर ले जाओ", false),
        ("சைனை கீழே நகர்த்து", true),
        ("move the sign out of the way", false),
        ("move the sign back", true),
    ] {
        desk.hears(words, cx);
        looks_again(cx);
        assert_eq!(read(cx, |sign| sign.grows_up), is_low, "{words}");
        assert!(desk.engine.submitted.take().is_empty(), "{words}");
    }
    // Beside a task as well.
    desk.works(cx);
    desk.hears("move the sign to the top", cx);
    looks_again(cx);
    assert!(!read(cx, |sign| sign.grows_up));
    assert!(desk.engine.added.take().is_empty());
}

/// Somebody plugs in another screen, or takes one away. The recording goes on.
#[gpui::test]
fn it_goes_on_with_other_displays(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    for displays in [Vec::new as fn() -> Vec<Display>, || {
        let all = Bounds::new(Point::default(), size(px(800.0), px(600.0)));
        vec![Display {
            area: all,
            all,
            scale: 2.0,
        }]
    }] {
        desk.studio
            .update(cx, |studio, _| studio.filming.system.displays = displays);
        for _ in 0..20 {
            looks_again(cx);
        }
        assert_eq!(signs(cx).len(), 1);
        assert!(film.told.lock().unwrap().is_empty());
    }
}

/// By itself, without anybody looking for it.
#[gpui::test]
fn a_screen_reader_says_what_happens(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    let window = &mut window(cx);
    window.simulate_accessibility_activation();
    let mut says = |phase| {
        becomes(&film, phase, window);
        window.update(|window, _| window.refresh());
        window.run_until_parked();
        let tree = window.update(|window, _| window.debug_a11y_tree_json());
        tree.expect("a screen reader is there")
    };
    for (phase, words) in [
        (Phase::GetsReady(3), "The recording starts in a moment"),
        (Phase::Records, "It records. "),
        (Phase::Paused, "Paused. Nothing is recorded"),
        (Phase::Ends, "The recording has ended"),
    ] {
        let tree = says(phase);
        assert!(tree.contains(words), "{words}: {tree}");
    }
    assert!(says(Phase::Records).contains("\"Pause"));
}

#[gpui::test]
fn the_words_work_in_every_language(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let film = records(&desk, usual(), cx);
    use During::{GoOn, Mark, Pause, Stop, ThrowAway};
    for (words, what) in [
        ("pause", Pause),
        ("ठहरो", Pause),
        ("go on", GoOn),
        ("आगे बढ़ो", GoOn),
        ("இதை குறிச்சுக்கோ", Mark),
        ("remember this place", Mark),
        ("நிறுத்து", Stop),
        ("throw it away", ThrowAway),
    ] {
        desk.hears(words, cx);
        let told = std::mem::take(&mut *film.told.lock().unwrap());
        assert_eq!(told, [what], "{words}");
    }
}
