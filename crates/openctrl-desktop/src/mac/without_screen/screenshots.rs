//! What is in a picture of the whole screen, which is saved without anybody having seen it.

use super::windows::{NOTES, OTHER, PLACE, at, screen, window};
use super::*;
use openctrl_core::taking::{Camera, Display, Of, Shot, Shown, ShownWindow, Subject};

/// Sees the windows of the test, and notes what it was told to leave out.
#[derive(Default)]
struct Notes(Vec<Subject>);

impl Camera for Notes {
    fn shown(&mut self) -> Result<Shown, Trouble> {
        let windows = system::windows().into_iter().map(|it| ShownWindow {
            number: it.number.into(),
            app: system::running(it.pid),
            title: String::new(),
            place: it.place,
            is_beside: false,
        });
        Ok(Shown {
            windows: windows.collect(),
            around: Vec::new(),
            displays: vec![Display {
                place: PLACE,
                scale: 1.0,
            }],
        })
    }

    fn shoot(&mut self, subject: &Subject) -> Result<Shot, Trouble> {
        self.0.push(subject.clone());
        Ok(Shot::of_one((1, 1), vec![0, 0, 0, 255], PLACE, 1.0).unwrap())
    }

    fn now(&self) -> [i32; 6] {
        [2027, 1, 1, 9, 30, 0]
    }
}

#[test]
fn what_the_person_hid_is_not_in_it() {
    let mut desk = screen();
    window(NOTES, "N", at(200.0, 150.0));
    fake::other_app(OTHER, "Browser");
    fake::runs_as_browser(OTHER);
    let page = fake::draw(&window(OTHER, "Page", at(300.0, 200.0)), "AXWebArea Page");
    fake::set(
        &page[0],
        "AXURL",
        fake::text("https://private.example.com/"),
    );
    fake::lists(&[
        (fake::APP, PLACE),
        (NOTES, at(200.0, 150.0)),
        (OTHER, at(300.0, 200.0)),
    ]);
    let notes = system::running(NOTES).id;
    for (hidden, without) in [
        (vec![], vec![]),
        (vec![notes.clone()], vec![2]),
        (vec![notes, "private.example.com".into()], vec![2, 3]),
    ] {
        desk.mac.rules = Rules {
            hidden,
            ..Rules::default()
        };
        let mut camera = Notes::default();
        let files = desk.mac.pictures_of_screen(&mut camera, &Signal::default());
        assert!(files.unwrap()[0].starts_with(b"\x89PNG"));
        let last = camera.0.last().unwrap();
        assert_eq!(last.of, Of::Area(PLACE), "one file for each display");
        assert_eq!(last.without, without);
    }
}
