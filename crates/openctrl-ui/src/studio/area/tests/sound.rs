//! Only sound: the same bar, and nothing on the screen is chosen.

use super::video::{by_hand, chooses_video, is_on, recorded, wants_video};
use super::*;
use crate::studio::tests::films::there;
use crate::studio::{May, There};
use openctrl_core::film::{self, COUNTDOWN, Source, With};
use openctrl_core::preset;

const BOTH: [Source; 2] = [Source::Voice, Source::Computer];
const KINDS: [&str; 4] = ["Area", "Window", "Whole screen", "Only sound"];
/// "Whole screen" in bold letters takes 80 points on a Mac.
const ROOM_FOR_WORDS: Pixels = px(86.0);

fn is_only_sound(desk: &Desk, cx: &mut TestAppContext) -> bool {
    chosen(desk, cx, |it| it.kind()) == Kind::OnlySound
}

fn without_microphone() -> There {
    There {
        voice: May::No("No microphone is connected".into()),
        ..there()
    }
}

/// What lies over the screen besides the bar.
fn drawn(cx: &mut VisualTestContext) -> Vec<&'static str> {
    let all = ["area", "size", "dark", "number 1", "number 2"];
    let all = all.into_iter().filter(|it| cx.debug_bounds(it).is_some());
    all.collect()
}

/// The button of the mouse is still down after it.
fn double_click(cx: &mut VisualTestContext, position: Point<Pixels>) {
    cx.simulate_click(position, Modifiers::none());
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position,
        click_count: 2,
        ..MouseDownEvent::default()
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_mouse_alone_records_only_sound(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    let window = &mut over(0, cx);
    assert!(window.debug_bounds("Only sound").is_none(), "no picture");
    click(window, "Video");
    let places = KINDS.map(|name| window.debug_bounds(name).unwrap());
    for (left, right) in places.iter().zip(&places[1..]) {
        assert!(left.right() < right.left(), "in this order");
        assert_eq!((left.top(), left.size), (right.top(), right.size));
    }
    click(window, "My voice");
    click(window, "Only sound");
    assert!(is_only_sound(&desk, window));
    for name in ["Camera", "Pointer"] {
        assert!(window.debug_bounds(name).is_none(), "{name}");
    }
    assert_eq!(is_on(&desk, window), BOTH, "as they were");
    click(window, "Sound of the computer");
    assert_eq!(is_on(&desk, window), [Source::Voice]);
    click(window, "Start");
    let record = recorded(&desk).remove(0);
    assert_eq!(record.what, film::What::OnlySound);
    let only_voice = With {
        my_voice: true,
        computer: false,
        camera: false,
        pointer: false,
    };
    assert_eq!((record.with, record.wait), (only_voice, COUNTDOWN));
    assert!(areas(cx).is_empty() && took(&desk).is_empty());
}

#[gpui::test]
fn everything_about_it_can_be_said(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    desk.hears("only sound", cx);
    assert!(
        is_only_sound(&desk, cx),
        "whoever wants it wants no picture"
    );
    assert_eq!(is_on(&desk, cx), [Source::Computer]);
    desk.hears("only my voice", cx);
    assert_eq!(is_on(&desk, cx), [Source::Voice]);
    desk.hears("with the camera", cx);
    let line = desk.line(cx);
    assert!(
        line.contains("“the whole screen with the camera”"),
        "{line}"
    );
    assert!(is_only_sound(&desk, cx));
    desk.hears("bigger", cx);
    let line = desk.line(cx);
    assert!(!line.contains("Nothing is chosen"), "{line}");
    desk.hears("window one", cx);
    assert_eq!(area(&desk, cx), Some([100.0, 60.0, 600.0, 500.0]));
    desk.hears("undo", cx);
    assert!(is_only_sound(&desk, cx));
    desk.hears("make it a picture", cx);
    assert_eq!(area(&desk, cx), None);
    desk.hears("என் குரல் மட்டும்", cx);
    assert!(is_only_sound(&desk, cx));
    desk.hears("start", cx);
    let record = recorded(&desk).remove(0);
    assert_eq!(record.what, film::What::OnlySound);
    assert!(record.with.my_voice && !record.with.computer);
}

/// The sentence that begins one without the bar means the same with it.
#[gpui::test]
fn record_only_my_voice_begins_at_once(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    desk.hears("window one", cx);
    desk.hears("record only my voice in ten seconds", cx);
    let record = recorded(&desk).remove(0);
    assert_eq!(record.what, film::What::OnlySound);
    assert!(record.with.my_voice && !record.with.computer);
    assert_eq!(record.wait, Duration::from_secs(10));
    assert!(areas(cx).is_empty());
}

/// Without the bar it means both, and here the bar is gone before anybody could see its switches.
#[gpui::test]
fn record_only_sound_records_both(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    desk.hears("record only sound", cx);
    let record = recorded(&desk).remove(0);
    assert_eq!(record.what, film::What::OnlySound);
    assert!(record.with.my_voice && record.with.computer);
    wants_video(&desk, by_hand(), cx);
    desk.hears("without my voice", cx);
    desk.hears("record only sound", cx);
    let record = recorded(&desk).remove(0);
    assert!(!record.with.my_voice && record.with.computer);
}

#[gpui::test]
fn whoever_says_cancel_as_well_records_nothing(cx: &mut TestAppContext) {
    let desk = desk(cx);
    for text in [
        "record only my voice, cancel",
        "record only my voice and stop",
        "only my voice, start, cancel",
        "record this, cancel",
    ] {
        wants_video(&desk, by_hand(), cx);
        desk.hears("window one", cx);
        desk.hears(text, cx);
        assert!(!is_open(&desk, cx), "{text}");
        assert!(recorded(&desk).is_empty(), "{text}");
    }
    // A name with something behind it is no name.
    wants_video(&desk, by_hand(), cx);
    desk.hears("only my voice", cx);
    desk.hears("call this my voice note", cx);
    for text in ["record my voice note, cancel", "use my voice note and stop"] {
        desk.hears(text, cx);
        assert!(recorded(&desk).is_empty(), "{text}");
    }
}

/// "Just" is often only a small word, and "the computer" can mean its screen.
#[gpui::test]
fn just_record_the_computer_keeps_the_picture(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    desk.hears("window one", cx);
    for text in ["just record the computer", "just record the sound"] {
        desk.hears(text, cx);
        assert!(is_open(&desk, cx) && recorded(&desk).is_empty(), "{text}");
        assert_eq!(chosen(&desk, cx, |it| it.kind()), Kind::Window, "{text}");
        assert_eq!(is_on(&desk, cx), [Source::Computer, Source::Pointer]);
    }
}

#[gpui::test]
fn the_microphone_stays_off_if_the_person_turns_it_off(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    desk.hears("without sound", cx);
    desk.hears("without my voice, only sound, start", cx);
    let record = recorded(&desk).remove(0);
    assert_eq!(record.what, film::What::OnlySound);
    assert!(!record.with.my_voice && record.with.computer);
    wants_video(&desk, by_hand(), cx);
    for text in ["without sound", "only sound", "window one"] {
        desk.hears(text, cx);
    }
    desk.hears("without my voice", cx);
    desk.hears("undo", cx);
    assert!(is_only_sound(&desk, cx));
    assert_eq!(is_on(&desk, cx), [Source::Computer]);
    desk.hears("start", cx);
    assert!(!recorded(&desk)[0].with.my_voice);
}

/// Somebody opens a file below the window that nobody sees.
#[gpui::test]
fn a_double_click_starts_no_video_of_what_lies_there(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    let window = &mut over(0, cx);
    click(window, "Only sound");
    double_click(window, at(1200.0, 700.0));
    assert!(recorded(&desk).is_empty() && is_open(&desk, window));
    window.simulate_mouse_up(at(1200.0, 700.0), MouseButton::Left, Modifiers::none());
    assert_eq!(chosen(&desk, window, |it| it.kind()), Kind::Window);
    double_click(window, at(1200.0, 700.0));
    assert_eq!(recorded(&desk)[0].what, film::What::Window(12));
}

#[gpui::test]
fn nothing_lies_over_the_screen(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    let window = &mut over(0, cx);
    assert_eq!(drawn(window), ["dark", "number 1", "number 2"]);
    desk.hears("window one", window);
    assert!(drawn(window).contains(&"area"));
    click(window, "Only sound");
    assert_eq!(drawn(window), [""; 0]);
    // Nor does a window light up as if it were recorded.
    window.simulate_mouse_move(at(1200.0, 700.0), None, Modifiers::none());
    assert_eq!(drawn(window), [""; 0]);
    window.simulate_click(at(1200.0, 700.0), Modifiers::none());
    assert_eq!(chosen(&desk, window, |it| it.kind()), Kind::Window);
    assert_eq!(
        is_on(&desk, window),
        [Source::Computer, Source::Pointer],
        "as before"
    );
    click(window, "Only sound");
    drag(window, at(200.0, 100.0), at(600.0, 400.0), FREELY);
    assert_eq!(area(&desk, window), Some([200.0, 100.0, 400.0, 300.0]));
    assert!(drawn(window).contains(&"dark"));
}

/// The voice comes while the button of the mouse is still down.
#[gpui::test]
fn it_can_be_said_in_the_middle_of_drawing(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    let window = &mut over(0, cx);
    let hand = Modifiers::none();
    window.simulate_mouse_down(at(900.0, 30.0), MouseButton::Left, hand);
    window.simulate_mouse_move(at(1300.0, 150.0), MouseButton::Left, hand);
    desk.hears("only sound", window);
    window.simulate_mouse_move(at(1310.0, 160.0), MouseButton::Left, hand);
    window.simulate_mouse_up(at(1310.0, 160.0), MouseButton::Left, hand);
    assert!(is_only_sound(&desk, window));
    assert_eq!(drawn(window), [""; 0]);
}

#[gpui::test]
fn nothing_starts_if_nothing_would_be_heard(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    let window = &mut over(0, cx);
    click(window, "Only sound");
    click(window, "Sound of the computer");
    assert_eq!(is_on(&desk, window), []);
    click(window, "Start");
    assert!(desk.line(window).contains("“my voice”"), "what to do");
    desk.hears("keep this as my voice note", window);
    assert!(desk.line(window).contains("“my voice”"), "no use of it");
    window.simulate_keystrokes("enter");
    assert!(recorded(&desk).is_empty());
    assert!(is_open(&desk, window));
    desk.hears("my voice", window);
    window.simulate_keystrokes("enter");
    assert_eq!(recorded(&desk)[0].what, film::What::OnlySound);
}

#[gpui::test]
fn a_device_that_is_missing_leaves_the_other_sound(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    *desk.films.there.lock().unwrap() = Some(without_microphone());
    let window = &mut over(0, cx);
    desk.hears("without sound", window);
    click(window, "Only sound");
    assert_eq!(desk.line(window), "No microphone is connected");
    assert_eq!(is_on(&desk, window), [Source::Computer]);
    click(window, "Start");
    assert_eq!(recorded(&desk)[0].what, film::What::OnlySound);
}

/// Then it would record nothing, as if both were off.
#[gpui::test]
fn without_any_device_it_says_why(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    *desk.films.there.lock().unwrap() = Some(without_microphone());
    desk.hears("only my voice", cx);
    assert_eq!(desk.line(cx), "No microphone is connected");
    desk.hears("window nine", cx);
    desk.hears("start", cx);
    assert_eq!(desk.line(cx), "No microphone is connected");
    assert!(recorded(&desk).is_empty() && is_open(&desk, cx));
    *desk.films.there.lock().unwrap() = Some(There {
        computer: May::No("Allow it in the settings".into()),
        ..without_microphone()
    });
    desk.hears("with the sound of the computer", cx);
    assert_eq!(desk.line(cx), "Allow it in the settings");
    desk.hears("start", cx);
    let both = "No microphone is connected. Allow it in the settings";
    assert_eq!(desk.line(cx), both);
    assert!(recorded(&desk).is_empty());
    // Somebody has connected one meanwhile.
    *desk.films.there.lock().unwrap() = Some(there());
    desk.hears("start", cx);
    assert_eq!(recorded(&desk)[0].what, film::What::OnlySound);
}

/// Nobody can see it then, and nobody needs to.
#[gpui::test]
fn it_needs_neither_the_screen_nor_the_camera(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    *desk.films.there.lock().unwrap() = Some(There {
        screen: May::No("Allow it in the settings".into()),
        camera: May::AsksFirst,
        ..there()
    });
    desk.hears("only the sound of the computer", cx);
    desk.hears("start", cx);
    assert_eq!(recorded(&desk)[0].what, film::What::OnlySound);
    assert!(desk.films.answers(there()).is_empty(), "no camera");
}

#[gpui::test]
fn the_system_asks_for_the_microphone_when_it_goes_on_by_itself(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    let asks = There {
        voice: May::AsksFirst,
        ..there()
    };
    *desk.films.there.lock().unwrap() = Some(asks);
    desk.hears("without sound", cx);
    desk.hears("only sound", cx);
    let refused = There {
        voice: May::No("Allow it in the settings".into()),
        ..there()
    };
    assert_eq!(desk.films.answers(refused), [Source::Voice]);
    cx.run_until_parked();
    assert_eq!(desk.line(cx), "Allow it in the settings");
    assert_eq!(is_on(&desk, cx), [Source::Computer]);
}

#[gpui::test]
fn a_voice_note_is_kept_and_used_again(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    desk.hears("only my voice", cx);
    desk.hears("call this my voice note", cx);
    assert_eq!(desk.line(cx), "Kept as “voice note”");
    let home = desk.studio.read_with(cx, |it, _| it.preferences.clone());
    let kept = home.read_with(cx, |it, _| it.settings().presets.all().to_vec());
    assert_eq!(kept[0].way.what, preset::What::OnlySound);
    desk.hears("window one with the camera", cx);
    desk.hears("use my voice note", cx);
    assert!(is_only_sound(&desk, cx) && is_open(&desk, cx));
    assert_eq!(is_on(&desk, cx), [Source::Voice]);
    let window = &mut over(0, cx);
    click(window, "Window");
    click(window, "Sound of the computer");
    click(window, "Presets");
    click(window, "My voice note");
    assert!(is_only_sound(&desk, window));
    assert_eq!(is_on(&desk, window), [Source::Voice]);
    click(window, "Picture");
    assert!(window.debug_bounds("Presets").is_none(), "not for pictures");
    desk.hears("record my voice note", window);
    let record = recorded(&desk).remove(0);
    assert_eq!(record.what, film::What::OnlySound);
    assert!(record.with.my_voice && !record.with.computer);
}

#[gpui::test]
fn whoever_forgets_it_hears_nothing_of_an_area(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    desk.hears("only sound", cx);
    after(STAY, cx);
    assert!(!is_open(&desk, cx));
    assert_eq!(desk.line(cx), NOT_STARTED);
    wants_video(&desk, by_hand(), cx);
    desk.hears("only sound", cx);
    SCREENS.set(vec![display((0.0, 0.0), (1920.0, 1080.0), 1.0)]);
    after(LOOK_AGAIN, cx);
    assert!(!is_open(&desk, cx));
    assert_eq!(desk.line(cx), OTHER_SCREENS_SOUND);
    assert!(recorded(&desk).is_empty());
}

#[gpui::test]
fn a_screen_reader_says_what_the_button_is_and_whether_it_is_chosen(cx: &mut TestAppContext) {
    let desk = desk(cx);
    wants_video(&desk, by_hand(), cx);
    let window = &mut over(0, cx);
    window.simulate_accessibility_activation();
    let button = |window: &mut VisualTestContext| {
        window.update(|window, _| window.refresh());
        window.run_until_parked();
        let tree = window.update(|window, _| window.debug_a11y_tree_json());
        let tree = tree.expect("a screen reader is there");
        let at = tree.find("\"Only sound\"").expect("it has its name");
        let from = tree[..at].rfind('{').unwrap();
        tree[from..at + tree[at..].find('}').unwrap()].to_owned()
    };
    let before = button(window);
    assert!(before.contains("Button"), "{before}");
    click(window, "Only sound");
    let now = button(window);
    assert_ne!(before, now, "it says that it is chosen");
}

/// "Picture", "Video", and then the four of a video.
#[gpui::test]
fn the_keys_alone_reach_the_button(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    let window = &mut over(0, cx);
    window.simulate_keystrokes("tab tab tab tab tab tab enter");
    // A button counts when its key comes up again.
    let keystroke = Keystroke::parse("enter").unwrap();
    window.simulate_event(gpui::KeyUpEvent { keystroke });
    assert!(is_only_sound(&desk, window));
    assert!(is_open(&desk, window), "Return was for the button");
}

/// 1366 x 768 pixels at 100, 150 and 200 percent, and what a Mac has at least. No text lies over another one.
#[gpui::test]
fn the_bar_fits_on_every_display(cx: &mut TestAppContext) {
    let desk = desk(cx);
    for (width, height, scale) in [
        (1366.0, 768.0, 1.0),
        (1366.0, 768.0, 1.5),
        (1366.0, 768.0, 2.0),
        (1280.0, 720.0, 1.0),
    ] {
        SCREENS.set(vec![display((0.0, 0.0), (width, height), scale)]);
        desk.pictures.shown.lock().unwrap().displays[0] = taking::Display {
            place: Place {
                width: width / scale,
                height: height / scale,
                ..Place::default()
            },
            scale,
        };
        wants_video(&desk, by_hand(), cx);
        desk.hears("only sound", cx);
        desk.hears("keep this as my note for everybody in the second year", cx);
        let window = &mut over(0, cx);
        let bar = window.debug_bounds("bar for taking").unwrap();
        for name in KINDS {
            let width = window.debug_bounds(name).unwrap().size.width;
            assert!(width >= ROOM_FOR_WORDS, "{name} at {scale}: {width}");
        }
        let mut names = vec!["Picture", "Video"];
        names.extend(KINDS);
        names.push("Start");
        for row in [
            &names[..],
            &["My voice", "Sound of the computer", "Presets"],
        ] {
            let places = row.iter().map(|name| window.debug_bounds(name).unwrap());
            let places: Vec<_> = places.collect();
            let is_in = places.iter().all(|it| {
                bar.left() < it.left() && it.right() < bar.right() && it.bottom() < bar.bottom()
            });
            assert!(is_in, "{width} at {scale}: {places:?} on {bar:?}");
            for (name, pair) in row.iter().zip(places.windows(2)) {
                assert!(
                    pair[0].right() <= pair[1].left(),
                    "{name} at {scale}: {pair:?}"
                );
            }
        }
        desk.hears("cancel", cx);
    }
}
