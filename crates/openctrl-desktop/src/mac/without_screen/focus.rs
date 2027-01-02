//! Which control has the keyboard, and what openctrl says if it is the wrong one.

use super::*;
use std::sync::mpsc::SyncSender;

#[test]
fn a_button_that_cannot_have_the_focus_is_named_together_with_what_has_it() {
    let (mut desk, drawn) = Desk::new("AXTextField Search=\nAXButton Cancel");
    desk.app.focus(&drawn[0]);
    fake::never_has_the_focus(&drawn[1]);
    let look = desk.look();
    let escape = Action::Key(id(&look, "Cancel"), keys("escape", false));
    let done = desk.run(&look, escape);
    // Nothing came to the front, so the AI must not hear that.
    let Err(Trouble::Failed(why)) = done else {
        panic!("{done:?}")
    };
    assert!(
        why.contains("\u{201c}Cancel\u{201d} cannot have the keyboard"),
        "{why}"
    );
    assert!(why.contains("\u{201c}Search\u{201d} has it"), "{why}");
    assert_eq!(desk.sent(), [""; 0]);
}

/// A process of the system shows the window to open or save a file, one for each app that has such a window. The system says that what
/// is in it belongs to the app. But no key for the app gets there, not even Escape.
#[test]
fn a_key_in_the_window_to_save_a_file_goes_to_the_process_that_shows_it() {
    const PANELS: &str = "com.apple.appkit.xpc.openAndSavePanelService";
    let (mut desk, drawn) = Desk::new("AXTextField Save As=Letter\nAXButton Cancel");
    fake::set(&desk.app.window, "AXSubrole", fake::text("AXDialog"));
    desk.app.focus(&drawn[0]);
    let mut escape = || {
        let look = desk.look();
        let escape = Action::Key(id(&look, "Save As"), keys("escape", false));
        assert_eq!(desk.run(&look, escape), Ok(None));
        fake::went_to()
    };
    assert_eq!(escape(), [fake::APP]);
    // That of another app has the keyboard somewhere else, or nowhere.
    let (of_another, ours) = (fake::APP + 1_000_000, fake::APP + 1_000_001);
    let panel = fake::other_app(of_another, "Open and Save Panel Service");
    fake::is_called(of_another, PANELS);
    assert_eq!(escape(), [fake::APP]);
    fake::set(&panel, "AXFocusedUIElement", Value::One(drawn[1].clone()));
    assert_eq!(escape(), [fake::APP]);

    let panel = fake::other_app(ours, "Open and Save Panel Service");
    fake::is_called(ours, PANELS);
    fake::set(&panel, "AXFocusedUIElement", Value::One(drawn[0].clone()));
    assert_eq!(escape(), [ours]);
}

/// The app also tells that the field has got the keyboard and that somebody reads it. That is no sign that the key has arrived.
#[test]
fn what_changed_before_a_key_is_no_sign_that_it_has_arrived() {
    fn each_time(field: Element, tell: SyncSender<(Instant, u64)>) {
        let asked = field.clone();
        fake::when_asked(&asked, "AXValue", move || {
            let _ = tell.try_send((Instant::now(), 7));
            each_time(field, tell);
        });
    }
    let (mut desk, drawn) = Desk::new("AXTextField Search=\nAXTextField Name=Kim");
    desk.app.focus(&drawn[0]);
    let look = desk.look();
    let (tell, watch) = Watch::told(fake::APP);
    desk.mac.watch = Some(watch);
    each_time(drawn[1].clone(), tell);
    let down = Action::Key(id(&look, "Name"), keys("down", false));
    let start = Instant::now();
    assert_eq!(desk.run(&look, down), Ok(None));
    // This app says nothing about the key, so openctrl waits as long as an app may take for an answer.
    let took = start.elapsed();
    assert!(took >= Duration::from_millis(150), "{took:?}");
}

/// The file is what a person means. The keyboard belongs to the list around it, and no row can have it.
#[test]
fn a_key_for_a_selected_file_goes_to_its_list() {
    const LIST: &str = "
AXOutline Files
  AXRow
    AXStaticText =Letter
  AXRow
    AXStaticText =Photo
    AXButton Delete
  AXRow
    AXStaticText =Song
AXTextField Search=";
    let play = |selected: &[usize], focus: usize, name: &str| {
        let (mut desk, all) = Desk::new(LIST);
        for row in [1, 3, 5, 6] {
            fake::never_has_the_focus(&all[row]);
        }
        let rows = selected.iter().map(|&it| all[it].clone()).collect();
        fake::set(&all[0], "AXSelectedRows", Value::Many(rows));
        desk.app.focus(&all[focus]);
        let look = desk.look();
        let copy = Action::Key(id(&look, name), keys("c", true));
        let done = desk.run(&look, copy);
        let sent = desk.sent().iter().any(|it| it.starts_with("key"));
        // Anywhere else it would do something to another thing.
        let keyboard = desk.app.app.one("AXFocusedUIElement");
        assert!(!sent || keyboard.as_ref() == Some(&all[0]));
        (done, sent)
    };
    let (list, letter, photo, search) = (0, 1, 3, 8);
    assert_eq!(play(&[letter], list, "Letter"), (Ok(None), true));
    // All that are selected are copied, whichever of them it names.
    assert_eq!(play(&[letter, photo], list, "Photo"), (Ok(None), true));
    // After the search, the keyboard is still in its field.
    assert_eq!(play(&[letter], search, "Letter"), (Ok(None), true));

    // It would copy another file, or none.
    for selected in [&[photo][..], &[]] {
        for focus in [list, search] {
            let (done, sent) = play(selected, focus, "Letter");
            assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
            assert!(!sent, "{selected:?} {focus}");
        }
    }
    // A key for a button is one for the button.
    let (done, sent) = play(&[photo], list, "Delete");
    assert!(matches!(done, Err(Trouble::Failed(_))) && !sent, "{done:?}");
}

/// The same where the files are pictures beside each other.
#[test]
fn a_key_for_a_selected_picture_of_a_file_goes_to_its_list() {
    let (mut desk, all) = Desk::new("AXList Files\n  AXImage letter.txt\n  AXImage photo.png");
    fake::never_has_the_focus(&all[1]);
    let chosen = Value::Many(vec![all[1].clone()]);
    fake::set(&all[0], "AXSelectedChildren", chosen);
    desk.app.focus(&all[0]);
    let look = desk.look();
    let copy = Action::Key(id(&look, "letter.txt"), keys("c", true));
    assert_eq!(desk.run(&look, copy), Ok(None));
}

/// The file manager puts the field for a new name over its window, and only the app itself knows it.
#[test]
fn a_field_over_the_window_that_has_the_keyboard_can_be_used() {
    let (mut desk, all) = Desk::new("AXList Files\n  AXImage letter.txt\n  AXImage photo.png");
    let over = fake::draw(&desk.app.app, "AXTextField =letter.txt\nAXTextField Other=");
    desk.app.focus(&all[0]);
    let named = |look: &Look| {
        let fields = look.controls.iter().filter(|it| it.role == Role::TextField);
        fields
            .map(|it| (it.value.clone(), it.focused))
            .collect::<Vec<_>>()
    };
    let look = desk.look();
    assert_eq!(named(&look), [], "without the keyboard it is nothing");
    desk.app.focus(&over[0]);
    let look = desk.look();
    assert_eq!(named(&look), [(Some("letter.txt".into()), true)]);
    let field = |look: &Look| {
        let mut all = look.controls.iter();
        all.find(|it| it.role == Role::TextField).unwrap().id
    };
    let types = Action::SetValue(field(&look), "offer.txt".into());
    assert_eq!(desk.run(&look, types), Ok(None));
    let look = desk.look();
    assert_eq!(named(&look), [(Some("offer.txt".into()), true)]);
    let ends = Action::Key(field(&look), keys("return", false));
    assert_eq!(desk.run(&look, ends), Ok(None));
    assert!(
        desk.sent().iter().any(|it| it.contains("return")),
        "{:?}",
        desk.sent()
    );
}

/// As after a right click. It has no keyboard focus of its own.
#[test]
fn an_open_menu_beside_the_window_is_shown() {
    let (mut desk, _) = Desk::new("AXButton Open");
    fake::draw(&desk.app.app, "AXMenu\n  AXMenuItem Rename");
    let look = desk.look();
    let is_there = look.controls.iter().any(|it| it.name == "Rename");
    assert!(is_there, "{look:#?}");
}

/// It is read like any other field, so its content stays unknown.
#[test]
fn a_password_field_over_the_window_is_one() {
    let (mut desk, _) = Desk::new("AXButton Open");
    let over = fake::draw(&desk.app.app, "AXTextField =open sesame");
    fake::set(&over[0], "AXSubrole", fake::text("AXSecureTextField"));
    desk.app.focus(&over[0]);
    let look = desk.look();
    let field = look.controls.iter().find(|it| it.focused).unwrap();
    assert_eq!((field.role, &field.value), (Role::PasswordField, &None));
}

#[test]
fn what_is_in_a_field_is_not_told_as_its_name() {
    let (mut desk, drawn) = Desk::new("AXTextArea =Dear Sam\nAXButton Cancel");
    desk.app.focus(&drawn[0]);
    fake::never_has_the_focus(&drawn[1]);
    let look = desk.look();
    let escape = Action::Key(id(&look, "Cancel"), keys("escape", false));
    let done = desk.run(&look, escape);
    let Err(Trouble::Failed(why)) = done else {
        panic!("{done:?}")
    };
    assert!(why.contains("Cancel") && !why.contains("Dear"), "{why}");
}

#[test]
fn another_window_that_takes_the_focus_is_still_named_as_that() {
    let (mut desk, drawn) = Desk::new("AXTextField Search=\nAXButton Cancel");
    desk.app.focus(&drawn[0]);
    let look = desk.look();
    let escape = Action::Key(id(&look, "Cancel"), keys("escape", false));
    let target = desk.mac.find(&escape, &look).unwrap();
    fake::never_has_the_focus(&drawn[1]);
    // After the control was found again, and before its focus is asked for.
    let app = desk.app.app.clone();
    fake::when_asked(
        &Element::whole_system(),
        "AXFocusedApplication",
        move || {
            fake::draw(&fake::window("Buy this"), "AXButton Buy");
            fake::set(&app, "AXFocusedUIElement", Value::One(app.clone()));
        },
    );
    let done = desk.mac.act(approve(&escape, &target), &Signal::default());
    assert_eq!(done, Err(Trouble::LostFocus("Buy this".into())));
    assert_eq!(desk.sent(), [""; 0]);
}

/// The system hides all keys as soon as a password field has the focus, and that pauses a task. Half a password helps nobody.
#[test]
fn a_task_does_not_pause_in_the_middle_of_a_password() {
    let (mut desk, drawn) = Desk::new("AXTextField Password=");
    fake::set(&drawn[0], "AXSubrole", fake::text("AXSecureTextField"));
    let look = desk.look();
    let types = Rc::new(Cell::new(false));
    let seen = types.clone();
    fake::when_sent(1, move || seen.set(crate::stop::types_secret()));
    let password = Action::Type(id(&look, "Password"), "open sesame".into());
    assert_eq!(desk.run(&look, password), Ok(None));
    assert!(types.get());
}

/// As a chat app has it: called a text, says nothing about what is in it, and nothing can be put into it directly. It has the focus
/// already, because it was pressed.
#[test]
fn a_search_field_that_calls_itself_a_text_takes_what_is_typed() {
    for write in [Action::Type, Action::SetValue] {
        let (mut desk, drawn) = Desk::new("AXStaticText Search");
        fake::set(&drawn[0], "AXSubrole", fake::text("AXSearchField"));
        let look = desk.look();
        assert_eq!(look.controls[0].role, Role::TextField);
        let result = desk.run(&look, write(id(&look, "Search"), "Kim".into()));
        assert_eq!(result, Ok(None));
        assert!(
            desk.sent().iter().any(|it| it.contains("typed")),
            "{:?}",
            desk.sent()
        );
    }
}
