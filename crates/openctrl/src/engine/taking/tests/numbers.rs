//! Several things have the name that the person said, and each gets a number.

use super::*;
use openctrl_core::screen::Role;
use openctrl_core::taking::{Seen, with_room};

fn place(x: f32) -> Place {
    Place {
        x,
        y: 100.0,
        width: 60.0,
        height: 20.0,
    }
}

/// Two buttons, and the person is asked which one they mean.
fn asked(desk: &mut Desk, words: &str) {
    let seen = [200.0, 400.0].map(|x| Seen {
        name: "Save".into(),
        role: Role::Button,
        place: place(x),
        begins_line: None,
    });
    desk.cannot(NotTaken::Which(seen.into()));
    let scene = desk.says(words);
    assert_eq!(scene, Scene::Numbers(vec![place(200.0), place(400.0)]));
    *desk.tools.0.not_taken.lock().unwrap() = None;
    desk.took();
}

#[test]
fn the_number_says_which_one_is_taken() {
    for (words, x) in [("two", 400.0), ("number 1", 200.0), ("number two", 400.0)] {
        let mut desk = Desk::new();
        asked(&mut desk, "take a picture of the save button");
        assert_eq!(desk.says(words), picture(""), "{words}");
        let wanted = What::Area(with_room(place(x)));
        assert_eq!(desk.took(), [Take::of(wanted)], "{words}");
        // Taking a picture of it is not pressing it.
        assert_eq!(*desk.tools.0.pressed.lock().unwrap(), 0);
        assert_eq!(desk.asked_the_ai(), 0);
    }
}

/// How it was asked for holds after the question, too. Only the waiting is over.
#[test]
fn everything_else_stays_as_it_was_said() {
    let mut desk = Desk::new();
    asked(
        &mut desk,
        "take a picture of the save button with the pointer in two seconds and save it",
    );
    assert!(matches!(desk.says("two"), Scene::Done { .. }));
    let take = desk.took().remove(0);
    assert_eq!((take.then, take.pointer), (Then::Save, true));
    assert_eq!(take.wait, Duration::ZERO);
}

#[test]
fn whoever_says_no_number_means_something_else() {
    let mut desk = Desk::new();
    asked(&mut desk, "take a picture of the save button");
    // There are only two.
    desk.says("seven");
    assert!(desk.took().is_empty());
    asked(&mut desk, "take a picture of the save button");
    assert!(matches!(desk.says("no"), Scene::Done { .. }));
    desk.says("two");
    assert!(desk.took().is_empty(), "the numbers are gone");
}
