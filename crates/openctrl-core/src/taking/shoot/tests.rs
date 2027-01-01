use super::super::stage::{Stage, app, control, place};
use super::super::{Display, Then, last_area};
use super::*;
use crate::screen::{Role, Unreadable, WindowId, Word};
use std::sync::{MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

fn names(taken: &Taken) -> Vec<&str> {
    taken.seen.iter().map(|it| it.name.as_str()).collect()
}

/// Which windows one sees in it. Each has its number as its color.
fn windows_in(taken: &Taken) -> Vec<u8> {
    colors(&taken.rgba)
}

fn colors(rgba: &[u8]) -> Vec<u8> {
    let mut all: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|it| it[0]).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// One picture of each display, or one of all of them, as they go into files without anybody having seen them.
fn screenshots(stage: &Stage, apart: bool, hidden: &[&str]) -> Result<Vec<Vec<u8>>, Trouble> {
    let rules = Rules {
        hidden: hidden.iter().map(ToString::to_string).collect(),
        agent: None,
    };
    let (mut desktop, mut camera) = (stage.clone(), stage.clone());
    let look = || desktop.look(false);
    let shots = super::screenshots(apart, &rules, &stage.signal, &mut camera, look)?;
    Ok(shots.iter().map(|it| colors(&it.rgba)).collect())
}

fn why(found: Result<Taken, NotTaken>) -> String {
    match found {
        Err(NotTaken::Refused(why) | NotTaken::Trouble(Trouble::Failed(why))) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_window_in_front_with_everything_in_it() {
    for scale in SCALES {
        let taken = Stage::new(scale).take(What::Front).unwrap();
        let pixels = |points: f32| (points * scale).round() as u32;
        assert_eq!((taken.width, taken.height), (pixels(300.0), pixels(200.0)));
        assert_eq!(taken.rgba.len() as u32, taken.width * taken.height * 4);
        assert_eq!(taken.scale, scale);
        assert_eq!(taken.place, place(100.0, 100.0, 300.0, 200.0));
        assert_eq!(windows_in(&taken), [1]);
        assert_eq!((&*taken.app, &*taken.title), ("Notes", "Notes window"));
        assert_eq!(names(&taken), ["Save", "Cancel", "Title", "Shared"]);
        let save = taken.area_of(&taken.seen[0]);
        assert_eq!(
            (save.x, save.y, save.width, save.height),
            (10.0 * scale, 10.0 * scale, 60.0 * scale, 20.0 * scale)
        );
        assert_eq!(taken.incomplete, None);
    }
}

/// What is scrolled out of sight or hangs out over the edge has a place, too.
#[test]
fn names_are_cut_to_what_the_picture_shows() {
    let stage = Stage::new(2.0);
    stage.world().controls.extend([
        control(5, Role::Link, "Half", place(380.0, 120.0, 60.0, 20.0)),
        control(6, Role::Link, "Far below", place(110.0, 900.0, 60.0, 20.0)),
        control(7, Role::Button, "", place(110.0, 220.0, 20.0, 20.0)),
        control(8, Role::Button, "No size", place(110.0, 220.0, 0.0, 20.0)),
    ]);
    let taken = stage.take(What::Front).unwrap();
    assert_eq!(names(&taken), ["Save", "Cancel", "Title", "Shared", "Half"]);
    assert_eq!(taken.seen[4].place, place(380.0, 120.0, 20.0, 20.0));
}

#[test]
fn what_is_in_a_field_is_seen_but_nothing_secret() {
    let stage = Stage::new(1.0);
    {
        let mut world = stage.world();
        world.controls[2].value = Some("Shopping\nlist".into());
        let mut pin = control(
            5,
            Role::TextField,
            "Security code",
            place(110.0, 210.0, 90.0, 20.0),
        );
        pin.value = Some("4711".into());
        let mut secret = control(6, Role::PasswordField, "", place(110.0, 240.0, 90.0, 20.0));
        secret.value = Some("open sesame".into()); // no desktop should do that
        world.controls.extend([pin, secret]);
    }
    let taken = stage.take(What::Front).unwrap();
    assert_eq!(
        names(&taken),
        [
            "Save",
            "Cancel",
            "Title",
            "Shopping list",
            "Shared",
            "Security code",
            "Password"
        ]
    );
    assert_eq!(taken.secrets.len(), 2);
}

fn word(text: &str, x: f32, y: f32) -> Word {
    Word {
        text: text.into(),
        place: place(x, y, 40.0, 10.0),
    }
}

/// A game, or a picture of another computer. Its frame has a name at most.
#[test]
fn a_window_that_tells_nothing_is_read() {
    let stage = Stage::new(1.0);
    {
        let mut world = stage.world();
        world.controls.truncate(1);
        let pin = control(5, Role::TextField, "PIN", place(110.0, 200.0, 90.0, 20.0));
        world.controls.push(pin);
        world.words = vec![
            vec![word("New", 120.0, 150.0), word("game", 170.0, 150.0)],
            vec![word("4711", 120.0, 205.0)],
            vec![word("Elsewhere", 700.0, 500.0)],
        ];
    }
    let taken = stage.take(What::Front).unwrap();
    assert_eq!(names(&taken), ["Save", "PIN", "New", "game"]);
    let begins: Vec<_> = taken.seen.iter().map(|it| it.begins_line).collect();
    assert_eq!(begins, [None, None, Some(true), Some(false)]);
    let mut desktop = stage.clone();
    assert_eq!(
        super::super::text_of(&taken, &mut desktop).unwrap(),
        "New game"
    );
    // In a window that tells its names, nothing is guessed.
    let other = Stage::new(1.0);
    other.world().words = vec![vec![word("Save", 120.0, 115.0)]];
    assert_eq!(other.take(What::Front).unwrap().seen.len(), 4);
}

/// Such as a row of a table that somebody drew around.
#[test]
fn a_very_low_picture_can_be_read_too() {
    let mut stage = Stage::new(1.0);
    stage.world().words = vec![vec![word("Our", 120.0, 105.0)]];
    let mut taken = stage.take(What::Front).unwrap();
    (taken.height, taken.place.height) = (12, 12.0);
    taken.rgba.truncate(taken.width as usize * 4 * 12);
    assert_eq!(super::super::text_of(&taken, &mut stage), Ok("Our".into()));
}

#[test]
fn no_window_in_front() {
    let stage = Stage::new(1.0);
    stage.world().windows.clear();
    assert_eq!(why(stage.take(What::Front)), NO_WINDOW);
}

#[test]
fn a_hidden_app_is_in_no_picture() {
    let stage = Stage::new(1.0);
    let hidden = ["com.example.notes"];
    let take = |what: What| stage.take_with(&Take::of(what), &hidden);
    for what in [
        What::Front,
        What::Control("save".into()),
        What::LongPage,
        What::App("Notes".into()),
    ] {
        assert_eq!(why(take(what)), "You hid this app from openctrl.");
    }
    assert!(stage.world().scrolled.is_empty());
    // Of everything else there is one, and nobody hears what was in the window.
    let taken = take(What::Screen).unwrap();
    assert_eq!(windows_in(&taken), [0, 2]);
    assert!(taken.seen.is_empty());
    assert_eq!((&*taken.app, &*taken.title), ("", ""));
}

#[test]
fn password_managers_and_own_windows_are_left_out_of_the_screen() {
    let stage = Stage::new(1.0);
    stage.world().windows[1].app.id = "io.github.marketcalls.openctrl".into();
    let taken = stage.take(What::Screen).unwrap();
    assert_eq!(windows_in(&taken), [0, 1]);
    assert_eq!(taken.place, place(0.0, 0.0, 800.0, 600.0));
    assert_eq!(names(&taken).len(), 4);
    assert_eq!(taken.app, "", "it shows more than one app");
}

/// "Take a screenshot" saves it at once, so nobody sees before what is in it. The same holds as for a picture in the editor.
#[test]
fn a_screenshot_that_is_saved_at_once_shows_nothing_hidden_either() {
    let stage = Stage::new(1.0);
    {
        let mut world = stage.world();
        world.displays = [0.0, 400.0]
            .map(|x| Display {
                place: place(x, 0.0, 400.0, 600.0),
                scale: 1.0,
            })
            .into();
        world.windows[1].address = Some(Ok("https://private.example.com/".into()));
    }
    let take = |apart, hidden: &[&str]| screenshots(&stage, apart, hidden).unwrap();
    assert_eq!(take(true, &[]), [vec![0, 1, 2], vec![0, 2]]);
    assert_eq!(take(true, &["com.example.notes"]), [vec![0, 2], vec![0, 2]]);
    // Its address is known only after a look.
    let page = ["private.example.com"];
    assert_eq!(take(true, &page), [vec![0, 1], vec![0]]);
    assert_eq!(take(false, &page), [[0, 1]]);
    // openctrl itself, as somebody who hid nothing sees it.
    stage.world().windows[0].app.id = "io.github.marketcalls.openctrl".into();
    assert_eq!(take(true, &[]), [vec![0, 2], vec![0, 2]]);
}

#[test]
fn a_screenshot_is_not_saved_after_stop_or_if_nobody_knows_what_is_hidden() {
    let stage = Stage::new(1.0);
    stage.world().look_fails = Some(Trouble::NoAnswer);
    assert_eq!(screenshots(&stage, true, &[]), Ok(vec![vec![0, 1, 2]]));
    let hidden = screenshots(&stage, true, &["private.example.com"]);
    assert_eq!(hidden, Err(Trouble::NoAnswer));
    stage.signal.stop();
    assert_eq!(screenshots(&stage, true, &[]), Err(Trouble::Stopped));
}

/// The address of a page is known only after the window was read. So the picture is taken again without it.
#[test]
fn a_hidden_page_behind_the_others_is_left_out() {
    let stage = Stage::new(1.0);
    let address = Some(Ok("https://private.example.com/".into()));
    stage.world().windows[1].address = address.clone();
    let take = Take::of(What::Screen);
    let taken = stage.take_with(&take, &["private.example.com"]).unwrap();
    assert_eq!(windows_in(&taken), [0, 1]);
    assert_eq!(stage.world().asked.len(), 2);
    // Without anything hidden, once is enough.
    let other = Stage::new(1.0);
    other.world().windows[1].address = address;
    assert_eq!(windows_in(&other.take(What::Screen).unwrap()), [0, 1, 2]);
    assert_eq!(other.world().asked.len(), 1);
    // A page that tells no address may be the hidden one.
    other.world().windows[1].address = Some(Err(Unreadable));
    let taken = other.take_with(&take, &["private.example.com"]).unwrap();
    assert_eq!(windows_in(&taken), [0, 1]);
}

/// Another app was slow, and then the browser was not asked for its page. It may be the hidden one.
#[test]
fn a_browser_that_did_not_answer_in_time_is_left_out_too() {
    let stage = Stage::new(1.0);
    {
        let mut world = stage.world();
        world.windows[1].address = Some(Ok("https://private.example.com/".into()));
        let silent = world.windows[1].app.pid;
        world.silent = vec![silent];
    }
    let hidden = ["private.example.com"];
    let screen = Take::of(What::Screen);
    let taken = stage.take_with(&screen, &hidden).unwrap();
    assert_eq!(windows_in(&taken), [0, 1]);
    let mail = Take::of(What::App("mail".into()));
    let found = why(stage.take_with(&mail, &hidden));
    assert!(found.contains("address"), "{found}");
    // Nobody hid anything, and then half of the screen must not be missing.
    assert_eq!(
        windows_in(&stage.take_with(&screen, &[]).unwrap()),
        [0, 1, 2]
    );
    assert_eq!(windows_in(&stage.take_with(&mail, &[]).unwrap()), [2]);
}

/// A list of bookmarks that a browser opened tells no address. It goes with the page, also if another window of it may be seen.
#[test]
fn what_opened_beside_a_hidden_window_is_left_out_too() {
    let stage = Stage::new(1.0);
    {
        let mut world = stage.world();
        world.windows[1].address = Some(Ok("https://private.example.com/".into()));
        let mut menu = world.windows[1].clone();
        menu.id = WindowId(3);
        menu.address = None;
        menu.title = String::new();
        menu.place = place(600.0, 450.0, 150.0, 120.0);
        world.windows.insert(0, menu);
        world.windows.swap(0, 1);
        world.beside = vec![3];
    }
    let take = Take::of(What::Screen);
    let taken = stage.take_with(&take, &["private.example.com"]).unwrap();
    assert_eq!(windows_in(&taken), [0, 1]);
    assert_eq!(windows_in(&stage.take(What::Screen).unwrap()), [0, 1, 2, 3]);
}

/// On some systems the preview of a print is a window like any other. It shows the page, and tells no address.
#[test]
fn a_dialog_over_a_hidden_page_is_left_out_too() {
    let stage = Stage::new(1.0);
    {
        let mut world = stage.world();
        let other = |id: u64, place: Place, address: Option<&str>| Window {
            id: WindowId(id),
            place,
            address: address.map(|it| Ok(it.into())),
            ..world.windows[1].clone()
        };
        let page = Some("https://private.example.com/");
        let preview = other(3, place(350.0, 250.0, 200.0, 150.0), None);
        let public = other(
            4,
            place(600.0, 400.0, 190.0, 190.0),
            Some("https://example.com/"),
        );
        let downloads = other(5, place(0.0, 400.0, 90.0, 90.0), None);
        let hidden = other(2, world.windows[1].place, page);
        world.windows.truncate(1);
        world.windows.extend([preview, public, downloads, hidden]);
    }
    let take = Take::of(What::Screen);
    let taken = stage.take_with(&take, &["private.example.com"]).unwrap();
    assert_eq!(windows_in(&taken), [0, 1, 4, 5]);
    // The preview is the first window of this app.
    let mail = Take::of(What::App("mail".into()));
    let found = why(stage.take_with(&mail, &["private.example.com"]));
    assert!(found.contains("that you hid"), "{found}");
    assert_eq!(windows_in(&stage.take_with(&mail, &[]).unwrap()), [3]);
}

#[test]
fn a_hidden_window_that_opens_just_then_is_left_out() {
    let stage = Stage::new(1.0);
    let new = |id: u64, name: &str| Window {
        id: WindowId(id),
        app: app(name, 200 + id as u32),
        place: place(500.0, 20.0, 50.0, 50.0),
        ..Window::default()
    };
    stage.world().late = vec![new(7, "Notes"), new(8, "Chess")];
    let take = Take::of(What::Screen);
    let taken = stage.take_with(&take, &["com.example.chess"]).unwrap();
    assert_eq!(windows_in(&taken), [0, 1, 2, 7]);
    // If that goes on and on, no picture is better than one with such a window.
    let stage = Stage::new(1.0);
    stage.world().late = (10..30).map(|it| new(it, "Chess")).collect();
    let found = why(stage.take_with(&take, &["com.example.chess"]));
    assert!(found.contains("Say it again"), "{found}");
}

#[test]
fn a_menu_is_not_the_window_of_its_app() {
    let stage = Stage::new(1.0);
    {
        let mut world = stage.world();
        let mut palette = world.windows[1].clone();
        palette.id = WindowId(3);
        palette.place = place(600.0, 20.0, 80.0, 80.0);
        world.windows.insert(1, palette);
        world.beside = vec![3];
    }
    let mail = || stage.take(What::App("mail".into())).unwrap();
    assert_eq!(windows_in(&mail()), [2]);
    // Some apps have nothing else.
    stage.world().windows.pop();
    assert_eq!(windows_in(&mail()), [3]);
}

#[test]
fn without_a_look_nobody_knows_what_is_hidden() {
    let stage = Stage::new(1.0);
    stage.world().look_fails = Some(Trouble::NoAnswer);
    let take = Take::of(What::Screen);
    let mail = Take::of(What::App("mail".into()));
    for take in [&take, &mail] {
        assert!(stage.take_with(take, &["private.example.com"]).is_err());
        assert!(stage.take_with(take, &[]).is_ok());
    }
    for trouble in [Trouble::Locked, Trouble::Stopped] {
        stage.world().look_fails = Some(trouble.clone());
        assert_eq!(stage.take(What::Screen), Err(trouble.into()));
    }
}

#[test]
fn the_window_of_an_app_behind() {
    let stage = Stage::new(1.5);
    let taken = stage.take(What::App("mail".into())).unwrap();
    assert_eq!(windows_in(&taken), [2]);
    assert_eq!((&*taken.app, &*taken.title), ("Mail", "Mail window"));
    // What is in the window in front is not in this one.
    assert!(taken.seen.is_empty());
    let front = stage.take(What::App("NOTES".into())).unwrap();
    assert_eq!(names(&front).len(), 4);
    assert!(why(stage.take(What::App("calendar".into()))).contains("Open it first"));
    assert!(why(stage.take(What::App(" ".into()))).contains("Open it first"));
}

#[test]
fn between_two_apps_nobody_guesses() {
    let stage = Stage::new(1.0);
    {
        let mut world = stage.world();
        world.windows[0].app = app("Photo Studio", 1);
        world.windows[1].app = app("Sound Studio", 2);
    }
    let found = why(stage.take(What::App("studio".into())));
    assert_eq!(
        found,
        "Photo Studio and Sound Studio are both open. Say the whole name."
    );
    let taken = stage.take(What::App("sound studio".into())).unwrap();
    assert_eq!(windows_in(&taken), [2]);
    // The second window of the same app is no other app.
    stage.world().windows[1].app = app("Photo Studio", 1);
    assert!(stage.take(What::App("studio".into())).is_ok());
}

#[test]
fn one_control_with_a_little_room() {
    for scale in SCALES {
        let taken = Stage::new(scale)
            .take(What::Control("cancel button".into()))
            .unwrap();
        let pixels = |points: f32| (points * scale).round() as u32;
        // At the top there is less room than elsewhere. A half pixel is a whole one.
        assert_eq!(
            (taken.width, taken.height),
            (pixels(92.0), pixels(46.0)),
            "{scale}"
        );
        assert_eq!((taken.place.x, taken.place.y), (164.0, 100.0), "{scale}");
        assert!((taken.place.height - 46.0).abs() < 1.0 / scale, "{scale}");
        assert_eq!(names(&taken), ["Save", "Cancel"]);
        assert_eq!(taken.seen[0].place, place(164.0, 110.0, 6.0, 20.0));
        assert_eq!(taken.app, "Notes");
    }
}

#[test]
fn of_two_controls_the_person_chooses_one() {
    let _one = without_a_last_area();
    let stage = Stage::new(1.0);
    stage.world().controls.extend([
        control(5, Role::Button, "Save", place(110.0, 250.0, 60.0, 20.0)),
        // The text in the first one.
        control(6, Role::Text, "Save", place(115.0, 112.0, 40.0, 15.0)),
    ]);
    let found = stage.take(What::Control("save".into()));
    let Err(NotTaken::Which(all)) = found else {
        panic!("{found:?}");
    };
    let places: Vec<_> = all.iter().map(|it| it.place.y).collect();
    assert_eq!(places, [110.0, 250.0]);
    let chosen = What::Area(with_room(all[1].place));
    let taken = stage.take(chosen).unwrap();
    assert_eq!(taken.place, place(94.0, 234.0, 92.0, 52.0));
    assert!(
        why(stage.take(What::Control("send".into())))
            .contains("nothing called \u{201c}send\u{201d}")
    );
}

#[test]
fn one_display_by_its_number() {
    let stage = Stage::new(1.0);
    let taken = stage.take(What::Display(1)).unwrap();
    assert_eq!(windows_in(&taken), [0, 1, 2]);
    assert_eq!(
        why(stage.take(What::Display(2))),
        "This computer has only one display."
    );
    assert!(stage.take(What::Display(0)).is_err());
}

/// The last area is remembered for the whole app, so only one test at a time takes one.
fn without_a_last_area() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    *LAST_AREA.lock().unwrap_or_else(PoisonError::into_inner) = None;
    one
}

#[test]
fn an_area_and_the_same_again() {
    let _one = without_a_last_area();
    let stage = Stage::new(2.0);
    assert!(why(stage.take(What::LastArea)).contains("take a picture of an area"));
    let area = place(290.0, 190.0, 40.0, 30.0);
    let taken = stage.take(What::Area(area)).unwrap();
    assert_eq!((taken.width, taken.height), (80, 60));
    // It lies over the corner of the window behind, which is why one sees only the front one.
    assert_eq!(windows_in(&taken), [1]);
    assert_eq!(last_area(), Some(area));
    assert_eq!(stage.take(What::LastArea).unwrap().place, area);
    for wrong in [
        place(5000.0, 0.0, 50.0, 50.0),
        place(10.0, 10.0, 0.0, 50.0),
        place(10.0, 10.0, -20.0, 50.0),
        place(f32::NAN, 10.0, 20.0, 50.0),
        place(10.0, 10.0, 20.0, f32::INFINITY),
    ] {
        let found = stage.take(What::Area(wrong));
        assert!(found.is_err(), "{wrong:?}");
    }
    assert_eq!(last_area(), Some(area), "what failed is not remembered");
    assert_eq!(stage.take(What::AreaByHand), Err(NotTaken::ByHand));
    // From a display with one pixel for a point to one with one and a half beside it. Its second corner has the smaller number there.
    stage.world().displays = vec![
        Display {
            place: place(0.0, 0.0, 1920.0, 1080.0),
            scale: 1.0,
        },
        Display {
            place: place(1920.0, 0.0, 1920.0, 1200.0),
            scale: 1.5,
        },
    ];
    let over_both = place(1800.0, 600.0, 240.0, -66.7);
    let _ = stage.take(What::Area(over_both));
    let asked = stage.world().asked.last().unwrap().of;
    assert_eq!(asked, Of::Area(over_both), "the camera knows the pixels");
}

#[test]
fn it_waits_and_can_be_stopped_meanwhile() {
    let stage = Stage::new(1.0);
    let mut take = Take::of(What::Front);
    take.wait = Duration::from_millis(120);
    take.pointer = true;
    let begin = Instant::now();
    assert!(stage.take_with(&take, &[]).is_ok());
    assert!(begin.elapsed() >= take.wait);
    assert!(stage.world().asked[0].pointer);
    assert!(!stage.signal.is_only_watching());
    take.wait = Duration::from_mins(10);
    let signal = stage.signal.clone();
    let stops = thread::spawn(move || {
        // The mouse moves, because the person opens a menu. That stops nothing.
        signal.pause();
        thread::sleep(Duration::from_millis(50));
        signal.stop();
    });
    let taken = stage.take_with(&take, &[]);
    assert_eq!(taken, Err(Trouble::Stopped.into()));
    stops.join().unwrap();
    assert_eq!(stage.world().asked.len(), 1, "no picture after that");
}

#[test]
fn a_menu_that_hangs_out_of_its_window_is_seen_on_the_screen() {
    let stage = Stage::new(1.0);
    let mut item = control(5, Role::MenuItem, "Copy", place(390.0, 290.0, 60.0, 20.0));
    item.in_menu = true;
    stage.world().controls.push(item);
    let taken = stage.take(What::Screen).unwrap();
    assert!(names(&taken).contains(&"Copy"));
    let last = taken.seen.last().unwrap();
    assert_eq!(last.place, place(390.0, 290.0, 60.0, 20.0));
}

/// Two windows of a browser at the same place: nobody knows which one is meant, so both are left out.
#[test]
fn a_window_that_is_not_found_again_takes_all_of_its_app_with_it() {
    let page = Window {
        id: WindowId(77),
        app: app("Browser", 9),
        place: place(1.0, 2.0, 3.0, 4.0),
        address: Some(Ok("https://private.example.com/".into())),
        ..Window::default()
    };
    let shown = |number: u64, pid: u32, at: Place| ShownWindow {
        number,
        app: app("Browser", pid),
        title: String::new(),
        place: at,
        is_beside: false,
    };
    let windows = vec![
        shown(1, 9, place(0.0, 0.0, 50.0, 50.0)),
        shown(2, 9, place(9.0, 0.0, 50.0, 50.0)),
        shown(3, 8, place(0.0, 0.0, 50.0, 50.0)),
    ];
    let look = Look {
        others: vec![page],
        ..Look::default()
    };
    let rules = Rules {
        hidden: vec!["private.example.com".into()],
        agent: None,
    };
    let mut on_screen = Shown {
        windows,
        ..Shown::default()
    };
    assert_eq!(hidden_pages(&rules, &look, &on_screen), [1, 2]);
    on_screen.windows[1].place = place(1.5, 2.0, 3.0, 4.5);
    assert_eq!(hidden_pages(&rules, &look, &on_screen), [2]);
}

/// Such as the symbol of a diary in the menu bar and the panel under it. A browser whose page is hidden keeps its symbol, which shows
/// nothing of the page.
#[test]
fn what_lies_around_the_windows_counts_by_its_app() {
    let shown = |number: u64, name: &str, pid: u32| ShownWindow {
        number,
        app: app(name, pid),
        title: String::new(),
        place: place(0.0, 0.0, 50.0, 50.0),
        is_beside: true,
    };
    let page = Window {
        app: app("Browser", 9),
        place: place(0.0, 0.0, 50.0, 50.0),
        address: Some(Ok("https://private.example.com/".into())),
        ..Window::default()
    };
    let on_screen = Shown {
        windows: vec![ShownWindow {
            is_beside: false,
            ..shown(1, "Browser", 9)
        }],
        around: vec![shown(2, "Diary", 8), shown(3, "Browser", 9)],
        ..Shown::default()
    };
    let look = Look {
        others: vec![page],
        ..Look::default()
    };
    let hides = |what: &str| {
        let rules = Rules {
            hidden: vec![what.into()],
            agent: None,
        };
        hidden(&rules, &on_screen, Some(&look))
    };
    assert_eq!(hides("com.example.diary"), [2]);
    assert_eq!(hides("private.example.com"), [1]);
}

#[test]
fn nothing_of_a_picture_gets_into_a_log() {
    let taken = Stage::new(1.0).take(What::Front).unwrap();
    let said = format!("{taken:?} {:?} {:?}", taken.seen, Then::default());
    assert!(!said.contains("Save") && !said.contains("Notes"), "{said}");
}
