//! Files in the file manager: throwing them away, and taking them to another folder.

use super::strokes::{keys, on};
use super::*;

const MAC: &str = "com.apple.finder";

/// A file is selected.
fn files(app: &'static str) -> Desk {
    let mut desk = Desk::new(controls(&[
        (Role::Row, "budget.xlsx"),
        (Role::Row, "Invoices"),
    ]));
    desk.app = app;
    desk.controls[0].focused = true;
    desk
}

/// The key alone does nothing to a file there, and the person has just said yes to "Delete budget.xlsx?".
#[test]
fn delete_takes_the_file_away_that_openctrl_asked_about() {
    for text in ["press delete", "press backspace", "press forward delete"] {
        let mut desk = files(MAC);
        on(System::Mac, text, &mut desk);
        assert_eq!(desk.did, [keys("main backspace", 1)], "{text}");
        let mut desk = files(MAC);
        let rules = |action: &Action, target: &Target, told: &Told| {
            let verdict = Rules::default().judge(action, target, told);
            assert!(matches!(&verdict, Verdict::Ask(it) if it.title.contains("budget.xlsx")));
            verdict
        };
        let end = carry_out(&read(text).unwrap(), &mut desk, Some(System::Mac), &rules);
        assert_eq!(end, Touched::Over(Outcome::Refused), "{text}");
        assert!(desk.did.is_empty(), "{text}");
    }
}

#[test]
fn everywhere_else_delete_is_only_the_key() {
    let mut name = files(MAC);
    name.controls[0].role = Role::TextField;
    // There the longer one can press "Delete" or "Don't save".
    let mut question = files(MAC);
    question.dialog = true;
    let mut nowhere = files(MAC);
    nowhere.controls[0].focused = false;
    for (mut desk, text, system, pressed) in [
        (name, "press delete", System::Mac, "backspace"),
        (question, "press delete", System::Mac, "backspace"),
        (nowhere, "press delete", System::Mac, "backspace"),
        (
            files(MAC),
            "press shift delete",
            System::Mac,
            "shift backspace",
        ),
        (
            files(MAC),
            "press command delete",
            System::Mac,
            "main backspace",
        ),
        (
            files("com.example.mail"),
            "press delete",
            System::Mac,
            "backspace",
        ),
        (
            files("explorer.exe"),
            "press delete",
            System::Windows,
            "delete",
        ),
    ] {
        on(system, text, &mut desk);
        assert_eq!(desk.did, [keys(pressed, 1)], "{text} in {}", desk.app);
    }
}

/// What a person can say instead.
const HOW: &str = "Say \u{201c}copy\u{201d}, open the other folder, and say \u{201c}press command option V\u{201d}.";

#[test]
fn whoever_cuts_a_file_hears_how_else_it_moves() {
    let cut = |mut desk: Desk| {
        desk.copies = Some(7);
        says("cut", &mut desk)
    };
    assert_eq!(
        cut(files(MAC)),
        wants(&format!("Files cannot be cut here.\n{HOW}"))
    );
    // In the name of a file, and in every other app, something can be cut.
    let mut name = files(MAC);
    name.controls[0].role = Role::TextField;
    for desk in [name, files("com.example.mail"), files("explorer.exe")] {
        let nothing = "Nothing was copied.\nSelect something first.";
        assert_eq!(cut(desk), wants(nothing));
    }
    // Nothing was selected. That has nothing to do with moving.
    let mut copied = files(MAC);
    copied.copies = Some(7);
    let nothing = "Nothing was copied.\nSelect something first.";
    assert_eq!(says("copy", &mut copied), wants(nothing));
    let moves = keys("main alt v", 1);
    let mut desk = files(MAC);
    says("press command option V", &mut desk);
    assert_eq!(desk.did, [moves]);
}

fn dragged(app: &'static str, trouble: Trouble) -> Touched {
    let mut desk = files(app);
    desk.fails = Some(trouble);
    let (from, to) = (desk.controls[0].clone(), desk.controls[1].clone());
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let touch = Touch::Move(Box::new(from), Box::new(to));
    carry_out(&touch, &mut desk, Some(System::Mac), &go)
}

/// The words for an AI name keys that no person knows.
#[test]
fn whoever_drags_a_file_by_voice_hears_words_that_they_can_say() {
    let given_up = || Trouble::Failed(format!("{NEEDS_POINTER} Hold main+alt+v."));
    let said = wants(&format!("Files cannot be dragged here.\n{HOW}"));
    assert_eq!(dragged(MAC, given_up()), said);
    for (app, trouble) in [
        ("com.example.board", given_up()),
        (MAC, Trouble::Failed("It is switched off.".into())),
        (MAC, Trouble::Unclear),
    ] {
        let stuck = Touched::Over(Outcome::Stuck(trouble.clone()));
        assert_eq!(dragged(app, trouble), stuck, "{app}");
    }
    // From one point of the grid to another it is the same.
    let mut desk = files(MAC);
    desk.picture = Some(Picture {
        png: [1].into(),
        place: desk.window().place,
    });
    let Touched::Which(grid) = says("show grid", &mut desk) else {
        panic!("no grid")
    };
    desk.fails = Some(given_up());
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let touch = read_number("drag 1 to 12", &grid).unwrap();
    let end = carry_out(&touch, &mut desk, Some(System::Mac), &go);
    assert_eq!(end, said);
}
