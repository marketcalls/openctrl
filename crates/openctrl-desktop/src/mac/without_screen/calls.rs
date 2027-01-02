//! Every call of a coding agent has a desktop of its own, and the agent names what it has seen in the call before.

use super::*;

const CHAT: &str = "
AXTextArea Message
AXButton Send
AXButton Add a picture";

impl Desk {
    /// As the next call gets it.
    fn next_call(&mut self) {
        let left = self.mac.leaves();
        self.forgets();
        if let Some(left) = left {
            self.mac.goes_on_with(left);
        }
    }

    /// The next desktop hears nothing of this one.
    fn forgets(&mut self) {
        self.mac = Mac::new(&env::temp_dir().join("openctrl-no-notes"));
        self.mac.only = Some(fake::APP);
    }
}

#[test]
fn a_number_still_leads_to_its_control_in_the_next_call() {
    let (mut desk, _) = Desk::new(CHAT);
    let look = desk.look();
    for name in ["Send", "Add a picture"] {
        desk.next_call();
        let press = Action::Press(id(&look, name));
        let target = desk.mac.find(&press, &look).expect(name);
        assert_eq!(target.control.unwrap().name, name);
        assert_eq!(desk.run(&look, press), Ok(None));
    }
    assert_eq!(desk.sent(), ["AXPress", "AXPress"]);
}

#[test]
fn a_window_keeps_its_number_in_the_next_call() {
    let (mut desk, _) = Desk::new(CHAT);
    let first = desk.look().window.unwrap();
    desk.next_call();
    fake::window("Letter");
    let look = desk.look();
    assert_ne!(look.window.as_ref().unwrap().id, first.id);
    let back = Action::FocusWindow(first.id);
    let target = desk.mac.find(&back, &look).expect("the first window");
    assert_eq!(target.window.unwrap().title, "Things");
}

#[test]
fn another_control_in_its_place_is_still_refused_in_the_next_call() {
    let (mut desk, files) = Desk::new(FILES);
    let look = desk.look();
    let bin = Action::Key(id(&look, "letter.txt"), keys("backspace", true));
    desk.next_call();
    assert!(desk.mac.find(&bin, &look).is_ok());
    fake::remove(&files[1]);
    desk.next_call();
    assert_eq!(desk.mac.find(&bin, &look), Err(Trouble::Gone));
}

/// Between two calls the person went to another window of the same app, and the menus are the same in both.
#[test]
fn a_menu_is_not_used_in_another_window_in_the_next_call() {
    let (mut desk, _) = Desk::new(FILES);
    let look = desk.look();
    desk.next_call();
    fake::window("Letter");
    let lost = Err(Trouble::LostFocus("Letter".into()));
    assert_eq!(desk.mac.find(&to_the_trash(), &look), lost);
}

/// The looks of one desktop say nothing about the numbers of another one, whatever it has looked at since.
#[test]
fn a_desktop_that_heard_nothing_of_a_look_finds_nothing_in_it() {
    let (mut desk, _) = Desk::new(FILES);
    let look = desk.look();
    desk.forgets();
    desk.look();
    let press = Action::Press(id(&look, "Delete"));
    assert_eq!(desk.mac.find(&press, &look), Err(Trouble::Gone));
}

/// Hours can lie between two calls. Of a program that nobody takes for a browser, the rules would not hear that its page is unknown.
#[test]
fn a_browser_that_was_installed_since_the_last_call_is_known_as_one() {
    let (mut desk, _) = Desk::new("AXToolbar\n  AXTextField Address=example.com");
    assert_eq!(desk.look().window.unwrap().address, None);
    desk.app.is_browser();
    desk.next_call();
    let window = desk.look().window.unwrap();
    assert_eq!(window.address, Some(Err(Unreadable)));
}
