use super::*;
use crate::screen::Running;
use crate::taking::Shown;

const fn at(x: f32, y: f32, width: f32, height: f32) -> Place {
    Place {
        x,
        y,
        width,
        height,
    }
}

fn window(app: &str, title: &str, place: Place) -> ShownWindow {
    ShownWindow {
        number: 0,
        app: Running {
            name: app.into(),
            id: format!("com.example.{app}"),
            pid: 1,
        },
        title: title.into(),
        place,
        is_beside: false,
    }
}

fn mac() -> Screen {
    Screen {
        place: at(0.0, 0.0, 1440.0, 900.0),
        unit: 1.0,
        pixels: 2.0,
    }
}

/// The mail lies over a part of the notes, and a menu over both.
fn shown() -> Shown {
    let menu = ShownWindow {
        is_beside: true,
        ..window("Mail", "", at(200.0, 150.0, 100.0, 50.0))
    };
    Shown {
        displays: Vec::new(),
        windows: vec![
            menu,
            window("Mail", "Our cabin", at(100.0, 100.0, 600.0, 400.0)),
            window("Notes", "Shopping", at(400.0, 300.0, 600.0, 400.0)),
            window(
                "Browser",
                "Lakeside cabins",
                at(1100.0, 500.0, 600.0, 300.0),
            ),
            // Nobody sees it, and the next one is only an edge.
            window("Clock", "", at(150.0, 150.0, 100.0, 100.0)),
            window("Radio", "", at(90.0, 90.0, 300.0, 300.0)),
        ],
        around: Vec::new(),
    }
}

fn by_hand() -> Take {
    Take::of(What::AreaByHand)
}

fn desk() -> Choice {
    Choice::new(vec![mac()], 0, &shown().windows, &by_hand())
}

fn said(choice: &mut Choice, text: &str) -> Done {
    let orders = read(text).unwrap_or_else(|| panic!("{text}"));
    choice.give(&orders)
}

fn area(choice: &Choice) -> Place {
    choice.area().unwrap()
}

#[test]
fn windows_have_numbers_from_the_front_to_the_back() {
    let mut choice = desk();
    assert_eq!(choice.area(), None);
    let numbers = |choice: &Choice| -> Vec<_> {
        let all = choice.numbers().into_iter();
        all.map(|it| (it.number, it.at)).collect()
    };
    // Each stands where its window can be seen.
    assert_eq!(
        numbers(&choice),
        [
            (1, (100.0, 200.0)),
            (2, (400.0, 500.0)),
            (3, (1100.0, 500.0))
        ]
    );
    assert_eq!(said(&mut choice, "window two"), Done::Yes);
    assert_eq!(area(&choice), at(400.0, 300.0, 600.0, 400.0));
    assert_eq!(choice.kind(), Kind::Window);
    assert_eq!(numbers(&choice).len(), 3, "so they can say another one");
    // Only what is on the screen.
    said(&mut choice, "the browser window");
    assert_eq!(area(&choice), at(1100.0, 500.0, 340.0, 300.0));
    said(&mut choice, "from the first to the second window");
    assert_eq!(area(&choice), at(100.0, 100.0, 900.0, 600.0));
    assert!(choice.numbers().is_empty(), "they would be in the way");
    assert_eq!(choice.pixels(), Some((1800, 1200)));
    let Done::No(why) = said(&mut choice, "window nine") else {
        panic!();
    };
    assert!(why.contains('3'), "{why}");
    assert_eq!(area(&choice), at(100.0, 100.0, 900.0, 600.0));
}

#[test]
fn if_several_windows_fit_their_numbers_help() {
    let mut windows = shown().windows;
    windows.push(window("Notes", "Garden", at(10.0, 750.0, 300.0, 100.0)));
    let mut choice = Choice::new(vec![mac()], 0, &windows, &by_hand());
    said(&mut choice, "the left half");
    assert!(choice.numbers().is_empty());
    let Done::No(why) = said(&mut choice, "the notes window") else {
        panic!();
    };
    assert!(
        why.contains("window 2") && why.contains("window 4"),
        "{why}"
    );
    assert_eq!(choice.numbers().len(), 4);
    assert_eq!(area(&choice), at(0.0, 0.0, 720.0, 900.0));
    assert_eq!(said(&mut choice, "the garden window"), Done::Yes);
    assert_eq!(area(&choice), at(10.0, 750.0, 300.0, 100.0));
}

#[test]
fn an_area_changes_step_by_step_and_goes_back() {
    let mut choice = desk();
    assert!(matches!(said(&mut choice, "bigger"), Done::No(_)));
    said(&mut choice, "the left half of window one");
    assert_eq!(area(&choice), at(100.0, 100.0, 300.0, 400.0));
    said(&mut choice, "bigger");
    assert_eq!(area(&choice), at(80.0, 80.0, 340.0, 440.0));
    said(&mut choice, "a little lower");
    assert_eq!(area(&choice), at(80.0, 90.0, 340.0, 440.0));
    said(&mut choice, "a little more");
    assert_eq!(area(&choice), at(80.0, 100.0, 340.0, 440.0));
    said(&mut choice, "more on the left");
    assert_eq!(area(&choice), at(40.0, 100.0, 380.0, 440.0));
    said(&mut choice, "100 pixels wider");
    assert_eq!(area(&choice), at(15.0, 100.0, 430.0, 440.0));
    assert_eq!(choice.pixels(), Some((860, 880)));
    said(&mut choice, "800 by 600");
    assert_eq!(area(&choice), at(30.0, 170.0, 400.0, 300.0));
    for _ in 0..2 {
        assert_eq!(said(&mut choice, "undo"), Done::Yes);
    }
    assert_eq!(area(&choice), at(40.0, 100.0, 380.0, 440.0));
    for _ in 0..5 {
        said(&mut choice, "undo");
    }
    assert_eq!(choice.area(), None);
    assert!(matches!(said(&mut choice, "undo"), Done::No(_)));
}

#[test]
fn an_area_stays_on_the_screen_and_never_vanishes() {
    let mut choice = desk();
    said(&mut choice, "the top left corner");
    for _ in 0..30 {
        said(&mut choice, "much further to the right");
    }
    assert_eq!(area(&choice), at(720.0, 0.0, 720.0, 450.0));
    for _ in 0..30 {
        said(&mut choice, "much smaller");
    }
    let smallest = area(&choice);
    assert!(smallest.width >= 8.0 && smallest.height >= 8.0);
    for _ in 0..60 {
        said(&mut choice, "much bigger");
    }
    assert_eq!(area(&choice), at(0.0, 0.0, 1440.0, 900.0));
    // The side that they do not name stays.
    said(&mut choice, "the middle");
    for _ in 0..30 {
        said(&mut choice, "much less on the left");
    }
    let Place { x, width, .. } = area(&choice);
    assert_eq!((x + width, width), (1080.0, 8.0));
}

/// Half a sentence would change something that nobody has checked.
#[test]
fn all_of_a_sentence_counts_or_nothing_of_it() {
    let mut choice = desk();
    said(&mut choice, "the left half");
    let before = area(&choice);
    assert!(matches!(
        said(&mut choice, "window one, with the pointer, window nine"),
        Done::No(_)
    ));
    assert_eq!(area(&choice), before);
    assert!(!choice.pointer());
    assert_eq!(said(&mut choice, "bigger and a little lower"), Done::Yes);
    said(&mut choice, "undo");
    assert_eq!(area(&choice), before, "one sentence is one step");
}

#[test]
fn the_picture_is_the_one_that_was_chosen() {
    let mut choice = desk();
    assert!(matches!(said(&mut choice, "take it"), Done::No(_)));
    assert!(choice.take().is_err());
    assert_eq!(
        said(
            &mut choice,
            "take the left half with the pointer in five seconds"
        ),
        Done::Takes
    );
    let take = choice.take().unwrap();
    assert_eq!(take.what, What::Area(at(0.0, 0.0, 720.0, 900.0)));
    assert!(take.pointer);
    assert_eq!(take.wait, Duration::from_secs(5));
    assert_eq!(take.then, Then::Edit);
    for (text, what) in [
        ("the whole screen", What::Screen),
        ("screen one", What::Display(1)),
        ("a long page", What::LongPage),
        ("window one", What::Area(at(100.0, 100.0, 600.0, 400.0))),
    ] {
        said(&mut choice, text);
        assert_eq!(choice.take().unwrap().what, what, "{text}");
    }
    assert_eq!(said(&mut choice, "cancel"), Done::Leaves);
}

#[test]
fn only_the_words_is_a_button_and_keeps_the_area() {
    let mut choice = desk();
    said(&mut choice, "the left half");
    said(&mut choice, "then copy it");
    said(&mut choice, "only the words");
    assert_eq!((choice.kind(), choice.then()), (Kind::Words, Then::Words));
    assert_eq!(area(&choice), at(0.0, 0.0, 720.0, 900.0));
    said(&mut choice, "window one");
    assert_eq!(choice.kind(), Kind::Words);
    assert_eq!(choice.take().unwrap().then, Then::Words);
    said(&mut choice, "area");
    assert_eq!((choice.kind(), choice.then()), (Kind::Area, Then::Copy));
    assert_eq!(area(&choice), at(100.0, 100.0, 600.0, 400.0));
    // What was said before the area was chosen.
    let take = Take {
        pointer: true,
        then: Then::Words,
        ..by_hand()
    };
    let choice = Choice::new(vec![mac()], 0, &[], &take);
    assert_eq!((choice.kind(), choice.pointer()), (Kind::Words, true));
}

#[test]
fn a_preset_sets_everything_but_the_area() {
    let mut choice = desk();
    let way = Way {
        what: preset::What::Window,
        pointer: true,
        wait_seconds: 3,
        then: preset::Then::Copy,
        ..Way::default()
    };
    let preset = |name: &str, way: Way| Preset {
        name: name.into(),
        way,
    };
    let report = Order::Preset(preset("report picture", way.clone()));
    assert_eq!(choice.give(&[report]), Done::Yes);
    assert_eq!(choice.preset(), Some("report picture"));
    assert_eq!(choice.kind(), Kind::Window);
    assert_eq!(area(&choice), at(100.0, 100.0, 600.0, 400.0));
    assert_eq!(choice.wait(), Duration::from_secs(3));
    assert_eq!(choice.way(), way);
    said(&mut choice, "window two");
    assert_eq!(choice.preset(), Some("report picture"), "still a window");
    said(&mut choice, "without the pointer");
    assert_eq!(choice.preset(), None);
    choice.is_kept_as("plain picture");
    assert_eq!(choice.preset(), Some("plain picture"));
    // There are none of these yet.
    let video = Way {
        what: preset::What::VideoOfArea,
        ..Way::default()
    };
    let video = Order::Preset(preset("lesson", video));
    assert!(matches!(choice.give(&[video]), Done::No(_)));
}

#[test]
fn the_mouse_draws_moves_and_pulls() {
    let mut choice = Choice::new(vec![mac()], 0, &[], &by_hand());
    choice.press((300.0, 200.0), 1);
    choice.drag((301.0, 202.0), false);
    assert_eq!(choice.area(), None, "the hand was not quite still");
    choice.drag((500.0, 350.0), false);
    choice.release((500.0, 350.0));
    assert_eq!(area(&choice), at(300.0, 200.0, 200.0, 150.0));
    // Also upwards and to the left, over the other side.
    let right = Grip {
        right: true,
        ..Grip::default()
    };
    assert_eq!(choice.under((500.0, 275.0)), Under::Grip(right));
    choice.press((500.0, 275.0), 1);
    choice.drag((250.0, 900.0), false);
    choice.release((250.0, 900.0));
    assert_eq!(area(&choice), at(250.0, 200.0, 50.0, 150.0));
    said(&mut choice, "undo");
    let corner = Grip {
        left: true,
        top: true,
        ..Grip::default()
    };
    assert_eq!(choice.under((297.0, 203.0)), Under::Grip(corner));
    assert_eq!(choice.under((400.0, 280.0)), Under::Area);
    choice.press((400.0, 280.0), 1);
    choice.drag((2000.0, 290.0), false);
    choice.release((2000.0, 290.0));
    assert_eq!(area(&choice), at(1240.0, 210.0, 200.0, 150.0));
    // Somewhere else begins a new one.
    choice.press((100.0, 100.0), 1);
    choice.drag((50.0, 40.0), false);
    choice.release((50.0, 40.0));
    assert_eq!(area(&choice), at(50.0, 40.0, 50.0, 60.0));
    assert_eq!(choice.press((70.0, 70.0), 2), Done::Takes);
}

#[test]
fn a_click_chooses_the_window_below() {
    let mut choice = desk();
    let click = |choice: &mut Choice, at| {
        choice.press(at, 1);
        choice.release(at);
    };
    assert_eq!(
        choice.under((450.0, 350.0)),
        Under::Window(at(100.0, 100.0, 600.0, 400.0))
    );
    click(&mut choice, (450.0, 350.0));
    assert_eq!(area(&choice), at(100.0, 100.0, 600.0, 400.0));
    click(&mut choice, (900.0, 600.0));
    assert_eq!(area(&choice), at(400.0, 300.0, 600.0, 400.0));
    // Nothing is there.
    click(&mut choice, (20.0, 880.0));
    assert_eq!(area(&choice), at(400.0, 300.0, 600.0, 400.0));
    // And a part of the whole screen can still be drawn.
    said(&mut choice, "the whole screen");
    assert_ne!(choice.under((700.0, 300.0)), Under::Area);
    choice.press((700.0, 200.0), 1);
    choice.drag((900.0, 290.0), true);
    choice.release((900.0, 290.0));
    assert_eq!(area(&choice), at(700.0, 200.0, 200.0, 90.0));
}

#[test]
fn the_edges_of_windows_take_an_area_to_themselves() {
    let mut choice = desk();
    choice.press((1096.0, 503.0), 1);
    choice.drag((1300.0, 796.0), false);
    choice.release((1300.0, 796.0));
    assert_eq!(area(&choice), at(1100.0, 500.0, 200.0, 300.0));
    said(&mut choice, "undo");
    // With the key that says so, nothing does.
    choice.press((1096.0, 503.0), 1);
    choice.drag((1300.0, 796.0), true);
    choice.release((1300.0, 796.0));
    assert_eq!(area(&choice), at(1096.0, 503.0, 204.0, 293.0));
    // An edge far above is none for this area.
    choice.press((703.0, 720.0), 1);
    choice.drag((800.0, 800.0), false);
    choice.release((800.0, 800.0));
    assert_eq!(area(&choice), at(703.0, 720.0, 97.0, 80.0));
}

/// The first one has its corner at 0, and the one to the left is larger and counts in other points.
fn two() -> Vec<Screen> {
    let first = Screen {
        place: at(0.0, 0.0, 1920.0, 1080.0),
        unit: 1.0,
        pixels: 1.0,
    };
    let left = Screen {
        place: at(-2880.0, -200.0, 2880.0, 1800.0),
        unit: 1.5,
        pixels: 1.0,
    };
    vec![first, left]
}

#[test]
fn an_area_goes_over_two_displays_with_different_scales() {
    // In points, as the system tells it: 100 points from the corner of its display.
    let windows = [window("Mail", "", at(-2780.0, -100.0, 400.0, 200.0))];
    let mut choice = Choice::new(two(), 1, &windows, &by_hand());
    said(&mut choice, "window one");
    assert_eq!(area(&choice), at(-2730.0, -50.0, 600.0, 300.0));
    let taken = |choice: &Choice| match choice.take().unwrap().what {
        What::Area(place) => place,
        other => panic!("{other:?}"),
    };
    assert_eq!(taken(&choice), at(-2780.0, -100.0, 400.0, 200.0));
    // From one display to the other. Each corner counts in the points of its own.
    choice.press((-300.0, 100.0), 1);
    choice.drag((500.0, 400.0), true);
    choice.release((500.0, 400.0));
    assert_eq!(area(&choice), at(-300.0, 100.0, 800.0, 300.0));
    assert_eq!(choice.pixels(), Some((800, 300)));
    let place = taken(&choice);
    assert_eq!((place.x, place.y), (-1160.0, 0.0));
    assert_eq!(
        (place.x + place.width, place.y + place.height),
        (500.0, 400.0)
    );
    // The person is at the second one, until the area is on another.
    said(&mut choice, "undo");
    said(&mut choice, "the left half");
    assert_eq!(area(&choice), at(-2880.0, -200.0, 1440.0, 1800.0));
    said(&mut choice, "the left half of screen one");
    assert_eq!(area(&choice), at(0.0, 0.0, 960.0, 1080.0));
    said(&mut choice, "the right half");
    assert_eq!(area(&choice), at(960.0, 0.0, 960.0, 1080.0));
    said(&mut choice, "the whole screen");
    assert_eq!(choice.frames(), [two()[0].place, two()[1].place]);
    assert_eq!(choice.with_grips(), None, "they have no corners together");
    choice.press((-100.0, 100.0), 1);
    choice.release((-100.0, 100.0));
    assert_eq!(
        choice.frames(),
        [two()[1].place],
        "the one that they click on"
    );
    said(&mut choice, "the whole screen");
    said(&mut choice, "screen two");
    assert_eq!(choice.frames(), [two()[1].place]);
    assert_eq!(choice.take().unwrap().what, What::Display(2));
}

/// The corner on the right counts in points that are larger, so it can have the smaller number. It is the same area all the same, also
/// the next time.
#[test]
fn an_area_over_two_displays_comes_back_as_it_was() {
    let screen = |place, unit| Screen {
        place,
        unit,
        pixels: 1.0,
    };
    let beside = [
        screen(at(0.0, 0.0, 1920.0, 1080.0), 1.0),
        screen(at(1920.0, 0.0, 2880.0, 1800.0), 1.5),
    ];
    let above = [
        screen(at(0.0, 0.0, 1920.0, 1080.0), 1.0),
        screen(at(0.0, 1080.0, 2880.0, 1800.0), 1.5),
    ];
    for (screens, drawn) in [
        (beside, at(1800.0, 600.0, 300.0, 200.0)),
        (beside, at(1000.0, 10.0, 2000.0, 1000.0)),
        (above, at(1500.0, 1000.0, 300.0, 200.0)),
        (above, at(1700.0, 1070.0, 20.0, 30.0)),
        (above, at(100.0, 1200.0, 300.0, 200.0)),
    ] {
        let mut choice = Choice::new(screens.to_vec(), 0, &[], &by_hand());
        let end = (drawn.x + drawn.width, drawn.y + drawn.height);
        choice.press((drawn.x, drawn.y), 1);
        choice.drag(end, true);
        choice.release(end);
        let What::Area(place) = choice.take().unwrap().what else {
            panic!("{drawn:?}");
        };
        let ground = Ground::new(screens.to_vec(), 0, &[]);
        let back = ground.out_of_points(place);
        let is_near = |a: f32, b: f32| (a - b).abs() < 0.01;
        let is_same = is_near(back.x, drawn.x)
            && is_near(back.y, drawn.y)
            && is_near(back.width, drawn.width)
            && is_near(back.height, drawn.height);
        assert!(is_same, "{drawn:?} {place:?} {back:?}");
    }
}

/// That is a fault of the system, and no reason to end.
#[test]
fn without_any_display_nothing_breaks() {
    let mut choice = Choice::new(Vec::new(), 3, &shown().windows, &by_hand());
    for text in [
        "the left half",
        "bigger",
        "window one",
        "the whole screen",
        "take it",
    ] {
        said(&mut choice, text);
    }
    choice.press((1.0, 1.0), 1);
    choice.drag((90.0, 90.0), false);
    choice.release((90.0, 90.0));
}
