//! The whole way through the real system, with the test app and with nothing else.
//!
//! These need a screen that nobody uses at that moment, so they run only when asked:
//!
//! `cargo test -p openctrl-desktop mac::on_screen -- --ignored --test-threads=1`
//!
//! Events go only to the process of the test app that a test has started itself, and no other app is read.

use super::*;
use openctrl_core::action::{Click, Direction, Keys, Position};
use openctrl_core::drawing::Drawing;
use openctrl_core::safety::{Rules, Told, Verdict};
use openctrl_core::screen::Role;
use std::env;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, channel};

mod files;
mod folders;
mod settings;
mod taking;
mod terminal;
mod typing;

const PATIENCE: Duration = Duration::from_secs(5);
const LONG: Duration = Duration::from_secs(2);
/// Long enough for something that must not arrive.
const A_WHILE: Duration = Duration::from_millis(600);

/// The test app and openctrl's view of it.
struct Desk {
    app: Child,
    events: Receiver<String>,
    mac: Mac,
}

impl Desk {
    fn new(args: &[&str]) -> Desk {
        let mut app = Command::new(program())
            .arg("--controls")
            .args(args)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = app.stdout.take().unwrap();
        let (send, events) = channel();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = send.send(line);
            }
        });
        let notes = env::temp_dir().join(format!("openctrl-{}-switched", app.id()));
        let mut mac = Mac::new(&notes);
        mac.only = Some(app.id());
        let desk = Desk { app, events, mac };
        desk.expect("focused", "Controls");
        let end = Instant::now() + PATIENCE;
        while !system::is_front(desk.app.id()) {
            assert!(Instant::now() < end, "the test app is not in front");
            listen(Duration::from_millis(30));
        }
        desk
    }

    fn look(&mut self) -> Look {
        self.mac.look(false).unwrap()
    }

    /// Finds, has it judged and does it, like the task loop.
    fn run(&mut self, look: &Look, action: Action) -> Result<Option<String>, Trouble> {
        self.run_until(look, action, &Signal::default())
    }

    fn run_until(
        &mut self,
        look: &Look,
        action: Action,
        signal: &Signal,
    ) -> Result<Option<String>, Trouble> {
        let target = self.mac.find(&action, look)?;
        self.mac.act(approve(&action, &target), signal)
    }

    fn press(&mut self, role: Role, name: &str) -> Result<Option<String>, Trouble> {
        let look = self.look();
        self.run(&look, Action::Press(id(&look, role, name)))
    }

    /// Waits for this event and gives back all others that came before it.
    fn expect(&self, event: &str, control: &str) -> Vec<String> {
        let mut others = Vec::new();
        let wanted = |line: &str| says(line, event, control);
        while let Ok(line) = self.events.recv_timeout(PATIENCE) {
            if wanted(&line) {
                return others;
            }
            others.push(line);
        }
        panic!("no {event} from {control}, but {others:?}");
    }

    /// Everything that has arrived a while later.
    fn rest(&self) -> Vec<String> {
        let end = Instant::now() + A_WHILE;
        let mut lines = Vec::new();
        while let Ok(line) = self
            .events
            .recv_timeout(end.saturating_duration_since(Instant::now()))
        {
            lines.push(line);
        }
        lines
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = self.app.kill();
        let _ = self.app.wait();
    }
}

fn says(line: &str, event: &str, control: &str) -> bool {
    line.contains(&format!(r#""event":"{event}""#))
        && line.contains(&format!(r#""control":"{control}""#))
}

/// The person at this desk is the test, and it says yes to its own app. A no of the rules stays a no.
fn approve(action: &Action, target: &Target) -> Approved {
    let told = Told {
        words: Some("Try every control of the test app.".into()),
        ..Told::default()
    };
    match Rules::default().judge(action, target, &told) {
        Verdict::Go(approved) => approved,
        Verdict::Ask(question) => question.person_said_yes(),
        Verdict::Never(why) => panic!("the rules do not allow it: {why}"),
    }
}

pub(crate) fn program() -> PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    let folder = FOLDER.get_or_init(|| {
        let mut build = Command::new(env!("CARGO"));
        build.args(["build", "--quiet", "-p", "openctrl-test-app"]);
        if !cfg!(debug_assertions) {
            build.arg("--release");
        }
        assert!(build.status().unwrap().success(), "the app does not build");
        let test = env::current_exe().unwrap();
        let mut folders = test.ancestors();
        let folder = folders.find(|it| it.join("openctrl-test-app").is_file());
        folder.expect("the app was built somewhere else").into()
    });
    folder.join("openctrl-test-app")
}

fn control<'a>(look: &'a Look, role: Role, name: &str) -> &'a Control {
    let mut found = look
        .controls
        .iter()
        .filter(|it| it.role == role && it.name == name);
    match (found.next(), found.next()) {
        (Some(control), None) => control,
        (None, _) => panic!("no {role:?} {name:?} in {:#?}", look.controls),
        _ => panic!("more than one {role:?} {name:?}"),
    }
}

fn id(look: &Look, role: Role, name: &str) -> ControlId {
    control(look, role, name).id
}

/// The button of this person in the table.
fn delete(look: &Look, person: &str) -> ControlId {
    let mut buttons = look.controls.iter().filter(|it| it.name == "Delete");
    let button = buttons.find(|it| it.row.as_deref().is_some_and(|row| row.contains(person)));
    button.expect("no such row").id
}

fn keys(key: &str, main: bool) -> Keys {
    Keys {
        key: key.into(),
        main,
        ..Keys::default()
    }
}

#[test]
#[ignore = "needs a screen"]
fn a_look_shows_what_is_in_the_window_and_never_a_password() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let window = look.window.as_ref().unwrap();
    assert_eq!(window.title, "openctrl test controls");
    assert!(!window.dialog);
    assert_eq!(window.address, None);
    assert_eq!(look.front.pid, desk.app.id());
    assert!(!look.cut);
    assert_eq!(look.others, []);

    assert!(control(&look, Role::TextField, "Name").focused);
    let secret = control(&look, Role::PasswordField, "Secret word");
    assert_eq!(secret.value, None);
    let everything = format!("{look:?}");
    assert!(!everything.contains("sesame") && !everything.contains('\u{2022}'));

    assert!(!control(&look, Role::Button, "Switched off").enabled);
    assert!(control(&look, Role::Button, "Send").enabled);
    assert_eq!(
        control(&look, Role::CheckBox, "Loud").value.as_deref(),
        Some("off")
    );
    assert_eq!(
        control(&look, Role::Slider, "Volume").value.as_deref(),
        Some("20")
    );
    assert_eq!(
        control(&look, Role::PopUpButton, "Color").value.as_deref(),
        Some("Red")
    );
    let rows: Vec<_> = ["Alice", "Bob", "Carol"].map(|it| delete(&look, it)).into();
    assert!(rows[0] != rows[1] && rows[1] != rows[2]);
    let mut ids: Vec<_> = look.controls.iter().map(|it| it.id.0).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), look.controls.len());
}

#[test]
#[ignore = "needs a screen"]
fn of_many_controls_the_useful_ones_come_first() {
    let mut desk = Desk::new(&["--many"]);
    let look = desk.look();
    assert!(!look.cut && look.controls.len() <= MOST_CONTROLS);
    assert!(control(&look, Role::TextField, "Name").focused);
    let is_text = |it: &Control| it.role == Role::Text;
    let texts = look.controls.iter().position(is_text).unwrap();
    // An AI gets only the first ones, and no text may push out something that can be used.
    assert!(texts > 150, "{texts}");
    let is_button = |it: &Control| it.role == Role::Button;
    assert!(!look.controls[texts..].iter().any(is_button));
}

#[test]
#[ignore = "needs a screen"]
fn a_look_is_quick() {
    for args in [&[][..], &["--many"]] {
        let mut desk = Desk::new(args);
        let mut times: Vec<_> = (0..15)
            .map(|_| {
                let start = Instant::now();
                desk.look();
                start.elapsed()
            })
            .collect();
        let first = times[0];
        times.sort_unstable();
        let controls = desk.look().controls.len();
        println!(
            "{controls} controls: {:?} in the middle, {:?} at most, {first:?} the first time",
            times[7], times[14]
        );
        assert!(times[7] < Duration::from_millis(250));
    }
}

#[test]
#[ignore = "needs a screen"]
fn an_action_is_judged_by_what_it_would_reach() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let mut find = |action| desk.mac.find(&action, &look).unwrap();

    let bob = find(Action::Press(delete(&look, "Bob")));
    assert!(bob.control.unwrap().row.unwrap().contains("Bob"));
    assert_eq!(bob.language.as_deref(), Some("en"));

    let name = id(&look, Role::TextField, "Name");
    let save = find(Action::Key(name, keys("s", true)));
    assert_eq!(save.menu_item, ["File", "Save"]);
    assert_eq!(save.pressed_by_key, None);
    let bin = find(Action::Key(name, keys("backspace", true)));
    assert_eq!(bin.menu_item, ["Edit", "Move to Bin"]);
    let send = find(Action::Key(name, keys("return", false)));
    assert_eq!(send.pressed_by_key.unwrap().name, "Send");
    let typed = find(Action::Type(name, "Hello\n".into()));
    assert_eq!(typed.pressed_by_key.unwrap().name, "Send");
    let letter = find(Action::Type(name, "Hello".into()));
    assert_eq!(letter.pressed_by_key, None);
    let menu = find(Action::Menu(vec!["file".into(), "Save As...".into()]));
    assert_eq!(menu.menu_item, ["File", "Save As\u{2026}"]);
    let gone = Action::Menu(vec!["File".into(), "Print".into()]);
    let Err(Trouble::NotInMenu(instead)) = desk.mac.find(&gone, &look) else {
        panic!("found it")
    };
    assert!(instead.contains("Save, Save As\u{2026}"), "{instead}");
}

#[test]
#[ignore = "needs a screen"]
fn a_clock_in_the_window_does_not_keep_openctrl_waiting() {
    let mut desk = Desk::new(&["--ticking"]);
    let look = desk.look();
    let later = id(&look, Role::Button, "Later");
    // As long as an AI thinks. The system keeps all of it back until somebody listens.
    thread::sleep(Duration::from_secs(1));
    // The steps of one reply follow each other so fast that the clock often does not tick in between.
    for step in 0..6 {
        let pressed = desk.run(&look, Action::Press(later));
        assert_eq!(pressed, Ok(None), "step {step}");
        let start = Instant::now();
        assert_eq!(desk.mac.settle(LONG), Settled::Quiet, "step {step}");
        println!("quiet after {:?}", start.elapsed());
    }
    let look = desk.look();
    control(&look, Role::Text, "Ready");
}

#[test]
#[ignore = "needs a screen"]
fn a_picture_shows_this_window() {
    let mut desk = Desk::new(&[]);
    let start = Instant::now();
    let look = desk.mac.look(true).unwrap();
    println!("a look with a picture took {:?}", start.elapsed());
    let place = look.window.unwrap().place;
    let picture = look.picture.expect("Screen Recording is not allowed");
    assert_eq!(picture.place, place);
    assert!(picture.png.starts_with(b"\x89PNG"));
    println!("{} bytes", picture.png.len());
    let (pixels, _) = desk.mac.kept.back().unwrap().pixels.as_ref().unwrap();
    let shape = pixels.width as f32 / pixels.height as f32;
    assert!((shape - place.width / place.height).abs() < 0.02);
    assert!(pixels.width.max(pixels.height) <= 1568);
    let colors: std::collections::HashSet<_> = pixels.bytes.chunks(4).collect();
    assert!(colors.len() > 20, "the picture is empty");
}

#[test]
#[ignore = "needs a screen"]
fn every_kind_of_control_does_what_was_asked() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let mut run = |action| {
        desk.mac
            .find(&action, &look)
            .and_then(|target| desk.mac.act(approve(&action, &target), &Signal::default()))
    };
    let button = |name| id(&look, Role::Button, name);
    assert_eq!(run(Action::Press(button("Send"))), Ok(None));
    assert_eq!(run(Action::Press(delete(&look, "Carol"))), Ok(None));
    let loud = id(&look, Role::CheckBox, "Loud");
    assert_eq!(run(Action::SetValue(loud, "on".into())), Ok(None));
    let volume = id(&look, Role::Slider, "Volume");
    assert_eq!(run(Action::SetValue(volume, "70".into())), Ok(None));
    let name = id(&look, Role::TextField, "Name");
    assert_eq!(run(Action::SetValue(name, "Zoe".into())), Ok(None));
    assert_eq!(run(Action::Key(name, keys("s", true))), Ok(None));
    let menu = vec!["File".into(), "Save As".into()];
    assert_eq!(run(Action::Menu(menu)), Ok(None));
    let canvas = id(&look, Role::Image, "Canvas");
    assert_eq!(run(Action::Press(canvas)), Ok(None));
    assert_eq!(run(Action::DoubleClick(canvas)), Ok(None));
    assert_eq!(run(Action::RightClick(canvas)), Ok(None));
    let off = run(Action::Press(button("Switched off")));
    assert!(matches!(off, Err(Trouble::Failed(_))));
    assert_eq!(run(Action::ReadText(name)), Ok(Some("Zoe".into())));
    let secret = id(&look, Role::PasswordField, "Secret word");
    let target = desk.mac.find(&Action::ReadText(secret), &look).unwrap();
    assert_eq!(target.control.unwrap().value, None);

    let lines = desk.rest();
    let count = |event, control| lines.iter().filter(|it| says(it, event, control)).count();
    assert_eq!(count("pressed", "Send"), 1);
    assert_eq!(count("deleted", "Carol"), 1);
    assert_eq!(count("pressed", "Loud"), 1);
    assert_eq!(count("pressed", "Save"), 1);
    assert_eq!(count("pressed", "Save As\u{2026}"), 1);
    assert_eq!(count("clicked", "Canvas"), 2, "{lines:?}");
    assert_eq!(count("double_clicked", "Canvas"), 1);
    assert_eq!(count("right_clicked", "Canvas"), 1);
    let look = desk.look();
    let value = |role, name| control(&look, role, name).value.clone().unwrap();
    assert_eq!(value(Role::CheckBox, "Loud"), "on");
    assert_eq!(value(Role::Slider, "Volume"), "70");
}

#[test]
#[ignore = "needs a screen"]
fn a_text_arrives_as_it_is_whatever_the_keyboard() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let message = id(&look, Role::TextArea, "Message");
    let text = "Größe: 5 €, naïve?\nSecond line, with a long tail of words so that it takes several inputs. 你好 👩‍👩‍👧 end";
    assert_eq!(
        desk.run(&look, Action::Type(message, text.into())),
        Ok(None)
    );
    let look = desk.look();
    let there = control(&look, Role::TextArea, "Message");
    assert!(there.focused);
    assert_eq!(there.value.as_deref(), Some(text));
}

#[test]
#[ignore = "needs a screen"]
fn typing_adds_to_what_is_already_in_a_field() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let name = id(&look, Role::TextField, "Name");
    let message = id(&look, Role::TextArea, "Message");
    let offer = Action::SetValue(name, "Offer for Riverside".into());
    assert_eq!(desk.run(&look, offer), Ok(None));
    // The focus goes away and comes back, and with it macOS selects the whole text.
    assert_eq!(desk.run(&look, Action::Press(message)), Ok(None));
    let typed = desk.run(&look, Action::Type(name, " (new)".into()));
    assert_eq!(typed, Ok(None));
    let look = desk.look();
    let there = control(&look, Role::TextField, "Name").value.as_deref();
    assert_eq!(there, Some("Offer for Riverside (new)"));
}

#[test]
#[ignore = "needs a screen"]
fn a_target_tells_all_fields_and_what_is_selected() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let name = id(&look, Role::TextField, "Name");
    let sam = Action::SetValue(name, "Sam".into());
    assert_eq!(desk.run(&look, sam), Ok(None));
    let send = Action::Press(id(&look, Role::Button, "Send"));
    let start = Instant::now();
    let target = desk.mac.find(&send, &look).unwrap();
    println!("found in {:?}", start.elapsed());
    // Everything answers here. If this fails, some answer of a healthy app is taken for one that did not come.
    assert!(target.complete);
    let content = |name: &str| {
        let field = target.fields.iter().find(|it| it.name == name);
        field
            .unwrap_or_else(|| panic!("no {name} in {:?}", target.fields))
            .content
            .as_str()
    };
    assert_eq!(
        [content("Name"), content("Message"), content("Secret word")],
        ["Sam", "", ""]
    );

    let mut rows = look.controls.iter().filter(|it| it.role == Role::Row);
    let bob = rows
        .find(|it| it.name.contains("Bob"))
        .expect("no row for Bob")
        .id;
    assert_eq!(desk.run(&look, Action::Press(bob)), Ok(None));
    let bin = Action::Key(bob, keys("backspace", true));
    let target = desk.mac.find(&bin, &look).unwrap();
    assert_eq!(target.selected, ["Bob"]);
}

#[test]
#[ignore = "needs a screen"]
fn after_stop_not_one_more_letter_arrives() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let message = id(&look, Role::TextArea, "Message");
    let signal = Signal::default();
    let person = signal.clone();
    let stopped = thread::spawn(move || {
        thread::sleep(Duration::from_millis(900));
        person.stop();
    });
    let text = "word ".repeat(4000);
    let result = desk.run_until(&look, Action::Type(message, text.clone()), &signal);
    stopped.join().unwrap();
    assert_eq!(result, Err(Trouble::Stopped));
    // What was on its way when Stop was pressed may still arrive, but nothing after it.
    let arrived = desk.rest().len();
    assert_eq!(desk.rest(), Vec::<String>::new());
    let look = desk.look();
    let there = control(&look, Role::TextArea, "Message").value.clone();
    println!("{arrived} inputs arrived");
    assert!(there.unwrap_or_default().len() < text.len() / 2);
}

#[test]
#[ignore = "needs a screen"]
fn a_window_that_comes_to_the_front_gets_at_most_the_key_on_its_way() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let message = id(&look, Role::TextArea, "Message");
    assert_eq!(desk.press(Role::Button, "Steal the focus"), Ok(None));
    let text = "word ".repeat(4000);
    let result = desk.run(&look, Action::Type(message, text));
    println!("{result:?}");
    assert!(matches!(
        result,
        Err(Trouble::Unclear | Trouble::LostFocus(_))
    ));
    desk.expect("stolen", "Other");
    typing::at_most_one_key(&desk.rest(), "Other");
}

#[test]
#[ignore = "needs a screen"]
fn the_row_that_moved_up_is_not_deleted_instead() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let alice = Action::Press(delete(&look, "Alice"));
    let target = desk.mac.find(&alice, &look).unwrap();
    let approved = approve(&alice, &target);

    // Somebody else changes the table while the person thinks about the question.
    let mut other = Mac::new(&env::temp_dir().join("openctrl-nothing"));
    other.only = desk.mac.only;
    let now = other.look(false).unwrap();
    let remove = Action::Press(id(&now, Role::Button, "Remove first"));
    let first = other.find(&remove, &now).unwrap();
    let removed = other.act(approve(&remove, &first), &Signal::default());
    assert_eq!(removed, Ok(None));
    desk.expect("pressed", "Remove first");

    let result = desk.mac.act(approved, &Signal::default());
    assert_eq!(result, Err(Trouble::Gone));
    assert_eq!(desk.mac.find(&alice, &look), Err(Trouble::Gone));
    let lines = desk.rest();
    assert!(!lines.iter().any(|it| it.contains("deleted")), "{lines:?}");
}

#[test]
#[ignore = "needs a screen"]
fn a_question_is_judged_with_all_its_words() {
    for button in ["Ask", "Ask and wait"] {
        let mut desk = Desk::new(&[]);
        assert_eq!(desk.press(Role::Button, button), Ok(None));
        desk.expect("pressed", button);
        desk.mac.settle(LONG);
        let look = desk.look();
        assert!(look.window.as_ref().unwrap().dialog);
        let ok = Action::Press(id(&look, Role::Button, "OK"));
        let target = desk.mac.find(&ok, &look).unwrap();
        for words in ["Delete 3 files?", "This cannot be undone.", "OK", "Cancel"] {
            let there = target.around.iter().any(|it| it == words);
            assert!(there, "{words} is missing in {:?}", target.around);
        }
        let cancel = Action::Press(id(&look, Role::Button, "Cancel"));
        assert_eq!(desk.run(&look, cancel), Ok(None));
        desk.expect("answered", "Cancel");
    }
}

#[test]
#[ignore = "needs a screen"]
fn an_app_that_hangs_does_not_hang_openctrl() {
    let mut desk = Desk::new(&[]);
    let before = desk.look();
    let start = Instant::now();
    let pressed = desk.press(Role::Button, "Hang");
    println!("{pressed:?} after {:?}", start.elapsed());
    assert_eq!(pressed, Ok(None));
    assert_eq!(desk.press(Role::Button, "Hang"), Ok(None));

    // While it hangs, a look comes back at once.
    let mut other = Mac::new(&env::temp_dir().join("openctrl-nothing"));
    other.only = desk.mac.only;
    let id = id(&before, Role::Button, "Hang");
    let target = desk.mac.find(&Action::Press(id), &before).unwrap();
    let approved = approve(&Action::Press(id), &target);
    let pid = desk.app.id();
    let looking = thread::spawn(move || {
        let mut mac = Mac::new(&env::temp_dir().join("openctrl-nothing-too"));
        mac.only = Some(pid);
        thread::sleep(A_WHILE);
        let start = Instant::now();
        (mac.look(false).is_err(), start.elapsed())
    });
    assert_eq!(desk.mac.act(approved, &Signal::default()), Ok(None));
    let (failed, took) = looking.join().unwrap();
    println!("a look at an app that hangs took {took:?}");
    assert!(failed);
    assert!(took < LONG);
    drop(other);
}

#[test]
#[ignore = "needs a screen"]
fn a_window_of_another_process_to_save_a_file_can_be_used() {
    let mut desk = Desk::new(&[]);
    assert_eq!(desk.press(Role::Button, "Save as file"), Ok(None));
    desk.expect("pressed", "Save as file");
    desk.mac.settle(LONG);
    let look = desk.look();
    assert!(look.window.as_ref().unwrap().dialog);
    let fields = look.controls.iter().filter(|it| it.role == Role::TextField);
    let field = fields
        .clone()
        .find(|it| it.value.as_deref() == Some("Untitled"));
    let field = field.expect("no field for the name").id;
    let typed = Action::SetValue(field, "Report".into());
    assert_eq!(desk.run(&look, typed), Ok(None));
    let look = desk.look();
    let is_there = |it: &Control| it.value.as_deref() == Some("Report");
    assert!(look.controls.iter().any(is_there));
    let cancel = Action::Press(id(&look, Role::Button, "Cancel"));
    assert_eq!(desk.run(&look, cancel), Ok(None));
    desk.expect("closed", "Save panel");

    // A key goes another way than what is set and pressed.
    assert_eq!(desk.press(Role::Button, "Save as file"), Ok(None));
    desk.expect("pressed", "Save as file");
    desk.mac.settle(LONG);
    let look = desk.look();
    let field = look.controls.iter().find(|it| it.focused);
    let field = field.expect("nothing in it has the keyboard").id;
    let escape = Action::Key(field, keys("escape", false));
    assert_eq!(desk.run(&look, escape), Ok(None));
    desk.expect("closed", "Save panel");
}

#[test]
#[ignore = "needs a screen"]
fn an_item_is_chosen_from_a_menu_that_opened() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let status = id(&look, Role::Text, "Waiting");
    assert_eq!(desk.run(&look, Action::RightClick(status)), Ok(None));
    desk.mac.settle(LONG);
    assert_eq!(desk.press(Role::MenuItem, "Forget it"), Ok(None));
    desk.expect("pressed", "Forget it");

    assert_eq!(desk.press(Role::PopUpButton, "Color"), Ok(None));
    desk.mac.settle(LONG);
    assert_eq!(desk.press(Role::MenuItem, "Blue"), Ok(None));
    desk.mac.settle(LONG);
    let look = desk.look();
    let color = control(&look, Role::PopUpButton, "Color");
    assert_eq!(color.value.as_deref(), Some("Blue"));
}

#[test]
#[ignore = "needs a screen"]
fn a_list_scrolls_and_a_place_in_a_picture_can_be_clicked() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let line = id(&look, Role::Text, "Line 3");
    let down = Action::Scroll {
        control: Some(line),
        direction: Direction::Down,
        pages: 1.0,
    };
    assert_eq!(desk.run(&look, down), Ok(None));
    assert_eq!(desk.mac.settle(LONG), Settled::Quiet);
    let look = desk.mac.look(true).unwrap();
    assert!(!look.controls.iter().any(|it| it.name == "Line 3"));
    assert!(look.controls.iter().any(|it| it.name == "Line 16"));

    let place = control(&look, Role::Image, "Canvas").place;
    let (x, y) = (place.x + 100.0, place.y + 40.0);
    let how = Click::Once;
    assert_eq!(desk.run(&look, Action::ClickAt { x, y, how }), Ok(None));
    desk.expect("clicked", "Canvas");
    let (x, y) = (1.0, 1.0);
    let elsewhere = desk.mac.find(&Action::ClickAt { x, y, how }, &look);
    assert!(elsewhere.is_err());
}

/// The points that the test app told, seen from the corner of its sheet.
fn ways(lines: &[String], event: &str) -> Vec<(f32, f32)> {
    let way = |line: &String| {
        let told = line.split_once(&format!(r#""event":"{event}""#))?.1;
        let told = told.split_once(r#""control":""#)?.1.split_once('"')?.0;
        let (x, y) = told.split_once(' ')?;
        Some((x.parse().ok()?, y.parse().ok()?))
    };
    lines.iter().filter_map(way).collect()
}

#[test]
#[ignore = "needs a screen"]
fn a_drawing_arrives_as_it_was_meant_and_the_pointer_stays() {
    let mut desk = Desk::new(&["--sheet"]);
    let look = desk.look();
    let sheet = look.controls.iter().find(|it| it.free.is_some());
    let sheet = sheet.unwrap_or_else(|| panic!("no area in {:#?}", look.controls));
    let free = sheet.free.unwrap();
    assert!(
        free.height < sheet.place.height - 30.0,
        "the button lies over it: {free:?}"
    );
    let corner = (free.x - sheet.place.x, free.y - sheet.place.y);
    let lines = Drawing::read("M 20 30 L 220 30 L 220 130 M 300 40 h 100").unwrap();
    let pointer = || objc2_app_kit::NSEvent::mouseLocation();
    let before = pointer();
    assert_eq!(desk.run(&look, Action::Draw(sheet.id, lines)), Ok(None));
    let told = desk.rest();
    let after = pointer();
    let is_near = |a: &(f32, f32), (x, y): (f32, f32)| {
        (a.0 - x - corner.0).abs() < 2.0 && (a.1 - y - corner.1).abs() < 2.0
    };
    let (down, up) = (ways(&told, "sheet_down"), ways(&told, "sheet_up"));
    assert_eq!((down.len(), up.len()), (2, 2), "{told:?}");
    assert!(is_near(&down[0], (20.0, 30.0)), "{told:?}");
    assert!(is_near(&up[0], (220.0, 130.0)), "{told:?}");
    assert!(is_near(&down[1], (300.0, 40.0)), "{told:?}");
    assert!(is_near(&up[1], (400.0, 40.0)), "{told:?}");
    // The app has to see the corner and enough of the way, not only the ends.
    let held = ways(&told, "sheet_held");
    assert!(held.len() > 20, "{told:?}");
    assert!(held.iter().any(|it| is_near(it, (220.0, 30.0))), "{told:?}");
    assert_eq!((before.x, before.y), (after.x, after.y));
}

#[test]
#[ignore = "needs a screen"]
fn a_movement_from_point_to_point_arrives_as_it_was_meant() {
    let mut desk = Desk::new(&["--sheet"]);
    let look = desk.mac.look(true).unwrap();
    let sheet = look.controls.iter().find(|it| it.free.is_some()).unwrap();
    let corner = (sheet.place.x, sheet.place.y);
    let at = |x: f32, y: f32| (corner.0 + x, corner.1 + y);
    let (from, to) = (at(80.0, 90.0), at(280.0, 90.0));
    assert_eq!(desk.run(&look, Action::DragAt { from, to }), Ok(None));
    let told = desk.rest();
    let is_near = |a: &(f32, f32), (x, y): (f32, f32)| (a.0 - x).hypot(a.1 - y) < 2.0;
    let (down, up) = (ways(&told, "sheet_down"), ways(&told, "sheet_up"));
    assert_eq!((down.len(), up.len()), (1, 1), "{told:?}");
    assert!(is_near(&down[0], (80.0, 90.0)), "{told:?}");
    assert!(is_near(&up[0], (280.0, 90.0)), "{told:?}");
    assert!(ways(&told, "sheet_held").len() > 20, "{told:?}");
}

#[test]
#[ignore = "needs a screen"]
fn stop_in_the_middle_of_a_line_lets_go_of_the_button() {
    let mut desk = Desk::new(&["--sheet"]);
    let events = std::mem::replace(&mut desk.events, channel().1);
    let look = desk.look();
    let sheet = look.controls.iter().find(|it| it.free.is_some()).unwrap();
    let line = Drawing::read("M 10 10 H 460 V 300 H 10 Z").unwrap();
    let line = Action::Draw(sheet.id, line);
    let target = desk.mac.find(&line, &look).unwrap();
    let signal = Signal::default();
    let person = signal.clone();
    // On a busy computer it takes a while until the line begins.
    let stopping = thread::spawn(move || {
        let mut told = Vec::new();
        while ways(&told, "sheet_held").len() < 5
            && let Ok(line) = events.recv_timeout(PATIENCE)
        {
            told.push(line);
        }
        person.stop();
        (events, told)
    });
    let drawn = desk.mac.act(approve(&line, &target), &signal);
    let (events, mut told) = stopping.join().unwrap();
    desk.events = events;
    assert_eq!(drawn, Err(Trouble::Stopped), "{told:?}");
    told.extend(desk.rest());
    assert_eq!(ways(&told, "sheet_down").len(), 1, "{told:?}");
    assert_eq!(ways(&told, "sheet_up").len(), 1, "{told:?}");
    let held = ways(&told, "sheet_held");
    println!("{} movements before the button was let go", held.len());
    assert!(held.len() >= 5, "{told:?}");
    // The whole line goes round three corners. It never comes to the last one.
    let is_last = |it: &(f32, f32)| it.0 < 20.0 && it.1 > 300.0;
    assert!(!held.iter().any(is_last), "{told:?}");
}

#[test]
#[ignore = "needs a screen"]
fn something_is_moved_without_the_pointer_and_pointed_at_with_it() {
    let mut desk = Desk::new(&[]);
    let pointer = || objc2_app_kit::NSEvent::mouseLocation();
    let before = pointer();
    let look = desk.look();
    let canvas = id(&look, Role::Image, "Canvas");
    let action = Action::Drag {
        from: canvas,
        to: id(&look, Role::Text, "Waiting"),
    };
    assert_eq!(desk.run(&look, action), Ok(None));
    for event in ["clicked", "dragged", "released"] {
        desk.expect(event, "Canvas");
    }
    let after = pointer();
    assert_eq!((before.x, before.y), (after.x, after.y));
    let look = desk.look();
    // Its own movement is not the hand of the person, or it would wait for itself before the next one.
    let signal = Signal::default();
    let _watch = crate::stop::StopWatch::for_task(signal.clone()).unwrap();
    assert_eq!(desk.run(&look, Action::Hover(canvas)), Ok(None));
    desk.expect("hovered", "Canvas");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(crate::person::did().moved, None);
    assert_eq!(signal.check(), Ok(()));
}

#[test]
#[ignore = "needs a screen"]
fn a_picture_of_one_app_shows_its_window_and_nothing_around_it() {
    let mut desk = Desk::new(&[]);
    let window = desk.look().window.unwrap();
    let listed = system::windows();
    let mut own = listed
        .iter()
        .filter(|it| it.pid == desk.app.id() && it.layer == 0);
    let png = picture::of_window(own.next().unwrap().number).expect("a picture");
    let pixels = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as f32;
    // Of the picture, as its first part tells it.
    let (width, height) = (pixels(16), pixels(20));
    let scale = width / window.place.width;
    assert!(scale >= 1.0, "{scale}");
    assert!((height - window.place.height * scale).abs() < 2.0);
    if let Some(folder) = std::env::var_os("SCREENSHOT_TO") {
        std::fs::write(std::path::Path::new(&folder).join("window.png"), &png).unwrap();
    }
    // No window with this number, no picture. Never one of something else.
    assert_eq!(picture::of_window(u32::MAX), None);
}

#[test]
#[ignore = "needs a screen"]
fn words_that_appear_later_are_waited_for_and_an_app_is_closed() {
    let mut desk = Desk::new(&[]);
    assert_eq!(desk.press(Role::Button, "Later"), Ok(None));
    let look = desk.look();
    assert_eq!(
        desk.run(&look, Action::WaitFor("ready".into(), LONG)),
        Ok(None)
    );
    let start = Instant::now();
    let never = Action::WaitFor("never there".into(), Duration::from_millis(500));
    assert!(matches!(desk.run(&look, never), Err(Trouble::Failed(_))));
    assert!(start.elapsed() < LONG);
    let close = Action::CloseApp("openctrl-test-app".into());
    assert_eq!(desk.run(&look, close), Ok(None));
    assert!(desk.app.wait().unwrap().success());
}

#[test]
#[ignore = "needs a screen"]
fn an_app_is_ended_without_asking_it() {
    let mut desk = Desk::new(&[]);
    let look = desk.look();
    let end = Action::EndApp("openctrl-test-app".into());
    assert_eq!(desk.run(&look, end), Ok(None));
    assert!(!desk.app.wait().unwrap().success());
}

#[test]
#[ignore = "needs a screen"]
fn a_window_goes_to_its_half_and_away_and_comes_back() {
    let mut desk = Desk::new(&["--movable"]);
    let window = desk.look().window.unwrap();
    let displays = arrange::displays();
    for position in [Position::Left, Position::Right, Position::Full] {
        let look = desk.look();
        let action = Action::Arrange(window.id, position);
        assert_eq!(desk.run(&look, action), Ok(None));
        let goal = arrange::goal(window.place, &displays, position).unwrap();
        let now = desk.look().window.unwrap().place;
        let near = |a: f32, b: f32| (a - b).abs() < 2.0;
        assert!(near(now.x, goal.x), "{position:?} {now:?} {goal:?}");
        assert!(near(now.width, goal.width), "{position:?} {now:?} {goal:?}");
    }
    let look = desk.look();
    let away = Action::Arrange(window.id, Position::Minimized);
    assert_eq!(desk.run(&look, away), Ok(None));
    assert_eq!(desk.run(&look, Action::FocusWindow(window.id)), Ok(None));
    assert_eq!(desk.look().window.unwrap().id, window.id);
}
