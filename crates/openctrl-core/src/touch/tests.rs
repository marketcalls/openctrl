mod asks;
mod chose;
mod cut;
mod dictated;
mod everyday;
mod files;
mod front;
mod grid;
mod lists;
mod menus;
mod more;
mod selected;
mod strokes;

use super::keys::Wanted;
use super::*;
use crate::action::Keys;
use crate::safety::{Approved, Boxes, Question, Rules, Verdict, fake};
use crate::scene::Scene;
use crate::screen::{
    ControlId, Desktop, InFront, Picture, Role, Running, Settled, Signal, Target, Trouble, Window,
    WindowId, Word,
};
use crate::task::{Consent, End, Person};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// A window with some controls, and what happened to them.
#[derive(Default)]
struct Desk {
    controls: Vec<Control>,
    app: &'static str,
    address: Option<&'static str>,
    looked: usize,
    /// How often it was asked for all windows.
    looked_around: usize,
    did: Vec<Action>,
    /// Whether openctrl says of the last command that a second time would do something once more.
    has_done: bool,
    /// As `Hands` has it.
    has_entered: bool,
    last: Option<Typed>,
    /// All of a text of which the list shows only the beginning.
    long: String,
    /// Where it stands in the first control. Nothing if the app does not say so, and then everything comes to the end.
    caret: Option<usize>,
    window: u64,
    dialog: bool,
    /// Another app is in front.
    calendar: bool,
    /// There is more in the window than the list shows.
    cut: bool,
    picture: Option<Picture>,
    /// What stands in the picture. Nothing if nobody can read it.
    written: Option<Vec<Vec<Word>>>,
    /// The window that comes up after so many looks.
    then: Option<(usize, Window)>,
    /// What the picture shows after so many looks, and what stands in it.
    later: Option<(usize, Picture, Vec<Vec<Word>>)>,
    /// How often something was copied, and whether anything is selected.
    copies: Option<u64>,
    can_copy: bool,
    /// The menu bar, each menu with its items, and which one is open.
    bar: Vec<(&'static str, Vec<&'static str>)>,
    open: Option<usize>,
    /// What is selected in the window.
    selected: Vec<String>,
    /// So often there is still something to scroll to.
    moves: u32,
    /// What every step runs into.
    fails: Option<Trouble>,
    /// Only the first step fails with this, and does nothing.
    fails_once: Option<Trouble>,
    /// Whether the app says what is selected in a text, and the words.
    tells_selection: bool,
    marked: Option<String>,
    /// What happens after the first step.
    after_the_first: Option<fn(&mut Desk)>,
    /// What something else lies over.
    hidden: Vec<ControlId>,
    asked_about: usize,
    /// What a field makes of what is written in it.
    takes: Option<fn(&str) -> String>,
    /// The button that Return presses.
    pressed_by_key: Option<Control>,
}

impl Desk {
    fn new(controls: Vec<Control>) -> Desk {
        Desk {
            controls,
            app: "com.example.notes",
            ..Desk::default()
        }
    }

    fn browser(controls: Vec<Control>) -> Desk {
        Desk {
            app: "com.example.browser",
            address: Some("https://example.com/news"),
            ..Desk::new(controls)
        }
    }

    fn app(&self) -> Running {
        if self.calendar {
            return Running {
                name: "Calendar".into(),
                id: "com.example.calendar".into(),
                pid: 2,
            };
        }
        Running {
            name: "Notes".into(),
            id: self.app.into(),
            pid: 1,
        }
    }

    fn window(&self) -> Window {
        Window {
            id: WindowId(self.window),
            dialog: self.dialog,
            app: self.app(),
            address: self.address.map(|it| Ok(it.into())),
            place: Place {
                x: 0.0,
                y: 0.0,
                width: 800.0,
                height: 600.0,
            },
            ..Window::default()
        }
    }

    fn before_caret(&self) -> Option<String> {
        let before = &self.controls.first()?.value.as_ref()?[..self.caret?];
        Some(
            before
                .chars()
                .next_back()
                .map_or(String::new(), String::from),
        )
    }

    fn pressed(&self) -> Vec<&str> {
        let name = |id: &ControlId| {
            let control = self.controls.iter().find(|it| it.id == *id);
            control.map_or("", |it| it.name.as_str())
        };
        let id = |action: &Action| match action {
            Action::Press(id) | Action::DoubleClick(id) | Action::RightClick(id) => *id,
            Action::Key(id, _) => *id,
            other => panic!("{other:?}"),
        };
        self.did.iter().map(|action| name(&id(action))).collect()
    }
}

impl Desktop for Desk {
    fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.looked_around += 1;
        self.look_at_front(picture)
    }

    fn look_at_front(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.looked += 1;
        if let Some((_, picture, written)) =
            (self.later).take_if(|(looks, ..)| self.looked > *looks)
        {
            (self.picture, self.written) = (Some(picture), Some(written));
        }
        let then = self.then.as_ref().filter(|(looks, _)| self.looked > *looks);
        Ok(Look {
            front: self.app(),
            window: Some(then.map_or_else(|| self.window(), |(_, window)| window.clone())),
            controls: self.controls.clone(),
            cut: self.cut,
            menu: self.open_items(),
            before_caret: self.before_caret(),
            picture: self.picture.clone().filter(|_| picture),
            selection: self.marked.clone().filter(|_| self.tells_selection),
            ..Look::default()
        })
    }

    fn words(&mut self, _: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        self.written.clone().ok_or(Trouble::NoAnswer)
    }

    fn find(&mut self, action: &Action, _: &Look) -> Result<Target, Trouble> {
        if let Action::Menu(names) | Action::ShowMenu(names) = action {
            return self.find_menu(names);
        }
        let id = match action {
            Action::Press(id) | Action::DoubleClick(id) | Action::RightClick(id) => *id,
            Action::Key(id, _) | Action::Type(id, _) | Action::Also(id) => *id,
            Action::Replace { control: id, .. } | Action::Select(id, _) => *id,
            Action::ReadText(id) | Action::Drag { from: id, .. } | Action::SetValue(id, _) => *id,
            // Nothing in the list is there.
            Action::ClickAt { .. } | Action::DragAt { .. } | Action::Scroll { .. } => ControlId(0),
            other => panic!("{other:?}"),
        };
        Ok(Target {
            app: self.app(),
            window: Some(self.window()),
            control: self.controls.iter().find(|it| it.id == id).cloned(),
            pressed_by_key: self.pressed_by_key.clone(),
            language: Some("en".into()),
            complete: true,
            ..Target::default()
        })
    }

    fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
        signal.check()?;
        if let Some(trouble) = self.fails_once.take() {
            return Err(trouble);
        }
        if let Some(trouble) = &self.fails {
            return Err(trouble.clone());
        }
        let action = approved.action().clone();
        self.change_menu(&action);
        // As a field does it.
        if let Action::Key(id, keys) = &action
            && keys.main
            && keys.key == "a"
        {
            let field = self.controls.iter().find(|it| it.id == *id);
            self.marked = field.and_then(|it| it.value.clone());
        }
        if let Action::Type(id, new) = &action {
            let field = self.controls.iter_mut().find(|it| it.id == *id);
            if let Some(value) = field.and_then(|it| it.value.as_mut()) {
                if self.marked.as_ref() == Some(value) {
                    (self.marked, self.caret) = (None, None);
                    value.clear();
                }
                let at = self.caret.unwrap_or(value.len());
                value.insert_str(at, new);
                self.caret = self.caret.map(|at| at + new.len());
                *value = self.takes.map_or(value.clone(), |takes| takes(value));
            }
            for control in &mut self.controls {
                control.focused = control.id == *id;
            }
        }
        if let (Action::SetValue(id, new), Some(takes)) = (&action, self.takes) {
            let field = self.controls.iter_mut().find(|it| it.id == *id);
            field.unwrap().value = Some(takes(new));
        }
        let begins_a_line = |keys: &Keys| keys.key == "return" && keys.shift;
        if let Action::Key(id, keys) = &action
            && begins_a_line(keys)
        {
            let field = self.controls.iter_mut().find(|it| it.id == *id);
            if let Some(value) = field.and_then(|it| it.value.as_mut()) {
                value.push('\n');
            }
        }
        if let Action::Key(_, keys) = &action
            && keys.key == "backspace"
            && let Some(marked) = self.marked.take()
        {
            let value = self.controls[0].value.as_mut().unwrap();
            let at = value.find(&marked).unwrap();
            value.replace_range(at..at + marked.len(), "");
            self.caret = self.caret.map(|_| at);
        }
        if let Action::Select(_, words) = &action {
            self.marked = Some(words.clone());
        }
        if matches!(action, Action::Scroll { .. }) && self.moves > 0 {
            self.moves -= 1;
            for control in &mut self.controls {
                control.place.y -= 40.0;
            }
        }
        if let Action::Replace { control, old, new } = &action {
            let field = self.controls.iter_mut().find(|it| it.id == *control);
            let field = field.unwrap();
            let value = field.value.take().unwrap();
            let after = crate::passage::replaced(&value, old, new).unwrap();
            let place = crate::passage::only_place(&value, old).unwrap();
            let moved = |at| crate::passage::caret_after(at, place, value.len(), after.len());
            self.caret = self.caret.and_then(moved);
            field.value = Some(after);
        }
        if self.can_copy
            && matches!(&action, Action::Key(_, keys) if ["c", "x"].contains(&keys.key.as_str()))
        {
            self.copies = self.copies.map(|copies| copies + 1);
        }
        let text = matches!(action, Action::ReadText(_)).then(|| self.long.clone());
        let is_back = matches!(action, Action::Replace { .. }) && self.caret.is_some();
        self.did.push(action);
        if let Some(change) = self.after_the_first.take() {
            change(self);
        }
        if is_back {
            return Ok(Some(String::new()));
        }
        match text {
            Some(text) if text.is_empty() => Err(Trouble::Failed("It has no text.".into())),
            text => Ok(text),
        }
    }

    fn copies(&mut self) -> Option<u64> {
        self.copies
    }

    fn in_front(&mut self) -> Option<InFront> {
        Some(InFront {
            pid: self.app().pid,
            window: self.window,
        })
    }

    fn out_of_sight(&mut self, _: &Look, controls: &[ControlId]) -> Vec<ControlId> {
        self.asked_about = controls.len();
        self.hidden.clone()
    }

    fn settle(&mut self, _: Duration) -> Settled {
        Settled::Quiet
    }
}

struct Nobody;

impl Person for Nobody {
    fn show(&mut self, _: Scene) {}

    fn allows(&mut self, _: &Question, _: bool, _: &Signal) -> Consent {
        Consent::No
    }

    fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<crate::Wish> {
        None
    }

    fn wait_for_resume(&mut self, _: &Signal) {}

    fn added(&mut self) -> Vec<crate::Wish> {
        vec![]
    }
}

/// Says yes to everything.
struct Willing;

impl Person for Willing {
    fn show(&mut self, _: Scene) {}

    fn allows(&mut self, _: &Question, _: bool, _: &Signal) -> Consent {
        Consent::Yes
    }

    fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<crate::Wish> {
        None
    }

    fn wait_for_resume(&mut self, _: &Signal) {}

    fn added(&mut self) -> Vec<crate::Wish> {
        vec![]
    }
}

type Judge = dyn Fn(&Action, &Target, &Told) -> Verdict;

fn carry_out(touch: &Touch, desk: &mut Desk, system: Option<System>, judge: &Judge) -> Touched {
    carry_out_with(&mut Nobody, touch, desk, system, judge)
}

fn carry_out_with(
    person: &mut dyn Person,
    touch: &Touch,
    desk: &mut Desk,
    system: Option<System>,
    judge: &Judge,
) -> Touched {
    let told = Told {
        words: Some("as I said".into()),
        ..Told::default()
    };
    ask_for(touch, &told, person, desk, system, judge)
}

fn carry_out_as_told(
    touch: &Touch,
    desk: &mut Desk,
    system: Option<System>,
    judge: &Judge,
    told: &Told,
) -> Touched {
    ask_for(touch, told, &mut Nobody, desk, system, judge)
}

fn ask_for(
    touch: &Touch,
    told: &Told,
    person: &mut dyn Person,
    desk: &mut Desk,
    system: Option<System>,
    judge: &Judge,
) -> Touched {
    let mut last = desk.last.take();
    let mut hands = Hands {
        desktop: desk,
        person,
        judge,
        signal: &Signal::default(),
        presenter: None,
        did: false,
        entered: false,
    };
    let end = touch.carry_out(told, system, &mut hands, &mut last);
    let (did, entered) = (hands.did, hands.entered);
    desk.last = last;
    desk.has_done = did;
    desk.has_entered = entered;
    end
}

fn says(text: &str, desk: &mut Desk) -> Touched {
    let touch = read(text).unwrap_or_else(|| panic!("{text}"));
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    carry_out(&touch, desk, Some(System::Mac), &go)
}

/// Each below the one before.
fn controls(names: &[(Role, &str)]) -> Vec<Control> {
    let control = |(at, (role, name)): (usize, &(Role, &str))| Control {
        id: ControlId(u32::try_from(at).unwrap() + 1),
        role: *role,
        name: (*name).into(),
        enabled: true,
        place: Place {
            x: 10.0,
            y: at as f32 * 40.0,
            width: 100.0,
            height: 30.0,
        },
        ..Control::default()
    };
    names.iter().enumerate().map(control).collect()
}

fn done(text: &str) -> Touched {
    Touched::Over(Outcome::Done(text.into()))
}

#[test]
fn a_click_is_understood_in_the_ways_that_people_say_it() {
    for text in [
        "click save",
        "Click Save.",
        "click on the Save",
        "Press save, please",
        "please tap on save",
        "Can you click on save?",
        "hit save now",
    ] {
        let expected = Touch::Named("save".into(), How::Press);
        assert_eq!(read(text), Some(expected), "{text}");
    }
    for (text, name, how) in [
        ("double click the report", "report", How::DoubleClick),
        ("Right-click on the report", "report", How::RightClick),
        ("press the search field", "search field", How::Press),
    ] {
        assert_eq!(read(text), Some(Touch::Named(name.into(), how)), "{text}");
    }
    for text in ["show numbers", "Show me the numbers.", "Numbers"] {
        assert_eq!(read(text), Some(Touch::ShowNumbers), "{text}");
    }
}

/// A page with this title, and what is on it.
fn page(title: &str, on_it: &[(Role, &str)]) -> Desk {
    let mut all = controls(&[&[(Role::Group, title)], on_it].concat());
    all[0].frame = true;
    all[0].place = Desk::default().window().place;
    Desk::browser(all)
}

/// It would land on whatever lies in the middle, and nobody has judged that.
#[test]
fn a_click_is_never_meant_for_the_whole_page() {
    for (text, title, on_it) in [
        ("click contact", "Contact", (Role::Link, "Contact us")),
        (
            "click flights",
            "Flights to Rome",
            (Role::Link, "All flights"),
        ),
        ("click contact", "Contact", (Role::Heading, "Contact")),
        (
            "right click flights",
            "Flights",
            (Role::Link, "All flights"),
        ),
    ] {
        let mut desk = page(title, &[on_it]);
        says(text, &mut desk);
        assert_eq!(desk.pressed(), [on_it.1], "{text}");
    }
    for text in [
        "click rome",
        "click flights to rome",
        "double click rome",
        "right click rome",
        "also click rome",
    ] {
        let mut desk = page("Flights to Rome", &[(Role::Link, "Contact us")]);
        assert_eq!(says(text, &mut desk), Touched::Nothing, "{text}");
        assert!(desk.did.is_empty(), "{text}");
    }
}

/// A browser names the tab like the page, and it is open already.
#[test]
fn the_open_tab_counts_only_if_nothing_else_is_called_so() {
    let tabs = |value: Option<&str>, others: &[(Role, &str)]| {
        let mut all = controls(&[&[(Role::Tab, "Contact")], others].concat());
        all[0].value = value.map(String::from);
        Desk::browser(all)
    };
    let link = [(Role::Link, "Contact us")];
    for (value, others, pressed) in [
        (Some("selected"), &link[..], "Contact us"),
        (Some("selected"), &[], "Contact"),
        (None, &link[..], "Contact"),
    ] {
        let mut desk = tabs(value, others);
        says("click contact", &mut desk);
        assert_eq!(desk.pressed(), [pressed], "{value:?} {others:?}");
    }
}

fn wants(text: &str) -> Touched {
    Touched::Over(Outcome::Said(text.into()))
}

/// Nobody who only listens would notice that nothing was saved.
#[test]
fn nothing_is_called_saved_while_the_app_still_asks() {
    let asks = wants(ASKS);
    let page = || Desk::browser(controls(&[(Role::Button, "Reload")]));
    for (said, done_text) in [
        ("save", "Saved in the app in front"),
        ("close tab", "Closed the tab"),
    ] {
        // It comes up a moment later.
        for looks in [1, 3] {
            let mut desk = page();
            let dialog = Window {
                id: WindowId(9),
                dialog: true,
                ..desk.window()
            };
            desk.then = Some((looks, dialog));
            assert_eq!(says(said, &mut desk), asks, "{said}");
        }
        assert_eq!(says(said, &mut page()), done(done_text));
        // Another tab is there, or the title says that it is saved.
        let mut desk = page();
        let next = Window {
            title: "Weather".into(),
            ..desk.window()
        };
        desk.then = Some((1, next));
        assert_eq!(says(said, &mut desk), done(done_text));
        assert_eq!(desk.looked, 2, "it does not wait any longer");
    }
    // It was there before, and "save" did not end it.
    let mut desk = page();
    let dialog = Window {
        dialog: true,
        ..desk.window()
    };
    desk.then = Some((0, dialog));
    assert_eq!(says("save", &mut desk), asks);
}

#[test]
fn nothing_is_called_copied_if_nothing_was() {
    let desk = |copies, can_copy| Desk {
        copies,
        can_copy,
        ..Desk::new(controls(&[(Role::TextArea, "Note")]))
    };
    let nothing = wants("Nothing was copied.\nSelect something first.");
    for (said, done_text) in [("copy", "Copied"), ("cut that", "Cut")] {
        assert_eq!(says(said, &mut desk(Some(7), false)), nothing);
        assert_eq!(says(said, &mut desk(Some(7), true)), done(done_text));
        assert_eq!(
            says(said, &mut desk(None, false)),
            done(done_text),
            "nobody can tell"
        );
    }
    assert_eq!(says("paste", &mut desk(Some(7), false)), done("Pasted"));
}

/// "Try again" is only for what has left nothing behind.
#[test]
fn it_is_known_whether_a_second_time_would_be_one_too_many() {
    let desk = |fails| Desk {
        copies: Some(7),
        fails,
        ..Desk::new(controls(&[
            (Role::TextArea, "Note"),
            (Role::Button, "Send"),
        ]))
    };
    for (said, fails, expected) in [
        ("press delete", None, true),
        ("click send", None, true),
        ("click send", Some(Trouble::Unclear), true),
        ("click send", Some(Trouble::NoAnswer), false),
        ("click post", None, false),
        // They select something and say it once more.
        ("copy", None, false),
    ] {
        let mut desk = desk(fails);
        says(said, &mut desk);
        assert_eq!(desk.has_done, expected, "{said}");
    }
}

/// "Undo that" is no undo key then: the message is gone, or the form is.
#[test]
fn it_is_known_whether_return_only_began_a_new_line() {
    let desk = |role, name, is_focused| {
        let mut controls = controls(&[(role, name)]);
        controls[0].focused = is_focused;
        controls[0].value = Some("See you at five".into());
        Desk::new(controls)
    };
    let real = |action: &Action, target: &Target, told: &Told| {
        Rules::default().judge(action, target, told)
    };
    let says = |words: &str, desk: &mut Desk| {
        let (touch, told) = (read(words).unwrap(), Told::default());
        ask_for(&touch, &told, &mut Willing, desk, Some(System::Mac), &real);
        assert_eq!(desk.did.len(), usize::from(desk.fails.is_none()), "{words}");
        desk.has_entered
    };
    let elsewhere = |role, name| says("press enter", &mut desk(role, name, true));
    assert!(!elsewhere(Role::TextArea, "Body"));
    assert!(elsewhere(Role::TextArea, "Message Sam"), "it sent the text");
    assert!(elsewhere(Role::TextField, "Name"));
    assert!(elsewhere(Role::Row, "Letter to Sam"));
    let mut button = desk(Role::TextArea, "Body", true);
    button.pressed_by_key = Some(controls(&[(Role::Button, "Next")]).remove(0));
    assert!(says("press enter", &mut button));
    // Nobody knows where it went, or it was no Return, or it did not happen.
    assert!(!says("press enter", &mut desk(Role::Button, "Next", false)));
    assert!(!says(
        "press backspace",
        &mut desk(Role::TextField, "Name", true)
    ));
    let mut fails = desk(Role::TextField, "Name", true);
    fails.fails = Some(Trouble::NoAnswer);
    assert!(!says("press enter", &mut fails));
}

#[test]
fn a_choice_is_made_with_the_words_that_people_use() {
    let form = || {
        let mut controls = controls(&[
            (Role::MenuItem, "India"),
            (Role::MenuItem, "Indian Ocean Territory"),
            (Role::CheckBox, "I agree"),
            (Role::Switch, "Dark mode"),
            (Role::Button, "Choose file"),
            (Role::Link, "Weather"),
            (Role::Button, "Off"),
        ]);
        controls[6].enabled = false;
        Desk::new(controls)
    };
    let tick = |id, value: &str| Action::SetValue(ControlId(id), value.into());
    let press = |id| Action::Press(ControlId(id));
    for (said, action, answer) in [
        ("select India", press(1), "Pressed India"),
        ("choose India, please", press(1), "Pressed India"),
        ("tick I agree", tick(3, "on"), "Pressed I agree"),
        ("check the I agree box", tick(3, "on"), "Pressed I agree"),
        ("uncheck I agree", tick(3, "off"), "Pressed I agree"),
        ("untick dark mode", tick(4, "off"), "Pressed Dark mode"),
        ("choose file", press(5), "Pressed Choose file"),
    ] {
        let mut desk = form();
        assert_eq!(says(said, &mut desk), done(answer), "{said}");
        assert_eq!(desk.did, [action], "{said}");
    }
    // Only a whole name, and only what has a tick gets one. All of this can mean something else.
    for said in [
        "select Ocean",
        "check the weather",
        "pick a restaurant",
        "select off",
        "tick the box",
    ] {
        let mut desk = form();
        assert_eq!(says(said, &mut desk), Touched::Nothing, "{said}");
        assert!(desk.did.is_empty());
    }
    let mut one = Desk::new(controls(&[
        (Role::CheckBox, "I agree"),
        (Role::Button, "Send"),
    ]));
    // "Is it right?"
    for said in ["check it", "check this", "check that", "check one"] {
        assert_eq!(read(said), None, "{said}");
    }
    assert!(one.did.is_empty());
    assert_eq!(says("tick it", &mut one), done("Pressed I agree"));
    assert_eq!(read("select"), None);
}

/// The others would go silent, and still hear everything.
#[test]
fn in_a_call_mute_means_the_own_microphone() {
    let call = |said: &str, names: &[(Role, &str)], apps: &[&str]| {
        let mut desk = Desk::new(controls(names));
        let apps = apps.iter().map(|app| app.to_string()).collect();
        let touch = in_a_call(said, apps).unwrap_or_else(|| panic!("{said}"));
        let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
        let end = carry_out(&touch, &mut desk, Some(System::Mac), &go);
        (end, desk.did)
    };
    const HERE: [&str; 1] = ["com.example.notes"];
    let press = |id| vec![Action::Press(ControlId(id))];
    let set = |id, value: &str| vec![Action::SetValue(ControlId(id), value.into())];
    use Role::{Button, CheckBox, Switch};
    for (said, names, action) in [
        ("Mute.", vec![(Button, "Leave"), (Button, "Mute")], press(2)),
        (
            "mute it please",
            vec![(Button, "Turn off microphone (Ctrl+D)")],
            press(1),
        ),
        (
            "unmute",
            vec![(Button, "Unmute my microphone, currently muted")],
            press(1),
        ),
        ("mute", vec![(Switch, "Microphone")], set(1, "off")),
        ("unmute", vec![(Switch, "Microphone")], set(1, "on")),
        ("mute", vec![(CheckBox, "Mute")], set(1, "on")),
        ("unmute", vec![(CheckBox, "Mute")], set(1, "off")),
        ("mute me", vec![(Button, "Mute")], press(1)),
        ("Mute my mic, please.", vec![(Button, "Mute")], press(1)),
        ("unmute me", vec![(Button, "Unmute")], press(1)),
        ("unmute myself", vec![(Button, "Unmute")], press(1)),
        ("unmute my microphone", vec![(Button, "Unmute")], press(1)),
        ("mic off", vec![(Button, "Mute")], press(1)),
        ("Turn my mic on", vec![(Button, "Unmute")], press(1)),
        ("turn off my microphone", vec![(Button, "Mute")], press(1)),
        ("mute करो", vec![(Button, "Mute")], press(1)),
        ("mic off pannunga", vec![(Button, "Mute")], press(1)),
        ("मेरा mic चालू करो", vec![(Button, "Unmute")], press(1)),
    ] {
        let (end, did) = call(said, &names, &HERE);
        assert!(
            matches!(end, Touched::Over(Outcome::Done(_))),
            "{said}: {end:?}"
        );
        assert_eq!(did, action, "{said} {names:?}");
    }
    // Nobody can tell which one it is, or whether it is the call at all.
    for (names, apps) in [
        (vec![(Button, "Mute"), (Button, "Mute")], &HERE[..]),
        (vec![(Button, "Mute all"), (Button, "Turn off")], &HERE),
        (vec![(Button, "Unmute")], &HERE),
        (vec![(Button, "Mute")], &["com.example.call"]),
        (vec![(Button, "Mute")], &[]),
    ] {
        let (end, did) = call("mute", &names, apps);
        let Touched::Over(Outcome::Said(why)) = end else {
            panic!("{names:?}: {end:?}")
        };
        assert!(why.contains("mute the sound"), "{why}");
        assert!(did.is_empty(), "{names:?}");
    }
    let mut off = controls(&[(Role::Button, "Mute"), (Role::Button, "Mute")]);
    off[0].enabled = false;
    let (found, _) = names::of_microphone(false, &off).unwrap();
    assert_eq!(found.id, off[1].id, "the other one cannot be pressed");
    for other in [
        "mute the sound",
        "mute my computer",
        "louder",
        "click mute",
        "mute Sam",
        "unmute my computer",
        "turn off the microphone of Sam",
        "mic",
        "आवाज़ बंद करो",
        "volume mute pannu",
    ] {
        assert_eq!(in_a_call(other, vec![]), None, "{other}");
    }
}

/// They may have looked at the question for a while, or speak slowly.
#[test]
fn a_text_stays_open_while_the_person_answers_or_speaks() {
    let hello = || {
        let mut controls = controls(&[(Role::TextArea, "Note")]);
        (controls[0].focused, controls[0].value) = (true, Some(String::new()));
        let mut desk = Desk::new(controls);
        assert_eq!(says("type See you at five", &mut desk), done("Typed it"));
        desk
    };
    let long_ago = |typed: &mut Typed| typed.since -= Duration::from_secs(61);
    let mut desk = hello();
    let mut last = desk.last.take().unwrap();
    long_ago(&mut last);
    let judge = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let mut hands = Hands {
        desktop: &mut desk,
        person: &mut Nobody,
        judge: &judge,
        signal: &Signal::default(),
        presenter: None,
        did: false,
        entered: false,
    };
    let (outcome, _) = last.go_on("and bring Kim", &Told::default(), None, &mut hands);
    assert_eq!(outcome, Outcome::Done("Typed it".into()));
    assert_eq!(
        desk.controls[0].value.as_deref(),
        Some("See you at five and bring Kim")
    );

    let mut last = hello().last.unwrap();
    last.since -= Duration::from_secs(40);
    last.begins_to_go_on();
    last.since -= Duration::from_secs(40);
    assert!(
        last.is_recent(),
        "forty seconds of thinking, and then a long sentence"
    );
    long_ago(&mut last);
    last.begins_to_go_on();
    assert!(!last.is_recent());
}

#[test]
fn a_message_can_end_with_thanks() {
    let spoken = |words: &str| crate::Wish::spoken(words, None);
    for words in ["Thank you so much.", "Thanks a lot!", "Thank you."] {
        assert!(
            says_thanks(&spoken(words)) && may_go_on(&spoken(words)),
            "{words}"
        );
    }
    for words in [
        "Great.",
        "Okay.",
        "No thanks.",
        "Hmm.",
        "Good night.",
        "Stop.",
    ] {
        assert!(
            !says_thanks(&spoken(words)) && !may_go_on(&spoken(words)),
            "{words}"
        );
    }
    assert!(!says_thanks(&spoken("Thank Kim for the tickets.")));
}

#[test]
fn text_goes_where_the_caret_is_or_into_the_named_field() {
    let fields = || {
        let mut controls = controls(&[
            (Role::TextField, "Search"),
            (Role::TextArea, "Note"),
            (Role::Button, "Save"),
        ]);
        controls[1].focused = true;
        controls
    };
    let typed = |text: &str, controls: Vec<Control>| {
        let mut desk = Desk::new(controls);
        let end = says(text, &mut desk);
        let field = |action: &Action| match action {
            Action::Type(id, text) => (id.0, text.clone()),
            other => panic!("{other:?}"),
        };
        (end, desk.did.iter().map(field).collect::<Vec<_>>())
    };
    let hello = |field| (done("Typed it"), vec![(field, "Hello".to_string())]);
    assert_eq!(typed("type Hello", fields()), hello(2));
    assert_eq!(
        typed("type Hello into the search field", fields()),
        hello(1)
    );
    // On a button, letters are shortcuts.
    let mut on_a_button = fields();
    on_a_button[1].focused = false;
    on_a_button[2].focused = true;
    let nothing = (Touched::Nothing, vec![]);
    assert_eq!(typed("type Hello", on_a_button), nothing);
    assert_eq!(typed("type Hello into the title field", fields()), nothing);
    let mut off = fields();
    off[1].enabled = false;
    assert_eq!(typed("type Hello", off), nothing);
}

/// Otherwise the shop looks for "red hats shoes" and finds nothing.
#[test]
fn a_new_search_takes_the_place_of_the_last_one() {
    let typed = |name: &str, old: &str, focused: bool, said: &[&str]| {
        let mut controls = controls(&[(Role::TextField, name), (Role::Button, "Go")]);
        controls[0].value = Some(old.into());
        controls[0].focused = focused;
        let mut desk = Desk::new(controls);
        for said in said {
            let end = says(said, &mut desk);
            assert!(
                matches!(end, Touched::Over(Outcome::Done(_))),
                "{said}: {end:?}"
            );
        }
        let did = desk.did.iter().map(|it| match it {
            Action::Key(_, keys) if keys.main && keys.key == "a" => "all".to_owned(),
            Action::Key(_, keys) => keys.key.clone(),
            Action::Type(_, text) => text.clone(),
            other => panic!("{other:?}"),
        });
        did.collect::<Vec<_>>()
    };
    let into_search = "type shoes in the search field";
    for focused in [true, false] {
        for name in [
            "Search",
            "Search the shop",
            "Find in page",
            "Filter by name",
        ] {
            let said = format!("type shoes in the {} field", name.to_lowercase());
            assert_eq!(typed(name, "red hats", focused, &[&said]), ["all", "shoes"]);
        }
        assert_eq!(typed("Search", "", focused, &[into_search]), ["shoes"]);
        let into_title = "type shoes in the title field";
        let title = typed("Title", "Red hats", focused, &[into_title]);
        assert_eq!(title, [if focused { "shoes" } else { " shoes" }]);
    }
    let then = |more: &[&str]| {
        let said = [&[into_search], more].concat();
        typed("Search", "red hats", true, &said)[2..].to_vec()
    };
    // They go on with their own search.
    let more = "type for men in the search field";
    assert_eq!(then(&[more]), [" for men"]);
    assert_eq!(then(&["type for men"]), [" for men"]);
    // It was sent.
    assert_eq!(then(&["press enter", more]), ["return", "all", "for men"]);
    let anywhere = typed("Search", "red hats", true, &["type shoes"]);
    assert_eq!(anywhere, ["shoes"]);
}

/// There these keys begin to forward the mail.
#[test]
fn nothing_is_found_with_keys_that_forward_a_mail() {
    let find = |app: &'static str| {
        let mut desk = Desk::new(controls(&[(Role::Button, "Reply")]));
        desk.controls[0].focused = true;
        desk.app = app;
        let end = says("find on this page", &mut desk);
        (end, desk.did.len())
    };
    let (end, pressed) = find("outlook.exe");
    let Touched::Over(Outcome::Said(why)) = end else {
        panic!("{end:?}")
    };
    assert!(why.contains("forward") && pressed == 0, "{why}");
    assert_eq!(find("com.example.notes").1, 1);
}

/// What was typed, into which field. Nothing if the AI gets the words.
fn types(text: &str, fields: &[&str], focused: usize) -> Option<(String, String)> {
    let fields: Vec<_> = fields.iter().map(|it| (Role::TextField, *it)).collect();
    let mut controls = controls(&fields);
    controls[focused].focused = true;
    let mut desk = Desk::new(controls);
    let wish = crate::Wish::spoken(text, None);
    let end = says(&wish.words, &mut desk);
    let Some(Action::Type(id, text)) = desk.did.pop() else {
        assert_eq!(end, Touched::Nothing, "{text}");
        return None;
    };
    assert_eq!(end, done("Typed it"));
    let field = desk.controls.iter().find(|it| it.id == id).unwrap();
    Some((field.name.clone(), text))
}

/// The caret is in "To", and the subject would stand there with "in the subject line" behind it.
#[test]
fn where_the_text_belongs_is_no_part_of_it() {
    const MAIL: [&str; 5] = ["To", "Subject", "Message body", "Find", "Tea"];
    for (said, field, text) in [
        (
            "Type Invoice for May in the subject line.",
            "Subject",
            "Invoice for May",
        ),
        (
            "Type Invoice for May in the subject.",
            "Subject",
            "Invoice for May",
        ),
        ("type \u{201c}Hi\u{201d} into the subject", "Subject", "Hi"),
        (
            "type a cup in the pot in the subject",
            "Subject",
            "a cup in the pot",
        ),
        (
            "type hello into the message field please",
            "Message body",
            "hello",
        ),
        // Nothing here is called like that, so it belongs to the text.
        ("type we met in the park", "To", "we met in the park"),
        (
            "type all is well in the end",
            "To",
            "all is well in the end",
        ),
    ] {
        assert_eq!(
            types(said, &MAIL, 0),
            Some((field.into(), text.into())),
            "{said}"
        );
    }
    for said in [
        "Type hello in the message",
        "Type Hi Sam in the chat",
        "type Plan in the title",
        "type hello in the front line",
    ] {
        assert_eq!(types(said, &MAIL, 0), None, "only the AI can tell: {said}");
    }
    let two = ["To", "Subject", "Subject"];
    assert_eq!(types("type hello in the subject", &two, 0), None);
}

/// Says both one after the other. `now` is what the field with the caret holds then. Returns what the second one typed.
fn after(first: &str, now: Option<&str>, second: &str) -> String {
    let mut desk = Desk::new(controls(&[
        (Role::TextArea, "Note"),
        (Role::TextField, "Title"),
    ]));
    desk.controls[0].focused = true;
    assert_eq!(says(first, &mut desk), done("Typed it"));
    desk.controls[0].value = now.map(Into::into);
    says(second, &mut desk);
    match desk.did.pop() {
        Some(Action::Type(_, text)) => text,
        other => panic!("{other:?}"),
    }
}

/// "See you at fiveBring the tickets".
#[test]
fn a_text_after_a_text_begins_with_a_space_if_it_needs_one() {
    for now in [
        Some("See you at five"),
        Some("See you at five\n"),
        Some("See you at five\n\nSam Miller"),
        Some("Hi Sam. See you at five"),
        Some("SEE YOU at five"),
        // The field does not tell.
        None,
    ] {
        let text = after("type See you at five", now, "type Bring the tickets");
        assert_eq!(text, " Bring the tickets", "{now:?}");
    }
    let by_hand = "See you at five, or six";
    assert_eq!(
        after("type See you at five", Some(by_hand), "type or seven"),
        " or seven"
    );
    for (now, second, text) in [
        ("See you at five ", "type Bring it", "Bring it"),
        ("See you at five", "type , not six", ", not six"),
        // The person has deleted it, or another field has the caret by now.
        ("", "type Bring it", "Bring it"),
        ("Dear Sam", "type Bring it", "Bring it"),
        (
            "See you at five",
            "type Bring it in the title field",
            "Bring it",
        ),
    ] {
        assert_eq!(
            after("type See you at five", Some(now), second),
            text,
            "{now}"
        );
    }
    assert_eq!(after("type 明日", Some("明日"), "type 五時"), "五時");
}

/// The person has written it by hand, or dictated it with the key.
#[test]
fn a_space_comes_behind_a_text_that_was_there_already() {
    for (caret, focus, text) in [
        (Some(16), 0, " Bring it"),
        (Some(3), 0, " Bring it"),
        (Some(4), 0, "Bring it"),
        (Some(0), 0, "Bring it"),
        // The app does not say where the caret is.
        (None, 0, "Bring it"),
        // Whoever comes to a field is at the end of its text.
        (None, 1, " Bring it"),
    ] {
        let mut desk = writing("See you at five.");
        desk.controls[0].focused = focus == 0;
        desk.controls[1].focused = focus == 1;
        desk.caret = caret;
        assert_eq!(
            says("type Bring it in the note", &mut desk),
            done("Typed it")
        );
        let typed = Action::Type(ControlId(1), text.into());
        assert_eq!(desk.did, [typed], "{caret:?} {focus}");
    }
}

/// The person can also put it elsewhere by hand.
#[test]
fn where_the_caret_is_counts_more_than_what_was_typed_last() {
    for (by_key, caret, text) in [
        (true, 3, " all"),
        (true, 8, "all"),
        (false, 3, " all"),
        (false, 8, "all"),
    ] {
        let mut desk = writing("");
        desk.caret = Some(0);
        says("type See you at five", &mut desk);
        if by_key {
            says("press left", &mut desk);
        }
        desk.controls[0].value = Some("See you at five".into());
        desk.caret = Some(caret);
        says("type all", &mut desk);
        let typed = Action::Type(ControlId(1), text.into());
        assert_eq!(desk.did.last(), Some(&typed), "{by_key} {caret}");
    }
}

/// After that, only the person sees where the caret stands.
#[test]
fn after_a_key_no_space_is_added() {
    let mut desk = Desk::new(controls(&[(Role::TextArea, "Note")]));
    desk.controls[0].focused = true;
    says("type Hi Sam", &mut desk);
    desk.controls[0].value = Some("Hi Sam\n".into());
    says("press left", &mut desk);
    says("type See you", &mut desk);
    assert_eq!(
        desk.did.last(),
        Some(&Action::Type(ControlId(1), "See you".into()))
    );
}

fn writing(value: &str) -> Desk {
    let mut desk = Desk::new(controls(&[
        (Role::TextArea, "Note"),
        (Role::TextField, "Subject"),
    ]));
    desk.controls[0].focused = true;
    desk.controls[0].value = Some(value.into());
    desk
}

/// Many fields have room for the digits of a number and for nothing else, and what comes too late is gone without a word.
#[test]
fn a_spoken_number_is_there_in_full_or_openctrl_says_so() {
    let number = |value: &str, takes: fn(&str) -> String| {
        let mut desk = writing(value);
        desk.controls[0].role = Role::TextField;
        desk.takes = Some(takes);
        desk
    };
    let twelve = |text: &str| text.chars().take(12).collect();
    let missing = || Touched::Over(Outcome::Said("This field did not take all of it.".into()));

    let mut desk = number("", twelve);
    assert_eq!(says("type 1234 5678 9012", &mut desk), done("Typed it"));
    assert_eq!(desk.controls[0].value.as_deref(), Some("123456789012"));
    // What comes next belongs behind the number that is there now.
    desk.takes = None;
    assert_eq!(says("type 34", &mut desk), done("Typed it"));
    let value = desk.controls[0].value.clone().unwrap();
    assert!(value.starts_with("123456789012"), "{value}");

    // Not even without the gaps, and nothing that stood there is lost.
    let ten = |text: &str| text.chars().take(10).collect();
    assert_eq!(says("type 1234 5678 9012", &mut number("", ten)), missing());
    let mut other = number("No. ", twelve);
    assert_eq!(says("type 1234 5678 9012", &mut other), missing());
    let value = other.controls[0].value.as_deref();
    assert!(value.is_some_and(|it| it.starts_with("No. ")), "{value:?}");

    // A field that cannot be set is no other trouble for the person: a part of the number is there.
    let mut locked = number("", twelve);
    locked.after_the_first = Some(|desk| desk.fails = Some(Trouble::Failed("No value.".into())));
    assert_eq!(says("type 1234 5678 9012", &mut locked), missing());

    // One step is enough if it is all there, however the field writes it, or if the field says nothing about itself.
    for takes in [
        |text: &str| text.to_owned(),
        |text: &str| text.replace(' ', "-"),
        |_: &str| String::new(),
    ] {
        let mut desk = number("", takes);
        assert_eq!(says("type 1234 5678 9012", &mut desk), done("Typed it"));
        assert_eq!(desk.did.len(), 1);
    }
    // Words are read by whoever said them.
    let mut words = number("", twelve);
    assert_eq!(
        says("type the key is under the mat", &mut words),
        done("Typed it")
    );
    assert_eq!(words.did.len(), 1);
}

fn change(old: &str, new: &str) -> Action {
    Action::Replace {
        control: ControlId(1),
        old: old.into(),
        new: new.into(),
    }
}

/// The first box would keep one digit, and the others would stay empty.
#[test]
fn a_spoken_code_goes_into_its_boxes() {
    let mut desk = Desk::new(crate::boxes::tests::boxes(6, 1, (40.0, 48.0)));
    desk.controls[0].focused = true;
    let judged = Rc::new(RefCell::new(Vec::new()));
    let seen = judged.clone();
    let go = move |action: &Action, target: &Target, told: &Told| {
        seen.borrow_mut().push(told.boxes.clone());
        fake::go(action, target)
    };
    let touch = read("type 482913").unwrap();
    let end = carry_out(&touch, &mut desk, Some(System::Mac), &go);
    assert_eq!(end, done("Typed it"));
    let part = |at: u32, digit: &str| Action::Type(ControlId(at), digit.into());
    let parts = ["4", "8", "2", "9", "1", "3"];
    let parts: Vec<_> = (1..).zip(parts).map(|(at, it)| part(at, it)).collect();
    assert_eq!(desk.did, parts);
    let first = Boxes {
        whole: "482913".into(),
        has_begun: false,
    };
    let after = Boxes {
        has_begun: true,
        ..first.clone()
    };
    let judged: Vec<_> = judged.take().into_iter().flatten().collect();
    assert_eq!(judged[0], first);
    assert!(judged[1..].iter().all(|it| *it == after) && judged.len() == 6);
}

#[test]
fn words_in_the_field_with_the_caret_are_changed_and_nothing_else() {
    let mut desk = writing("See you at five, maybe");
    assert_eq!(
        says("Replace Five with six.", &mut desk),
        done("Changed it")
    );
    assert_eq!(
        says("delete the word maybe", &mut desk),
        done("Took it out")
    );
    assert_eq!(says("select the word you", &mut desk), done("Selected it"));
    let selected = Action::Select(ControlId(1), "you".into());
    assert_eq!(
        desk.did,
        [change("five", "six"), change(" maybe", ""), selected]
    );

    // For the AI. It may be about something else, or about another field.
    for said in [
        "replace seven with six",
        "replace six with five in the subject",
        "insert Kim after you in the subject",
        "scratch that",
    ] {
        assert_eq!(says(said, &mut desk), Touched::Nothing, "{said}");
    }
    assert_eq!(desk.did.len(), 3);
    desk.controls[0].focused = false;
    assert_eq!(says("replace six with five", &mut desk), Touched::Nothing);

    let mut desk = writing("yes, yes");
    match says("replace yes with no", &mut desk) {
        Touched::Over(Outcome::Said(why)) => assert!(why.contains("more than once"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert!(desk.did.is_empty());
}

/// The list shows only the beginning of it.
#[test]
fn a_long_text_is_read_to_its_end_before_something_in_it_is_changed() {
    let mut desk = writing("See you");
    desk.controls[0].value = Some("See you\u{2026}".into());
    desk.long = "See you at five".into();
    says("select the word five", &mut desk);
    let select = Action::Select(ControlId(1), "five".into());
    assert_eq!(desk.did, [Action::ReadText(ControlId(1)), select]);
}

/// Whoever dictates has something changed, and then goes on.
#[test]
fn after_a_change_the_next_words_come_behind_the_text() {
    let mut desk = writing("");
    says("type See you at five", &mut desk);
    says("type Bring the tickets", &mut desk);
    says("replace tickets with drinks", &mut desk);
    let end = Action::Key(
        ControlId(1),
        Keys {
            key: "down".into(),
            main: true,
            ..Keys::default()
        },
    );
    assert_eq!(desk.did[2..], [change("tickets", "drinks"), end.clone()]);
    says("replace five with six", &mut desk);
    assert_eq!(desk.did.last(), Some(&end));
    says("type And Kim", &mut desk);
    let value = |desk: &Desk| desk.controls[0].value.clone().unwrap();
    assert_eq!(value(&desk), "See you at six Bring the drinks And Kim");
    for left in ["See you at six Bring the drinks", "See you at six", ""] {
        assert_eq!(says("scratch that", &mut desk), done("Took it out"));
        assert_eq!(value(&desk), left);
    }

    // Where the caret is above what stands below the text, only the person sees.
    let mut desk = writing("");
    says("type See you at five", &mut desk);
    desk.controls[0].value = Some("See you at five\n\nSam Miller".into());
    says("replace five with six", &mut desk);
    assert_eq!(desk.did.len(), 2);
    assert!(desk.last.is_none());
}

/// In nearly every mail, a name stands below the text.
#[test]
fn after_a_change_the_next_words_come_before_what_stands_below() {
    let mut desk = writing("\n\nSam Miller");
    desk.caret = Some(0);
    let value = |desk: &Desk| {
        let value = desk.controls[0].value.clone().unwrap();
        value.strip_suffix("\n\nSam Miller").unwrap().to_owned()
    };
    says("type See you at five today", &mut desk);
    says("replace five with six", &mut desk);
    assert_eq!(value(&desk), "See you at six today");
    says("type Bring the tickets", &mut desk);
    assert_eq!(value(&desk), "See you at six today Bring the tickets");
    says("replace six with seven", &mut desk);
    // No key went anywhere.
    assert_eq!(desk.did.len(), 4, "{:?}", desk.did);
    for left in ["See you at seven today", ""] {
        assert_eq!(says("scratch that", &mut desk), done("Took it out"));
        assert_eq!(value(&desk), left);
    }
}

#[test]
fn a_change_below_the_text_is_no_part_of_it() {
    let mut desk = writing("\n\nSam Miller");
    desk.caret = Some(0);
    says("type See you at five", &mut desk);
    says("replace Miller with Smith", &mut desk);
    assert_eq!(says("scratch that", &mut desk), done("Took it out"));
    let value = desk.controls[0].value.as_deref();
    assert_eq!(value, Some("\n\nSam Smith"));
}

/// Whoever selected something has the caret there, and what comes next is no more of the text.
#[test]
fn a_caret_that_was_elsewhere_does_not_count_as_behind_the_text() {
    let mut desk = writing("\n\nSam Miller");
    desk.caret = Some(0);
    says("type See you at five", &mut desk);
    says("select the word you", &mut desk);
    says("replace five with six", &mut desk);
    assert!(desk.last.is_none());
}

/// Otherwise "at five" becomes "at  six".
#[test]
fn what_is_typed_over_selected_words_gets_no_space() {
    let mut desk = writing("");
    says("type See you at five", &mut desk);
    says("select the word five", &mut desk);
    says("type six", &mut desk);
    let six = Action::Type(ControlId(1), "six".into());
    assert_eq!(desk.did.last(), Some(&six));
}

#[test]
fn only_what_was_typed_by_voice_is_taken_back() {
    let mut desk = writing("By hand.");
    says("type Hi Sam", &mut desk);
    assert_eq!(says("scratch that", &mut desk), done("Took it out"));
    assert_eq!(says("scratch that", &mut desk), Touched::Nothing);
    assert_eq!(desk.controls[0].value.as_deref(), Some("By hand."));

    says("type Hi Sam", &mut desk);
    desk.app = "com.example.other";
    assert_eq!(says("scratch that", &mut desk), Touched::Nothing);
}

#[test]
fn where_no_text_can_be_read_nothing_is_changed() {
    let mut desk = writing("");
    desk.controls[0].value = None;
    assert_eq!(says("delete the word five", &mut desk), Touched::Nothing);
    let mut desk = writing("Five");
    desk.controls[0].role = Role::PopUpButton;
    assert_eq!(says("delete the word five", &mut desk), Touched::Nothing);
    assert!(desk.did.is_empty());
}

/// It may have ended in the middle, with something selected.
#[test]
fn after_a_change_that_did_not_work_nobody_knows_where_the_caret_is() {
    let mut desk = writing("");
    says("type Hi Sam", &mut desk);
    let never = |_: &Action, _: &Target, _: &Told| Verdict::Never("No.".into());
    let edit = read("replace Sam with Kim").unwrap();
    let end = carry_out(&edit, &mut desk, Some(System::Mac), &never);
    assert_eq!(end, Touched::Over(Outcome::Said("No.".into())));
    assert!(desk.last.unwrap().is_left);
}

#[test]
fn nobody_goes_on_with_a_password() {
    let mut desk = Desk::new(controls(&[(Role::PasswordField, "Password")]));
    desk.controls[0].focused = true;
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    carry_out(&read("type hello").unwrap(), &mut desk, None, &go);
    assert!(desk.last.is_none());
}

/// Then the words after it are no text either. Another window can have a field with the same words in it.
#[test]
fn a_text_is_over_once_the_caret_has_left_it() {
    let look = |change: &dyn Fn(&mut Look)| {
        let mut desk = Desk::new(controls(&[
            (Role::TextArea, "Note"),
            (Role::TextArea, "Other"),
        ]));
        desk.controls[0].focused = true;
        says("type Hi Sam", &mut desk);
        desk.controls[0].value = Some("Hi Sam".into());
        let mut look = desk.look(false).unwrap();
        change(&mut look);
        desk.last.unwrap().field(&look).is_some()
    };
    let window = |look: &mut Look| look.window.take().unwrap();
    assert!(look(&|_| {}));
    assert!(!look(&|look| look.controls[0].focused = false));
    assert!(!look(&|look| {
        look.controls[0].focused = false;
        look.controls[1].focused = true;
    }));
    assert!(!look(
        &|look| look.controls[0].value = Some("Hi Samuel".into())
    ));
    assert!(!look(&|look| look.controls[0].enabled = false));
    assert!(!look(&|look| look.controls[0].role = Role::PasswordField));
    assert!(!look(&|look| {
        window(look);
    }));
    assert!(!look(&|look| {
        let other = Window {
            id: crate::screen::WindowId(9),
            ..window(look)
        };
        look.window = Some(other);
    }));
}

#[test]
fn an_order_is_known_as_one_before_anybody_asks() {
    let may = |words: &str, english: Option<&str>| may_go_on(&crate::Wish::spoken(words, english));
    for text in [
        "Delete the old version and send me the new one.",
        "Send the new one to Kim.",
        "Can you send it?",
        "Okay, send it to me by Friday",
        "Send it to me by Friday",
        "The type is wrong",
        "नया वाला मुझे भेज दो",
    ] {
        assert!(may(text, None), "{text}");
    }
    for order in [
        "Send it.",
        "Please send the mail now",
        "Okay, send it.",
        "now send it",
        "Yes, send it",
        "yeah okay just send it now",
        "And send it please",
        "Alright so send the message",
        "type a reply",
        "Can you type a poem",
        "Scratch that.",
        "stop",
        "yes",
        "wait",
    ] {
        assert!(!may(order, None), "{order}");
        assert!(!may("ଅଟକାଅ", Some(order)), "{order}");
    }
    assert!(
        !may_go_on(&"Delete the old version".into()),
        "typed into the bar"
    );
}

/// "Sam at example.com" is no address.
#[test]
fn an_address_in_a_field_for_addresses_is_written_with_its_sign() {
    let fields = [
        "To",
        "Message",
        "Your e-mail",
        "Work email",
        "Email subject",
        "To do",
    ];
    let is_typed = |said: &str, focused: usize, field: &str, text: &str| {
        let expected = Some((field.to_string(), text.to_string()));
        assert_eq!(types(said, &fields, focused), expected, "{said}");
    };
    let address = |name: &str, site: &str| format!("{name}@{site}");
    let sam = &address("sam", "example.com");
    is_typed("Type Sam at example dot com.", 0, "To", sam);
    is_typed(
        "type sam at example dot com in the work email field",
        0,
        "Work email",
        sam,
    );
    is_typed("type sam at example dot com", 2, "Your e-mail", sam);
    is_typed(
        "type sam.miller at mail.example.com",
        0,
        "To",
        &address("sam.miller", "mail.example.com"),
    );
    is_typed("type Sam Miller", 0, "To", "Sam Miller");
    is_typed("type at noon", 0, "To", "at noon");
    // Elsewhere it may be a sentence.
    for (focused, field) in [(1, "Message"), (4, "Email subject"), (5, "To do")] {
        is_typed(
            "type Sam at example dot com",
            focused,
            field,
            "Sam at example.com",
        );
    }
    // The person means an address, and nobody here can say where it begins.
    assert_eq!(
        types("type sam miller at example dot com", &fields, 0),
        None
    );
}

#[test]
fn what_only_sounds_like_it_is_left_to_the_ai() {
    for text in [
        "click",
        "click on it",
        "press this",
        "click here",
        "back up my files",
        "copy the file to the desktop",
        "save the date in my calendar",
        "print two copies of the letter",
        "undo the last three changes",
        "paste it into the note below",
        "go back to the mail from Sam",
        "open a new tab and search for shoes",
        "enter my name",
        "escape from the city",
        "show numbers from last year",
        "find Sam",
        "",
    ] {
        assert_eq!(read(text), None, "{text}");
    }
}

#[test]
fn keys_have_the_names_that_are_printed_on_them() {
    let key = |text: &str, system| {
        let Some(Touch::Keys(stroke, times)) = read(text) else {
            panic!("{text}")
        };
        (stroke.keys(Some(system)).unwrap(), times)
    };
    let keys = |key: &str| Keys {
        key: key.into(),
        ..Keys::default()
    };
    for (text, name, times) in [
        ("press enter", "return", 1),
        ("Press the Return key.", "return", 1),
        ("enter", "return", 1),
        ("hit escape", "escape", 1),
        ("press tab three times", "tab", 3),
        ("press tab twice", "tab", 2),
        ("press the down arrow 5 times", "down", 5),
        ("press arrow up", "up", 1),
        ("press page down", "page down", 1),
        ("press space bar", "space", 1),
        ("press F5", "f5", 1),
        ("press f 11", "f11", 1),
    ] {
        assert_eq!(key(text, System::Mac), (keys(name), times), "{text}");
        assert_eq!(key(text, System::Windows), (keys(name), times), "{text}");
    }
    // Command on the Mac is Control elsewhere, and the keys are meant as they are printed.
    let copy = "press control C";
    let with = |main, other| Keys {
        main,
        other,
        ..keys("c")
    };
    assert_eq!(key(copy, System::Mac).0, with(false, true));
    assert_eq!(key(copy, System::Windows).0, with(true, false));
    let expected = Keys {
        main: true,
        shift: true,
        ..keys("t")
    };
    assert_eq!(key("press command shift T", System::Mac).0, expected);
    // The guide names it for editors that show nothing until these keys are pressed.
    let expected = Keys {
        shift: true,
        alt: true,
        ..keys("f1")
    };
    assert_eq!(key("press shift alt F1", System::Windows).0, expected);
    // Neither a letter alone nor a hundred times.
    for text in ["press a", "press f13", "press tab 100 times"] {
        assert!(!matches!(read(text), Some(Touch::Keys(_, 1..)) if text != "press tab 100 times"));
    }
    assert!(!matches!(
        read("press tab 100 times"),
        Some(Touch::Keys(..))
    ));
}

/// In a mail app or an editor the same keys begin a new mail or a new text.
#[test]
fn a_new_window_opens_where_there_are_pages_or_files() {
    for text in ["new window", "open a new window", "open new window"] {
        let mut page = Desk::browser(controls(&[(Role::Link, "News")]));
        assert_eq!(says(text, &mut page), done("Opened a new window"), "{text}");
        let mut files = Desk::new(controls(&[(Role::List, "Files")]));
        files.app = MAC_FILES;
        assert_eq!(says(text, &mut files), done("Opened a new window"));
        for desk in [page, files] {
            let [Action::Key(_, keys)] = &desk.did[..] else {
                panic!("{:?}", desk.did);
            };
            assert_eq!((keys.key.as_str(), keys.main), ("n", true));
        }
        let mut mail = Desk::new(controls(&[(Role::List, "Messages")]));
        assert_eq!(says(text, &mut mail), Touched::Nothing);
        assert!(mail.did.is_empty());
    }
}

#[test]
fn the_whole_name_counts_more_than_a_part_of_it() {
    use Role::*;
    let all = controls(&[
        (Button, "Save as\u{2026}"),
        (Button, "Save"),
        (Text, "Save"),
        (Button, "Don\u{2019}t save"),
        (Link, "Login"),
        (TextField, "Search"),
        (Button, "Search"),
        (Row, "Sam Miller"),
        (Text, "Sam Miller"),
        (Tab, "Step 2"),
        (Text, "Prices"),
        (Link, "Our prices for schools"),
    ]);
    for (name, expected) in [
        ("save", &[2][..]),
        ("save as", &[1]),
        ("dont save", &[4]),
        ("don't save", &[4]),
        ("log in", &[5]),
        ("search", &[6, 7]),
        ("search field", &[6]),
        ("search button", &[7]),
        ("button search", &[7]),
        ("sam", &[8]),
        ("step two", &[10]),
        ("prices", &[11]),
        ("schools", &[12]),
        ("weather", &[]),
        ("sav", &[]),
    ] {
        let found = names::called(name, &all);
        let found: Vec<_> = found.iter().map(|it| it.id.0).collect();
        assert_eq!(found, expected, "{name}");
    }
}

/// openctrl has to ask by numbers, because a click on the wrong Sam goes on with the wrong Sam.
#[test]
fn whoever_is_not_named_in_full_can_be_one_of_several() {
    use Role::*;
    /// What is there, what somebody says, and which of them it can mean
    type Case<'a> = (&'a [(Role, &'a str)], &'a str, &'a [u32]);
    let lists: [Case; 12] = [
        (
            &[
                (Row, "Sam Rao, See you tomorrow"),
                (Row, "Unread, Sam Miller, are you coming?"),
            ],
            "sam",
            &[1, 2],
        ),
        (
            &[
                (Button, "Mark all as read"),
                (Row, "Mark Miller, lunch? 12:30"),
            ],
            "mark",
            &[1, 2],
        ),
        (
            &[(Row, "Miller Bakery"), (Row, "Sam Miller")],
            "miller",
            &[1, 2],
        ),
        (
            &[(Row, "Unread, pinned, Kim Lee"), (Row, "News")],
            "kim",
            &[1],
        ),
        (&[(Row, "Unread, Kim"), (Row, "Kim Lopez")], "kim", &[1, 2]),
        // Somebody is only spoken of in the first message, and nobody else is there in the other list.
        (
            &[
                (Row, "Sam Rao, I told all of them that Kim is late"),
                (Row, "Unread, Kim Lee"),
                (Row, "Lopez Kim"),
            ],
            "kim",
            &[2, 3],
        ),
        (
            &[
                (Row, "Sam Rao, I told all of them that Kim is late"),
                (Row, "News"),
            ],
            "kim",
            &[1],
        ),
        // Nobody has to be told apart from what a message says.
        (
            &[
                (Button, "Send (Ctrl+Enter)"),
                (Row, "Kim Lee, please send it"),
            ],
            "send",
            &[1],
        ),
        // All of the name wins.
        (
            &[(Row, "Kim"), (Row, "Kim Lee"), (Button, "Kim is typing")],
            "kim",
            &[1],
        ),
        (&[(Button, "Mark"), (Row, "Mark Miller")], "mark", &[1]),
        // It can be the name itself.
        (
            &[(Row, "Unread"), (Row, "Unread, Sam Miller")],
            "unread",
            &[1],
        ),
        (
            &[(Row, "Unread mails"), (Row, "Sent mails")],
            "unread",
            &[1],
        ),
    ];
    for (names, name, expected) in lists {
        let mut all = controls(names);
        let check = |all: &[Control]| {
            let found = names::to_click(name, all);
            let found: Vec<_> = found.iter().map(|it| it.id.0).collect();
            assert_eq!(found, expected, "{name}: {names:?}");
        };
        check(&all);
        // Pages build their lists out of other things.
        for entry in all.iter_mut().filter(|it| it.role == Row) {
            entry.role = Group;
            entry.in_list = true;
        }
        if names.iter().all(|(role, _)| *role == Row) {
            check(&all);
        }
    }
}

/// The person sees it, and the AI reads it later. Half of a card number would not be hidden from it.
#[test]
fn no_name_is_cut_within_a_number() {
    let name = "Use the card you saved 4111 1111 1111 1111";
    let mut desk = Desk::new(controls(&[(Role::Button, name)]));
    let pressed = done("Pressed Use the card you saved\u{2026}");
    assert_eq!(says("click use the card you saved", &mut desk), pressed);
}

/// A page can go on listing what lies under its own pop-up.
#[test]
fn a_click_by_name_means_what_can_be_seen() {
    let names = [
        (Role::Button, "Delete"),
        (Role::Button, "Cancel"),
        (Role::Button, "Delete file"),
    ];
    let mut desk = Desk::new(controls(&names));
    desk.hidden = vec![desk.controls[0].id];
    assert_eq!(says("click delete", &mut desk), done("Pressed Delete file"));
    assert_eq!(desk.did, [Action::Press(ControlId(3))]);
    // Both have the name.
    desk.controls[2].name = "Delete".into();
    desk.did.clear();
    assert_eq!(says("click delete", &mut desk), done("Pressed Delete"));
    assert_eq!(desk.did, [Action::Press(ControlId(3))]);
    // An app that says this of everything is wrong.
    desk.hidden = desk.controls.iter().map(|it| it.id).collect();
    desk.did.clear();
    assert!(matches!(says("click delete", &mut desk), Touched::Which(_)));
    assert_eq!(says("click cancel", &mut desk), done("Pressed Cancel"));
}

#[test]
fn a_thing_that_is_in_the_list_twice_is_one_thing() {
    let mut all = controls(&[(Role::Link, "Sam Miller"), (Role::Link, "Sam Miller")]);
    assert_eq!(names::called("sam miller", &all).len(), 2);
    all[1].place = Place {
        width: 60.0,
        height: 20.0,
        ..all[0].place
    };
    assert_eq!(names::called("sam miller", &all).len(), 1);
}

#[test]
fn it_presses_what_was_named_and_nothing_else() {
    let buttons = controls(&[(Role::Button, "Save"), (Role::Button, "Delete")]);
    let mut desk = Desk::new(buttons);
    assert_eq!(says("click save", &mut desk), done("Pressed Save"));
    let right = done("Right-clicked Delete");
    assert_eq!(says("right click delete", &mut desk), right);
    assert_eq!(desk.pressed(), ["Save", "Delete"]);
    assert_eq!(says("click weather", &mut desk), Touched::Nothing);
    desk.controls[0].enabled = false;
    let off = Outcome::Said("\u{201c}Save\u{201d} is switched off.".into());
    assert_eq!(says("click save", &mut desk), Touched::Over(off));
    assert_eq!(desk.did.len(), 2);
}

#[test]
fn if_more_than_one_fits_the_person_chooses_by_its_number() {
    use Role::*;
    let names = [
        (Button, "Reply"),
        (Text, "Hello"),
        (Button, "Reply"),
        (Button, "Reply"),
    ];
    let mut desk = Desk::new(controls(&names));
    let Touched::Which(which) = says("click reply", &mut desk) else {
        panic!("pressed one of them")
    };
    assert_eq!((which.places().len(), desk.did.len()), (3, 0));
    for (text, id, how) in [
        ("2", 3, How::Press),
        ("Two.", 3, How::Press),
        ("too", 3, How::Press),
        ("number three", 4, How::Press),
        ("click on number 1", 1, How::Press),
        ("double click 3", 4, How::DoubleClick),
    ] {
        let Some(Touch::Numbered(control, said)) = read_number(text, &which) else {
            panic!("{text}")
        };
        assert_eq!((control.id.0, said), (id, how), "{text}");
    }
    for text in [
        "4",
        "zero",
        "reply to Sam",
        "2 and 3",
        // Without their signs, these would be numbers of something here.
        "0 + 2",
        "0.2",
        "click 0+1",
        "remind me at 3",
        "scroll down",
        "",
    ] {
        assert_eq!(read_number(text, &which), None, "{text}");
    }
}

#[test]
fn the_number_is_for_the_same_thing_and_not_for_what_came_into_its_place() {
    let names = [(Role::Button, "Reply"), (Role::Button, "Reply")];
    let mut desk = Desk::new(controls(&names));
    let second = Touch::Numbered(Box::new(desk.controls[1].clone()), How::Press);
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let press = |desk: &mut Desk| carry_out(&second, desk, Some(System::Mac), &go);
    // The list has new numbers by now.
    desk.controls[0].id = ControlId(8);
    desk.controls[1].id = ControlId(9);
    assert_eq!(press(&mut desk), done("Pressed Reply"));
    assert_eq!(desk.did, [Action::Press(ControlId(9))]);
    for change in [
        |it: &mut Control| it.name = "Delete".into(),
        |it: &mut Control| it.place.y += 40.0,
        |it: &mut Control| it.row = Some("Sam".into()),
    ] {
        let before = desk.controls[1].clone();
        change(&mut desk.controls[1]);
        let Touched::Over(Outcome::Said(why)) = press(&mut desk) else {
            panic!("pressed something else")
        };
        assert!(why.starts_with("It is not there any more"), "{why}");
        desk.controls[1] = before;
    }
    assert_eq!(desk.did.len(), 1);
}

#[test]
fn numbers_go_line_by_line_to_all_that_can_be_pressed() {
    use Role::*;
    let names = [
        (Button, "B"),
        (Button, "A"),
        (Text, "Only text"),
        (Link, "C"),
        (Button, "Out of view"),
        (Button, "Off"),
        (Row, "D"),
        (Link, "D"),
    ];
    let mut all = controls(&names);
    all[0].place = Place {
        x: 300.0,
        y: 42.0,
        ..all[1].place
    };
    all[4].place.y = 900.0;
    all[5].enabled = false;
    all[7].place = all[6].place;
    let mut desk = Desk::new(all);
    let Touched::Which(Numbered::Controls(which)) = says("show numbers", &mut desk) else {
        panic!("no numbers")
    };
    let names: Vec<_> = which.iter().map(|it| it.name.as_str()).collect();
    assert_eq!(names, ["A", "B", "C", "D"]);
    desk.controls.clear();
    let nothing = Outcome::Said("I see nothing here to press.".into());
    assert_eq!(says("show numbers", &mut desk), Touched::Over(nothing));
}

fn has_numbers(desk: &mut Desk) -> Vec<String> {
    let Touched::Which(Numbered::Controls(which)) = says("show numbers", desk) else {
        panic!("no numbers")
    };
    which.into_iter().map(|it| it.name).collect()
}

/// A drop-down list near the lower edge of a small window goes on below it.
#[test]
fn an_open_menu_has_numbers_beside_its_window_too() {
    let names = [
        (Role::Button, "Color"),
        (Role::MenuItem, "Red"),
        (Role::MenuItem, "Blue"),
    ];
    let mut all = controls(&names);
    all[1].place.y = 700.0;
    all[2].place.y = 730.0;
    let mut desk = Desk::new(all);
    assert_eq!(has_numbers(&mut desk), ["Color"]);
    for item in &mut desk.controls[1..] {
        item.in_menu = true;
    }
    assert_eq!(has_numbers(&mut desk), ["Color", "Red", "Blue"]);
}

/// A banner lies over the page, and the number of a link under it would stand on the banner.
#[test]
fn what_nobody_can_see_has_no_number() {
    let names = [
        (Role::Link, "News"),
        (Role::Button, "Reject all"),
        (Role::Row, "Weather"),
        (Role::Link, "Weather"),
        (Role::Text, "Only text"),
    ];
    let mut all = controls(&names);
    all[3].place = all[2].place;
    let mut desk = Desk::new(all);
    desk.hidden = vec![desk.controls[0].id, desk.controls[2].id];
    // The link still stands for the row around it.
    assert_eq!(has_numbers(&mut desk), ["Reject all", "Weather"]);
    // Nobody is asked about what gets no number anyway.
    assert_eq!(desk.asked_about, 4);
    // An app that says this of everything is wrong.
    desk.hidden = desk.controls.iter().map(|it| it.id).collect();
    assert_eq!(has_numbers(&mut desk), ["News", "Reject all", "Weather"]);
}

#[test]
fn keys_go_to_whatever_has_the_focus() {
    let names = [(Role::Button, "New"), (Role::TextArea, "Text")];
    let mut desk = Desk::new(controls(&names));
    says("press enter", &mut desk);
    desk.controls[1].focused = true;
    assert_eq!(says("press tab twice", &mut desk), done("Pressed Tab"));
    assert_eq!(says("copy that", &mut desk), done("Copied"));
    assert_eq!(desk.pressed(), ["New", "Text", "Text", "Text"]);
    // After each key something else can have the focus.
    assert_eq!(desk.looked, 4);
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let unknown = carry_out(&read("undo").unwrap(), &mut desk, None, &go);
    assert_eq!(unknown, Touched::Nothing, "nobody knows the keys there");
}

#[test]
fn what_a_key_takes_back_is_known() {
    let by = |text: &str| read(text).unwrap().taken_back_by();
    let undo = read("undo");
    for text in [
        "type hello",
        "delete word",
        "new paragraph",
        "cut",
        "press backspace",
        "press return",
        "press space twice",
        "press command b",
        "press shift x",
        "delete the last word",
    ] {
        assert_eq!(by(text), undo, "{text}");
    }
    assert_eq!(by("close tab"), read("reopen tab"));
    for text in [
        "click Send",
        "tick I agree",
        "copy",
        "save",
        "go back",
        "close window",
        "press escape",
        "press down",
        "press command w",
        "press alt f",
        "press f5",
        "show numbers",
    ] {
        assert_eq!(by(text), None, "{text}");
    }
    for text in [
        "undo that",
        "Undo it.",
        "please undo this",
        "Okay, can you undo that for me?",
    ] {
        assert!(takes_back(text), "{text}");
    }
    for text in ["undo", "redo that", "undo that change", "do that"] {
        assert!(!takes_back(text), "{text}");
    }
}

#[test]
fn pages_turn_only_where_there_are_pages() {
    let one = || controls(&[(Role::Link, "News")]);
    for text in ["go back", "reload", "close tab", "next tab"] {
        let mut notes = Desk::new(one());
        assert_eq!(says(text, &mut notes), Touched::Nothing, "{text}");
        assert!(notes.did.is_empty());
        let mut browser = Desk::browser(one());
        assert!(matches!(says(text, &mut browser), Touched::Over(_)));
        assert_eq!(browser.did.len(), 1, "{text}");
    }
    let mut files = Desk::new(one());
    files.app = "com.apple.finder";
    assert_eq!(says("go back", &mut files), done("Went back"));
}

/// After "it is not there any more, say show numbers again", people say exactly that.
#[test]
fn numbers_and_the_grid_come_again() {
    for text in [
        "Show numbers again.",
        "show the numbers once more",
        "numbers again",
    ] {
        assert_eq!(read(text), Some(Touch::ShowNumbers), "{text}");
    }
    for text in ["Show grid again.", "show the grid once more"] {
        assert_eq!(read(text), Some(Touch::ShowGrid), "{text}");
    }
    for text in ["copy again", "again", "once more", "delete word again"] {
        assert!(
            !matches!(read(text), Some(Touch::ShowNumbers | Touch::ShowGrid)),
            "{text}"
        );
    }
}

/// In a talk with forty slides, each of them would cost a reply of the AI.
#[test]
fn slides_and_photos_turn_by_their_keys() {
    let one = || controls(&[(Role::Button, "Share")]);
    for (text, key, pressed) in [
        ("Next slide.", "page down", "Pressed Page down"),
        (
            "go to the next slide please",
            "page down",
            "Pressed Page down",
        ),
        ("previous slide", "page up", "Pressed Page up"),
        ("next photo", "right", "Pressed Right"),
        ("Show me the next picture", "right", "Pressed Right"),
        ("previous image", "left", "Pressed Left"),
    ] {
        for mut desk in [Desk::new(one()), Desk::browser(one())] {
            assert_eq!(says(text, &mut desk), done(pressed), "{text}");
            let keys = Keys {
                key: key.into(),
                ..Keys::default()
            };
            assert_eq!(desk.did, [Action::Key(ControlId(1), keys)], "{text}");
        }
        // There the keys only move the caret.
        let mut notes = Desk::new(controls(&[(Role::TextArea, "Notes")]));
        notes.controls[0].focused = true;
        assert_eq!(says(text, &mut notes), Touched::Nothing, "{text}");
        assert!(notes.did.is_empty(), "{text}");
        // Nothing is there that could get a key.
        assert_eq!(says(text, &mut Desk::new(vec![])), Touched::Nothing);
    }
    // The page has a button for it.
    let mut desk = Desk::browser(controls(&[
        (Role::Link, "News"),
        (Role::Button, "Next slide"),
    ]));
    says("next slide", &mut desk);
    assert_eq!(desk.did, [Action::Press(ControlId(2))]);
    for text in ["next slide is the last one", "last slide", "next"] {
        assert_eq!(read(text), None, "{text}");
    }
}

/// How else a page turns here, only the AI can find out.
#[test]
fn the_next_page_is_the_one_that_a_button_leads_to() {
    for name in ["Next page", "Next", "Next \u{203a}"] {
        for role in [Role::Button, Role::Link] {
            let mut desk =
                Desk::browser(controls(&[(role, name), (Role::Button, "Previous page")]));
            let end = says("Next page.", &mut desk);
            assert!(
                matches!(end, Touched::Over(Outcome::Done(_))),
                "{name}: {end:?}"
            );
            assert_eq!(desk.did, [Action::Press(ControlId(1))], "{name}");
        }
    }
    let twice = controls(&[(Role::Button, "Next"), (Role::Link, "Next")]);
    let mut two = Desk::browser(twice);
    assert!(matches!(says("next page", &mut two), Touched::Which(_)));
    assert!(two.did.is_empty());
    let mut off = Desk::browser(controls(&[(Role::Button, "Next page")]));
    off.controls[0].enabled = false;
    let story = Desk::browser(controls(&[(Role::Link, "Next elections")]));
    // In an app, "Next" can lead anywhere.
    let app = Desk::new(controls(&[(Role::Button, "Next")]));
    for mut desk in [off, story, app] {
        assert_eq!(says("next page", &mut desk), Touched::Nothing);
        assert!(desk.did.is_empty());
    }
}

/// Players and slide shows are worked with single letters.
#[test]
fn a_letter_that_is_no_button_is_a_key() {
    let one = || controls(&[(Role::Button, "Share")]);
    for (text, key) in [
        ("Press B.", "b"),
        ("press the letter F", "f"),
        ("hit k", "k"),
        ("press the B key", "b"),
        ("press 5", "5"),
    ] {
        let mut desk = Desk::browser(one());
        let name = key.to_uppercase();
        assert_eq!(
            says(text, &mut desk),
            done(&format!("Pressed {name}")),
            "{text}"
        );
        let keys = Keys {
            key: key.into(),
            ..Keys::default()
        };
        assert_eq!(desk.did, [Action::Key(ControlId(1), keys)], "{text}");
    }
    // A button with this name comes first.
    let mut quiz = Desk::browser(controls(&[(Role::Button, "A"), (Role::Button, "B")]));
    says("press b", &mut quiz);
    assert_eq!(quiz.did, [Action::Press(ControlId(2))]);
    // It may be among those that are missing. Nobody clicks a key.
    let mut cut = Desk::browser(one());
    cut.cut = true;
    assert_eq!(says("press b", &mut cut), Touched::NotInPart);
    let clicked = Told {
        words: Some("Click B.".into()),
        ..Told::default()
    };
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    let click = read("Click B.").unwrap();
    let mut desk = Desk::browser(one());
    let end = carry_out_as_told(&click, &mut desk, Some(System::Mac), &go, &clicked);
    assert_eq!(end, Touched::Nothing);
    // What is selected together with something else is no key.
    let mut quiz = Desk::browser(one());
    assert_eq!(says("also select b", &mut quiz), Touched::Nothing);
    // Whoever writes says "type b".
    let mut notes = Desk::new(controls(&[(Role::TextArea, "Notes")]));
    notes.controls[0].focused = true;
    assert_eq!(says("press b", &mut notes), Touched::Nothing);
    // There a letter begins to write over the chosen cell.
    let sheet = || Desk {
        app: "com.apple.iwork.numbers",
        ..Desk::new(one())
    };
    assert_eq!(says("press b", &mut sheet()), Touched::Nothing);
    assert_eq!(says("press the b key", &mut sheet()), done("Pressed B"));
    // One letter archives or deletes there, and many letters sound alike.
    let mut mail = Desk::browser(one());
    mail.address = Some("https://mail.example.com/inbox");
    let mut chat = Desk::new(one());
    chat.app = "com.tdesktop.telegram";
    for mut desk in [mail, chat] {
        assert_eq!(says("press e", &mut desk), Touched::Nothing);
        assert_eq!(says("press the e key", &mut desk), Touched::Nothing);
        assert!(desk.did.is_empty());
    }
}

/// Many keyboards of a Mac have no bracket without Option, and every one has arrows. In a text these move the caret.
#[test]
fn back_and_forward_take_keys_that_every_keyboard_has() {
    let pressed = |text: &str, focused: bool, system: System| {
        let mut desk = Desk::browser(controls(&[(Role::TextField, "Name"), (Role::Link, "News")]));
        desk.controls[0].focused = focused;
        let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
        carry_out(&read(text).unwrap(), &mut desk, Some(system), &go);
        match &desk.did[..] {
            [Action::Key(_, keys)] => (keys.main, keys.alt, keys.key.clone()),
            did => panic!("{text}: {did:?}"),
        }
    };
    let keys = |main: bool, key: &str| (main, !main, key.to_string());
    for (text, arrow, bracket) in [
        ("go back", "left", "["),
        ("previous page", "left", "["),
        ("go forward", "right", "]"),
    ] {
        assert_eq!(
            pressed(text, false, System::Mac),
            keys(true, arrow),
            "{text}"
        );
        assert_eq!(
            pressed(text, true, System::Mac),
            keys(true, bracket),
            "{text}"
        );
        assert_eq!(
            pressed(text, true, System::Windows),
            keys(false, arrow),
            "{text}"
        );
    }
    // Among files, the arrow does something else.
    let mut desk = Desk::new(controls(&[(Role::Row, "Letters")]));
    desk.app = "com.apple.finder";
    let go = |action: &Action, target: &Target, _: &Told| fake::go(action, target);
    carry_out(&read("go back").unwrap(), &mut desk, Some(System::Mac), &go);
    let [Action::Key(_, back)] = &desk.did[..] else {
        panic!("{:?}", desk.did)
    };
    assert_eq!(back.key, "[");
    // Signs are elsewhere on many keyboards, and there these keys would go to another tab.
    for (text, on_windows, on_a_mac) in [("zoom in", "plus", "+"), ("zoom out", "minus", "-")] {
        assert_eq!(
            pressed(text, false, System::Windows),
            keys(true, on_windows)
        );
        assert_eq!(pressed(text, false, System::Mac), keys(true, on_a_mac));
    }
}

/// There, the same keys delete cells or change the size of the letters. The AI finds the menu for it.
#[test]
fn nothing_is_zoomed_by_keys_that_do_something_else() {
    for text in ["zoom in", "zoom out", "normal size"] {
        for app in [
            "EXCEL.EXE",
            "com.microsoft.Excel",
            "WINWORD.EXE",
            "com.apple.TextEdit",
        ] {
            let mut desk = Desk::new(controls(&[(Role::TextArea, "Note")]));
            desk.app = app;
            assert_eq!(says(text, &mut desk), Touched::Nothing, "{text} in {app}");
            assert!(desk.did.is_empty());
        }
        for app in ["notepad.exe", "com.example.photos"] {
            let mut desk = Desk::new(controls(&[(Role::TextArea, "Note")]));
            desk.app = app;
            assert!(matches!(
                says(text, &mut desk),
                Touched::Over(Outcome::Done(_))
            ));
        }
    }
}

/// Whoever has to say yes to "go back" uses the mouse again.
#[test]
fn everyday_keys_need_no_yes_and_what_they_press_is_judged() {
    let real = |action: &Action, target: &Target, told: &Told| {
        Rules::default().judge(action, target, told)
    };
    for system in [System::Mac, System::Windows] {
        for wanted in Wanted::ALL {
            if wanted == Wanted::Start && system == System::Mac {
                continue;
            }
            let mut field = controls(&[(Role::TextField, "Title")]);
            field[0].focused = true;
            let mut desk = Desk::browser(field);
            if system == System::Windows {
                desk.app = "browser.exe";
            }
            let touch = Touch::Keys(Stroke::Wanted(wanted), 1);
            let end = carry_out(&touch, &mut desk, Some(system), &real);
            let expected = matches!(end, Touched::Over(Outcome::Done(_)));
            assert!(expected, "{wanted:?} on {system:?}: {end:?}");
        }
    }
    let mut chat = Desk::new(controls(&[
        (Role::Button, "Send"),
        (Role::Button, "Pay now"),
    ]));
    for text in ["click send", "click pay now"] {
        let end = carry_out(&read(text).unwrap(), &mut chat, Some(System::Mac), &real);
        assert_eq!(end, Touched::Over(Outcome::Refused), "{text}");
    }
    assert!(chat.did.is_empty());
}
