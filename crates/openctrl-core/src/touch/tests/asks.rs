//! A window that asks something: where to save a letter, or whether to save it at all.

use super::*;

const LETTER: WindowId = WindowId(0);
const QUESTION: WindowId = WindowId(9);

/// The question lies over the letter, with these buttons.
fn asking(buttons: &[&str]) -> Desk {
    let buttons: Vec<_> = buttons.iter().map(|it| (Role::Button, *it)).collect();
    Desk {
        window: QUESTION.0,
        dialog: true,
        ..Desk::new(controls(&buttons))
    }
}

fn window(id: WindowId, dialog: bool) -> Window {
    Window {
        id,
        dialog,
        ..Desk::default().window()
    }
}

#[test]
fn a_hint_that_an_app_asks_is_known_as_one() {
    assert!(End::Answered(ASKS.into()).app_asks());
    assert!(!End::Answered("It asks something".into()).app_asks());
    assert!(!End::NotDone(ASKS.into()).app_asks());
    for (text, is_about_one) in [
        (ASKS, true),
        (
            "Notes shows a new window.\nSay it once more if you mean this window.",
            true,
        ),
        ("I see nothing here to press.", false),
    ] {
        let end = End::Answered(text.into());
        assert_eq!(end.is_about_a_window(), is_about_one, "{text}");
    }
}

#[test]
fn save_presses_the_button_of_the_window_that_asks() {
    for buttons in [
        &["Cancel", "New Folder", "Save"][..],
        &["Save", "Don\u{2019}t Save", "Cancel"],
    ] {
        let mut desk = asking(buttons);
        // It closes, and the letter is in front again.
        desk.then = Some((1, window(LETTER, false)));
        assert_eq!(says("save", &mut desk), done("Saved in the app in front"));
        assert_eq!(desk.pressed(), ["Save"]);
        assert!(matches!(desk.did[..], [Action::Press(_)]), "{:?}", desk.did);
    }
    // There is a file with this name already.
    let mut desk = asking(&["Cancel", "Save"]);
    desk.then = Some((1, window(WindowId(10), true)));
    assert_eq!(says("save", &mut desk), wants(ASKS));
}

/// A question that loses something says so on its button or around it, and the rules know that.
#[test]
fn the_button_for_save_is_pressed_by_the_same_rules_as_a_click() {
    let ask = |action: &Action, target: &Target, _: &Told| {
        assert!(matches!(action, Action::Press(_)));
        fake::ask(action, target, "Delete what was there?")
    };
    let mut desk = asking(&["Cancel", "Save"]);
    let said = carry_out(&read("save").unwrap(), &mut desk, Some(System::Mac), &ask);
    assert_eq!(said, Touched::Over(Outcome::Refused));
    assert!(desk.did.is_empty());
}

/// Then nobody knows which one is meant, and the keys are judged as before.
#[test]
fn without_one_button_for_it_nothing_is_guessed() {
    let mut off = asking(&["Cancel", "Save"]);
    off.controls[1].enabled = false;
    let mut page = asking(&["Cancel", "Save"]);
    page.dialog = false;
    for mut desk in [
        asking(&["Cancel", "Save as\u{2026}", "Don\u{2019}t Save"]),
        asking(&["Save", "Save"]),
        off,
        page,
    ] {
        says("save", &mut desk);
        assert!(matches!(desk.did[..], [Action::Key(..)]), "{:?}", desk.did);
    }
}

/// Whoever only listens would go on, and nothing is saved.
#[test]
fn nothing_is_called_done_while_the_same_question_is_open() {
    for text in ["save", "close this window"] {
        for buttons in [&["Cancel", "Save"][..], &["Cancel"], &["Close window"]] {
            let mut desk = asking(buttons);
            assert_eq!(says(text, &mut desk), wants(ASKS), "{text} {buttons:?}");
        }
    }
}

#[test]
fn a_question_is_answered_with_click_and_the_name_of_the_button() {
    assert!(ASKS.contains("Say \u{201c}click\u{201d}"), "{ASKS}");
    let buttons = ["Save", "Don\u{2019}t Save", "Cancel", "Replace", "Leave"];
    for (text, name) in [
        ("click save", "Save"),
        ("click don't save", "Don\u{2019}t Save"),
        ("click cancel", "Cancel"),
        ("click replace", "Replace"),
        ("click leave", "Leave"),
    ] {
        let mut desk = asking(&buttons);
        says(text, &mut desk);
        assert_eq!(desk.pressed(), [name], "{text}");
    }
}

/// Half of a form may be filled in.
#[test]
fn a_page_that_asks_before_it_is_left_is_not_left() {
    for (text, gone) in [
        ("go back", "Went back"),
        ("go forward", "Went forward"),
        ("reload", "Loaded again"),
    ] {
        let page = || Desk::browser(controls(&[(Role::Button, "Leave"), (Role::Button, "Stay")]));
        // It comes up a moment later.
        for looks in [1, 3] {
            let mut desk = page();
            desk.then = Some((looks, window(QUESTION, true)));
            assert_eq!(says(text, &mut desk), wants(ASKS), "{text}");
        }
        assert_eq!(says(text, &mut page()), done(gone));
        let mut desk = page();
        let next = Window {
            title: "Weather".into(),
            ..desk.window()
        };
        desk.then = Some((1, next));
        assert_eq!(says(text, &mut desk), done(gone));
        assert_eq!(desk.looked, 2, "it does not wait any longer");
    }
}

/// A folder with a file in it, and these buttons in the window that comes up.
fn folder(app: &'static str, buttons: &[&str]) -> Desk {
    let buttons = buttons.iter().map(|it| (Role::Button, *it));
    let all: Vec<_> = [(Role::Row, "a.txt"), (Role::Row, "Old")]
        .into_iter()
        .chain(buttons)
        .collect();
    let mut desk = Desk {
        app,
        then: Some((1, window(QUESTION, true))),
        ..Desk::new(controls(&all))
    };
    desk.controls[0].focused = true;
    desk
}

const MAC: &str = "com.apple.finder";

/// A file with this name is there already.
#[test]
fn nothing_is_called_pasted_while_the_folder_still_asks() {
    let replace = ["Stop", "Replace", "Keep Both"];
    for (app, text, done_text) in [
        (MAC, "paste", "Pasted"),
        ("explorer.exe", "paste", "Pasted"),
        (MAC, "press command option V", "Pressed Alt Command V"),
    ] {
        // Nobody can read the buttons of the last one.
        for buttons in [&replace[..], &["Stop", "OK"], &[]] {
            let mut desk = folder(app, buttons);
            assert_eq!(says(text, &mut desk), wants(ASKS), "{text} {buttons:?}");
        }
        // It only shows how far a long copy is.
        for buttons in [&["Stop"][..], &["Close window", "Cancel"]] {
            let mut desk = folder(app, buttons);
            assert_eq!(says(text, &mut desk), done(done_text), "{buttons:?}");
        }
        let mut desk = folder(app, &[]);
        desk.then = None;
        assert_eq!(says(text, &mut desk), done(done_text));
    }
}

/// Pasting into a text is done at once, so nobody waits for a question.
#[test]
fn a_text_is_pasted_without_waiting() {
    let mut name = folder(MAC, &[]);
    name.controls[0].role = Role::TextField;
    let mut mail = folder("com.example.mail", &[]);
    mail.controls[0].role = Role::TextArea;
    let list = folder("com.example.mail", &[]);
    for mut desk in [name, mail, list] {
        assert_eq!(says("paste", &mut desk), done("Pasted"));
        assert_eq!(desk.looked, 1);
    }
}

fn drag(desk: &mut Desk) -> Touched {
    let (from, to) = (desk.controls[0].clone(), desk.controls[1].clone());
    let touch = Touch::Move(Box::new(from), Box::new(to));
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    carry_out(&touch, desk, Some(System::Windows), &go)
}

#[test]
fn nothing_is_called_dragged_while_the_app_still_asks() {
    let there = done("Dragged it there");
    let mut desk = folder("explorer.exe", &["Replace", "Cancel"]);
    assert_eq!(drag(&mut desk), wants(ASKS));
    assert_eq!(drag(&mut folder("explorer.exe", &["Cancel"])), there);
    desk = folder("explorer.exe", &[]);
    desk.then = None;
    assert_eq!(drag(&mut desk), there);
    // Things can be moved inside of a window that asks something, and that does not answer it.
    desk.dialog = true;
    assert_eq!(drag(&mut desk), there);
    assert_eq!(desk.did.len(), 2);
}

/// The keys for it only open this window, and in it they do nothing.
#[test]
fn print_prints_in_the_window_for_it() {
    for said in ["print", "print it"] {
        let mut desk = asking(&["Cancel", "Print"]);
        // It says how far it is. Nobody has to answer that.
        desk.then = Some((1, window(WindowId(10), true)));
        desk.after_the_first = Some(|desk| desk.controls = controls(&[(Role::Button, "Cancel")]));
        assert_eq!(says(said, &mut desk), done("Printing"), "{said}");
        assert!(matches!(desk.did[..], [Action::Press(_)]), "{:?}", desk.did);
    }
    // As openctrl itself asks for it.
    for said in ["Print once more.", "print it again", "print again"] {
        let mut desk = asking(&["Cancel", "Print"]);
        desk.then = Some((1, window(WindowId(1), false)));
        assert_eq!(says(said, &mut desk), done("Printing"), "{said}");
    }
    // Now it wants to know where to put the file.
    let mut desk = asking(&["Cancel", "Print"]);
    desk.then = Some((1, window(WindowId(10), true)));
    assert_eq!(says("print", &mut desk), wants(ASKS));
    // The letter itself.
    let mut letter = asking(&["Print"]);
    letter.dialog = false;
    let ready = "Ready to print. Say \u{201c}print\u{201d} once more to print it";
    assert_eq!(says("print", &mut letter), done(ready));
    assert!(
        matches!(letter.did[..], [Action::Key(..)]),
        "{:?}",
        letter.did
    );
    // The keys would do nothing in the window, however often somebody says it.
    for buttons in [["Print", "Print"], ["Cancel", "Skriv ut nu"]] {
        let mut desk = asking(&buttons);
        assert_eq!(says("print", &mut desk), wants(ASKS));
        assert!(desk.did.is_empty(), "{:?}", desk.did);
    }
}

#[test]
fn print_and_save_know_their_buttons_in_other_languages() {
    for (said, ends, names) in [
        (
            "print",
            "Printing",
            ["Drucken", "Imprimer", "प्रिंट करें", "印刷"],
        ),
        (
            "save",
            "Saved in the app in front",
            ["Sichern", "Enregistrer", "सेव करें", "保存"],
        ),
    ] {
        for name in names {
            let mut desk = asking(&["Abbrechen", name]);
            desk.then = Some((1, window(WindowId(1), false)));
            assert_eq!(says(said, &mut desk), done(ends), "{name}");
            assert_eq!(desk.pressed(), [name]);
        }
        for other in ["Abbrechen", "Speichern unter", "印刷設定"] {
            let mut desk = asking(&[other]);
            says(said, &mut desk);
            assert!(
                desk.did.iter().all(|did| !matches!(did, Action::Press(_))),
                "{other}"
            );
        }
        let mut two = asking(&[names[0], names[1]]);
        assert_eq!(says(said, &mut two), wants(ASKS));
        assert!(two.did.iter().all(|did| !matches!(did, Action::Press(_))));
    }
}

/// In a form, the keys for "back" would leave all of it.
#[test]
fn the_page_before_is_the_one_that_a_button_leads_to() {
    for name in ["Previous page", "Previous", "Prev", "\u{2039} Previous"] {
        for role in [Role::Button, Role::Link] {
            let mut desk = Desk::browser(controls(&[(role, name), (Role::Button, "Next page")]));
            let end = says("previous page", &mut desk);
            assert!(
                matches!(end, Touched::Over(Outcome::Done(_))),
                "{name}: {end:?}"
            );
            assert_eq!(desk.pressed(), [name]);
            assert!(matches!(desk.did[..], [Action::Press(_)]), "{:?}", desk.did);
        }
    }
    let mut two = Desk::browser(controls(&[
        (Role::Button, "Previous"),
        (Role::Link, "Previous"),
    ]));
    assert!(matches!(says("previous page", &mut two), Touched::Which(_)));
    assert!(two.did.is_empty());
    // How to turn the page here, only the AI can find out.
    for pages in ["Next page", "Page 3 of 7", "3 / 7"] {
        let mut desk = Desk::browser(controls(&[(Role::Text, pages)]));
        assert_eq!(
            says("previous page", &mut desk),
            Touched::Nothing,
            "{pages}"
        );
        assert!(desk.did.is_empty());
    }
    let mut paper = Desk::browser(controls(&[(Role::Text, "A paper")]));
    paper.address = Some("https://example.com/paper.pdf#page=3");
    assert_eq!(says("previous page", &mut paper), Touched::Nothing);
    // On an ordinary page, it is the one from which they came.
    let mut off = Desk::browser(controls(&[
        (Role::Button, "Previous"),
        (Role::Text, "News"),
    ]));
    off.controls[0].enabled = false;
    let story = Desk::browser(controls(&[
        (Role::Text, "Previous governments"),
        (Role::Text, "3"),
    ]));
    for mut desk in [off, story] {
        assert_eq!(says("previous page", &mut desk), done("Went back"));
    }
    let mut desk = Desk::browser(controls(&[(Role::Button, "Previous page")]));
    assert_eq!(says("go back", &mut desk), done("Went back"));
}
