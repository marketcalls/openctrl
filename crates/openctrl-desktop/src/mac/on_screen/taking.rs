//! Pictures to work on, of the window of the test app.

use super::*;
use crate::mac::taking::MacCamera;
use crate::taking::trial::{differs, take};
use openctrl_core::taking::{Camera, Of, Subject, What, with_room};

#[test]
#[ignore = "needs a screen"]
fn a_picture_to_work_on_says_what_is_in_the_window() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let window = look.window.as_ref().unwrap();
    let taken = take(&mut desk.mac, What::Front).unwrap();
    assert_eq!(taken.place, window.place);
    assert_eq!(
        taken.width as f32,
        (window.place.width * taken.scale).round()
    );
    assert_eq!(
        (&*taken.app, &*taken.title),
        (&*look.front.name, &*window.title)
    );
    assert!(taken.seen.iter().any(|it| it.name == "Send"));
    assert!(
        !taken.secrets.is_empty(),
        "a field for a password is in sight"
    );
    assert!(!format!("{:?}", taken.seen).contains("sesame"));
}

#[test]
#[ignore = "needs a screen"]
fn one_control_has_a_little_room_around_it() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let button = control(&look, Role::Button, "Send").place;
    let taken = take(&mut desk.mac, What::Control("send".into())).unwrap();
    let wanted = with_room(button);
    assert!((taken.place.x - wanted.x).abs() < 1.0, "{:?}", taken.place);
    assert!((taken.place.width - wanted.width).abs() < 2.0);
}

#[test]
#[ignore = "needs a screen"]
fn what_is_left_out_of_the_screen_is_not_there() {
    let desk = Desk::new(&[]);
    let shown = MacCamera.shown().unwrap();
    let mut windows = shown.windows.iter();
    let window = windows.find(|it| it.app.pid == desk.app.id()).unwrap();
    let inside = Place {
        x: window.place.x + 30.0,
        y: window.place.y + 60.0,
        width: window.place.width - 60.0,
        height: window.place.height - 90.0,
    };
    let shoot = |without: Vec<u64>| {
        let subject = Subject {
            of: Of::Area(inside),
            pointer: false,
            without,
        };
        MacCamera.shoot(&subject).unwrap()
    };
    let (with, without) = (shoot(vec![]), shoot(vec![window.number]));
    let alone = Subject {
        of: Of::Window(window.number),
        pointer: false,
        without: vec![],
    };
    let alone = MacCamera.shoot(&alone).unwrap().cut_to(inside).unwrap();
    println!(
        "{} of 100 pixels differ alone, {} without it",
        differs(&with, &alone),
        differs(&with, &without)
    );
    assert!(differs(&with, &alone) <= 2);
    assert!(differs(&with, &without) > 2);
}
