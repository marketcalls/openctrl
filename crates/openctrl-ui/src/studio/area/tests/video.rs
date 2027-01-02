//! The same area for a video, and what is recorded with it.

use super::*;
use crate::engine::AboutVideo;
use crate::studio::tests::films::there;
use crate::studio::{May, There};
use openctrl_core::film::{self, COUNTDOWN, Record, Source, With};
use openctrl_core::preset::{self, Way};

const ALL: [&str; 4] = ["My voice", "Sound of the computer", "Camera", "Pointer"];

pub(super) fn by_hand() -> Record {
    Record::of(film::What::AreaByHand)
}

pub(super) fn wants_video(desk: &Desk, record: Record, cx: &mut TestAppContext) {
    desk.says("record an area", cx);
    desk.engine_shows(Scene::Studio(ForStudio::ChooseAreaOfVideo(record)), cx);
}

pub(super) fn chooses_video(cx: &mut TestAppContext) -> Desk {
    let desk = desk(cx);
    wants_video(&desk, by_hand(), cx);
    assert!(is_open(&desk, cx), "{:?}", desk.shown(cx));
    desk
}

/// What the engine was asked to record.
pub(super) fn recorded(desk: &Desk) -> Vec<Record> {
    let videos = desk.engine.videos.take().into_iter();
    let records = videos.map(|about| match about {
        AboutVideo::Record(record) => record,
        other => panic!("{other:?}"),
    });
    records.collect()
}

/// The switches that are on.
pub(super) fn is_on(desk: &Desk, cx: &mut TestAppContext) -> Vec<Source> {
    let all = [
        Source::Voice,
        Source::Computer,
        Source::Camera,
        Source::Pointer,
    ];
    desk.studio.read_with(cx, |studio, cx| {
        let open = studio.area.open.as_ref().unwrap();
        let chooser = open.chooser.as_ref().unwrap().read(cx);
        let on = all.into_iter().filter(|it| chooser.records_with(*it));
        on.collect()
    })
}

fn has_camera(camera: May) -> There {
    There { camera, ..there() }
}

/// The sign and the recorder come after the last of them.
#[gpui::test]
fn the_dark_windows_are_gone_before_it_records(cx: &mut TestAppContext) {
    let desk = desk(cx);
    let with_voice = With {
        my_voice: true,
        ..With::default()
    };
    let record = Record {
        with: with_voice,
        ..by_hand()
    };
    wants_video(&desk, record, cx);
    assert!(recorded(&desk).is_empty(), "nothing begins by itself");
    desk.hears("window two", cx);
    let (engine, early) = (desk.engine.clone(), Rc::new(Cell::new(0)));
    let seen = early.clone();
    let _watches = cx.update(|cx| {
        cx.on_window_closed(move |_, _| seen.set(seen.get() + engine.videos.borrow().len()))
    });
    desk.hears("start", cx);
    assert!(areas(cx).is_empty());
    assert_eq!(early.get(), 0, "the dark window would be in the video");
    let record = recorded(&desk).remove(0);
    assert_eq!(record.what, film::What::Window(12));
    assert_eq!((record.with, record.wait), (with_voice, COUNTDOWN));
    assert!(took(&desk).is_empty());
}

#[gpui::test]
fn everything_about_a_video_can_be_said(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    *desk.films.there.lock().unwrap() = Some(has_camera(May::Yes));
    desk.hears("window one", cx);
    desk.hears("make it a video", cx);
    assert_eq!(chosen(&desk, cx, |it| it.kind()), Kind::Window);
    assert_eq!(is_on(&desk, cx), [Source::Computer, Source::Pointer]);
    desk.hears("with my voice and the camera", cx);
    desk.hears("without the pointer", cx);
    let now = [Source::Voice, Source::Computer, Source::Camera];
    assert_eq!(is_on(&desk, cx), now);
    desk.hears("without the camera", cx);
    desk.hears("गाना", cx);
    assert!(desk.line(cx).contains("start"), "{}", desk.line(cx));
    desk.hears("make it a picture", cx);
    desk.hears("make it a video", cx);
    assert_eq!(is_on(&desk, cx), [Source::Voice, Source::Computer]);
    desk.hears("the left half", cx);
    desk.hears("शुरू करो", cx);
    let record = recorded(&desk).remove(0);
    assert!(matches!(record.what, film::What::Area(at) if at.width == 720.0));
    assert!(record.with.my_voice && !record.with.camera && !record.with.pointer);
}

#[gpui::test]
fn the_mouse_alone_is_enough(cx: &mut TestAppContext) {
    let desk = chooses(cx);
    *desk.films.there.lock().unwrap() = Some(has_camera(May::Yes));
    let window = &mut over(0, cx);
    for name in ALL.into_iter().take(3) {
        assert!(window.debug_bounds(name).is_none(), "{name}");
    }
    click(window, "Video");
    for name in ["Long page", "Words", "Take it", "How long to wait"] {
        assert!(window.debug_bounds(name).is_none(), "{name}");
    }
    click(window, "My voice");
    click(window, "Camera");
    click(window, "Pointer");
    click(window, "Window");
    let now = [Source::Voice, Source::Computer, Source::Camera];
    assert_eq!(is_on(&desk, window), now);
    click(window, "Start");
    let record = recorded(&desk).remove(0);
    assert_eq!(record.what, film::What::Window(11));
    assert!(record.with.my_voice && record.with.camera && !record.with.pointer);
    // And back to a picture, which has all its ways.
    wants_video(&desk, by_hand(), cx);
    let window = &mut over(0, cx);
    click(window, "Picture");
    click(window, "Long page");
    click(window, "Take it");
    assert_eq!(took(&desk).len(), 1);
    assert!(recorded(&desk).is_empty());
}

#[gpui::test]
fn return_and_a_double_click_start_it(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    let window = &mut over(0, cx);
    window.simulate_keystrokes("enter");
    assert!(recorded(&desk).is_empty(), "nothing is chosen yet");
    assert!(desk.line(window).contains("window one"), "what to do");
    desk.hears("window one", window);
    window.simulate_keystrokes("enter");
    assert_eq!(recorded(&desk)[0].what, film::What::Window(11));
    wants_video(&desk, by_hand(), cx);
    let window = &mut over(0, cx);
    window.simulate_click(at(1200.0, 700.0), Modifiers::none());
    window.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at(1200.0, 700.0),
        click_count: 2,
        ..MouseDownEvent::default()
    });
    window.run_until_parked();
    assert_eq!(recorded(&desk)[0].what, film::What::Window(12));
    assert!(areas(cx).is_empty());
}

/// Whoever wants it hears why it does not work, and everything else goes on.
#[gpui::test]
fn what_is_not_there_says_why(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    let window = &mut over(0, cx);
    click(window, "Camera");
    assert_eq!(desk.line(window), "No camera is connected");
    assert_eq!(is_on(&desk, window), [Source::Computer, Source::Pointer]);
    desk.hears("window two with the camera", window);
    assert_eq!(desk.line(window), "No camera is connected");
    assert_eq!(area(&desk, window), Some([500.0, 200.0, 800.0, 640.0]));
    // Somebody has connected one meanwhile.
    *desk.films.there.lock().unwrap() = Some(has_camera(May::Yes));
    click(window, "Camera");
    assert!(is_on(&desk, window).contains(&Source::Camera));
    *desk.films.there.lock().unwrap() = Some(There {
        voice: May::No("No microphone is connected".into()),
        ..there()
    });
    desk.hears("with my voice", cx);
    assert_eq!(desk.line(cx), "No microphone is connected");
    desk.hears("with my voice and the camera", cx);
    let both = "No microphone is connected. No camera is connected";
    assert_eq!(desk.line(cx), both);
}

/// A screen that may not be recorded has nothing else to choose either.
#[gpui::test]
fn without_the_screen_nothing_starts(cx: &mut TestAppContext) {
    let desk = desk(cx);
    *desk.films.there.lock().unwrap() = Some(There {
        screen: May::No("Allow it in the settings".into()),
        ..there()
    });
    wants_video(&desk, by_hand(), cx);
    desk.hears("window one", cx);
    desk.hears("start", cx);
    assert_eq!(desk.line(cx), "Allow it in the settings");
    assert!(recorded(&desk).is_empty());
    assert!(is_open(&desk, cx));
}

/// Right when it is chosen, and never in the middle of a recording.
#[gpui::test]
fn the_system_asks_for_the_camera_before_it_records(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    *desk.films.there.lock().unwrap() = Some(has_camera(May::AsksFirst));
    desk.hears("window one with the camera", cx);
    after(STAY * 2, cx);
    assert!(
        is_open(&desk, cx),
        "the question of the system can take long"
    );
    desk.hears("start", cx);
    assert!(recorded(&desk).is_empty(), "not before the answer");
    assert_eq!(
        desk.films.answers(has_camera(May::Yes)),
        [Source::Camera],
        "once"
    );
    cx.run_until_parked();
    assert!(recorded(&desk).remove(0).with.camera);
}

#[gpui::test]
fn a_camera_that_is_refused_is_off_and_says_where_to_change_it(cx: &mut TestAppContext) {
    let desk = desk(cx);
    *desk.films.there.lock().unwrap() = Some(has_camera(May::AsksFirst));
    // They have said it before the screen was dark.
    let mut record = by_hand();
    record.with.camera = true;
    wants_video(&desk, record, cx);
    let refused = May::No("Allow it in the settings".into());
    assert_eq!(desk.films.answers(has_camera(refused)), [Source::Camera]);
    cx.run_until_parked();
    assert_eq!(desk.line(cx), "Allow it in the settings");
    assert!(!is_on(&desk, cx).contains(&Source::Camera));
    desk.hears("cancel", cx);
    assert!(areas(cx).is_empty());
    assert!(recorded(&desk).is_empty());
}

/// Nobody is there any more when the answer comes.
#[gpui::test]
fn who_leaves_is_asked_nothing_more(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    *desk.films.there.lock().unwrap() = Some(has_camera(May::AsksFirst));
    desk.hears("window one with the camera", cx);
    desk.hears("start", cx);
    desk.hears("cancel", cx);
    desk.films.answers(has_camera(May::Yes));
    cx.run_until_parked();
    assert!(recorded(&desk).is_empty());
    assert!(!is_open(&desk, cx));
}

fn keeps_ways(desk: &Desk, cx: &mut TestAppContext) {
    let home = desk.studio.read_with(cx, |it, _| it.preferences.clone());
    let lesson = Way {
        what: preset::What::VideoOfWindow,
        my_voice: true,
        ..Way::default()
    };
    home.update(cx, |home, cx| {
        let keep = |settings: &mut openctrl_core::settings::Settings| {
            settings.presets.keep("lesson video", lesson).unwrap();
            settings.presets.keep("report", Way::default()).unwrap();
        };
        home.change(keep, cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_way_of_their_own_can_be_chosen_and_kept(cx: &mut TestAppContext) {
    let desk = desk(cx);
    keeps_ways(&desk, cx);
    wants_video(&desk, by_hand(), cx);
    let window = &mut over(0, cx);
    click(window, "Presets");
    assert!(window.debug_bounds("My report").is_none(), "for pictures");
    click(window, "My lesson video");
    assert!(is_on(&desk, window).contains(&Source::Voice));
    assert_eq!(chosen(&desk, window, |it| it.kind()), Kind::Window);
    desk.hears("without my voice", window);
    desk.hears("keep this as my silent video", window);
    let home = desk
        .studio
        .read_with(window, |it, _| it.preferences.clone());
    let kept = home.read_with(window, |it, _| it.settings().presets.all().to_vec());
    let silent = kept.iter().find(|it| it.name.contains("silent")).unwrap();
    assert!(silent.way.what.is_video() && !silent.way.my_voice);
    // From a picture, its name is enough for both: what it is, and that it begins.
    desk.hears("make it a picture", window);
    desk.hears("window one", window);
    desk.hears("record my lesson video", window);
    let record = recorded(&desk).remove(0);
    assert!(record.with.my_voice);
}

#[gpui::test]
fn what_it_says_is_about_a_video(cx: &mut TestAppContext) {
    let desk = chooses_video(cx);
    after(STAY, cx);
    assert!(!is_open(&desk, cx));
    let line = desk.line(cx);
    assert!(!line.contains("picture"), "{line}");
    wants_video(&desk, by_hand(), cx);
    SCREENS.set(vec![display((0.0, 0.0), (1920.0, 1080.0), 1.0)]);
    after(LOOK_AGAIN, cx);
    let line = desk.line(cx);
    assert!(line.contains("record an area"), "{line}");
}

/// Such as 1366 x 768 pixels at twice the size. Everything that can be pressed is on the bar.
#[gpui::test]
fn on_a_narrow_display_every_button_is_there(cx: &mut TestAppContext) {
    let desk = desk(cx);
    SCREENS.set(vec![display((0.0, 0.0), (683.0, 384.0), 1.0)]);
    desk.pictures.shown.lock().unwrap().displays[0].place = Place {
        width: 683.0,
        height: 384.0,
        ..Place::default()
    };
    keeps_ways(&desk, cx);
    wants_video(&desk, by_hand(), cx);
    desk.hears("keep this as my video for everybody in the second year", cx);
    let window = &mut over(0, cx);
    let fits = |names: &[&'static str], window: &mut VisualTestContext| {
        let bar = window.debug_bounds("bar for taking").unwrap();
        for name in names {
            let button = window.debug_bounds(name).unwrap();
            let is_in = bar.left() < button.left() && button.right() < bar.right();
            assert!(is_in, "{name}: {button:?} on {bar:?}");
        }
    };
    fits(
        &["Picture", "Video", "Area", "Whole screen", "Start"],
        window,
    );
    fits(&ALL, window);
    fits(&["Presets"], window);
    click(window, "Picture");
    fits(&["Long page", "Words", "Take it", "Pointer"], window);
}
