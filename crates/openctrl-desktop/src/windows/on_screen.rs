//! The whole way through the real system, with a small window of our own and with nothing else.
//!
//! These need a screen that nobody uses at that moment, so they run only when asked:
//!
//! `cargo test -p openctrl-desktop -- --ignored --test-threads 1`
//!
//! They read and touch only the window that a test has started itself, see `test_window`.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test ends when something is missing"
)]

use super::act::bring;
use super::clipboard::tests::{copied, copy, wide};
use super::input::Event;
use super::picture;
use super::pixels::Pixels;
use super::post::{pointer, post};
use super::stop::tests::move_as_a_person;
use super::taking::WindowsCamera;
pub(crate) use super::test_window::TITLE;
use super::test_window::{EVENT, page, program};
use super::{Windows, apps, dials, permissions, system, text};
use crate::screenshot;
use crate::seen::places::no_other_display;
use openctrl_core::action::{Action, Click, Direction, Keys, Position};
use openctrl_core::drawing::Drawing;
use openctrl_core::safety::{Approved, Rules, Told, Verdict};
use openctrl_core::screen::{
    Control, ControlId, Desktop, Look, Role, Settled, Signal, Target, Trouble, WindowId,
};
use std::collections::HashSet;
use std::io::{BufRead, BufReader};
use std::process::Child;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::UpdateWindow;
use windows::Win32::System::SystemServices::SS_BLACKRECT;
use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_CONTROL};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetSystemMetrics, GetWindowDisplayAffinity, PostMessageW,
    SM_CMONITORS, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_MINIMIZE, ShowWindow, WINDOW_STYLE,
    WM_CLOSE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
};
use windows::core::w;

mod aside;
mod ask;
mod hands;
mod opening;
mod taking;
mod typing;

const PATIENCE: Duration = Duration::from_secs(10);
const LONG: Duration = Duration::from_secs(2);
/// Long enough for something that must not arrive.
const A_WHILE: Duration = Duration::from_millis(500);

/// The window and openctrl's view of it.
pub(crate) struct Bench {
    app: Child,
    events: Receiver<String>,
    /// Whether a letter has arrived in the window.
    typed: Arc<AtomicBool>,
    pub(crate) handle: HWND,
    windows: Windows,
}

impl Bench {
    pub(crate) fn new() -> Bench {
        Bench::with("")
    }

    pub(crate) fn with(special: &str) -> Bench {
        system::count_in_pixels();
        let mut app = program(special).spawn().unwrap();
        let out = app.stdout.take().unwrap();
        let (send, events) = channel();
        let typed = Arc::new(AtomicBool::new(false));
        let letter = typed.clone();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Some((_, event)) = line.split_once(EVENT) {
                    if event.starts_with("letter ") {
                        letter.store(true, Ordering::SeqCst);
                    }
                    let _ = send.send(event.to_string());
                }
            }
        });
        // Windows tells about the first text and the first focus while the window is still being made.
        let handle = std::iter::from_fn(|| events.recv_timeout(PATIENCE).ok())
            .find_map(|event| event.strip_prefix("ready ")?.parse::<usize>().ok())
            .expect("the window did not open");
        let windows = Windows::only(app.id());
        let bench = Bench {
            app,
            events,
            typed,
            handle: HWND(handle as *mut _),
            windows,
        };
        assert_eq!(bring(bench.handle, &Signal::default()), Ok(()));
        bench
    }

    fn look(&mut self) -> Look {
        self.windows.look(false).unwrap()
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
        let target = self.windows.find(&action, look)?;
        self.windows.act(approve(&action, &target), signal)
    }

    fn press(&mut self, role: Role, name: &str) -> Result<Option<String>, Trouble> {
        let look = self.look();
        self.run(&look, Action::Press(id(&look, role, name)))
    }

    /// With the real pointer, in the middle of the button. openctrl clicks at a place only if it has a picture of it.
    pub(crate) fn click_at_send(&mut self) -> Result<Option<String>, Trouble> {
        let look = self.windows.look(true).unwrap();
        let send = control(&look, Role::Button, "Send").place;
        let (x, y) = (send.x + send.width / 2.0, send.y + send.height / 2.0);
        let how = Click::Once;
        self.run(&look, Action::ClickAt { x, y, how })
    }

    /// Puts the pointer where neither the left nor the middle button does anything, and gives back the place. Outside of this window
    /// the middle one can do something: on Windows 10 it lets a console scroll, and that console takes the front from whatever opens
    /// next. So a test also waits for "up middle" before it ends, or else the press reaches what lies below.
    pub(crate) fn point_at_nothing(&mut self) -> (i32, i32) {
        let look = self.windows.look(true).unwrap();
        let free = control(&look, Role::Text, "Waiting").place;
        let scale = system::scale(self.handle);
        let (x, y) = scale.pixel(free.x + free.width / 2.0, free.y + free.height / 2.0);
        post(&vec![Event::Move { x, y }]).unwrap();
        (x, y)
    }

    /// Waits for this event and gives back all others that came before it.
    pub(crate) fn expect(&self, event: &str) -> Vec<String> {
        let mut others = Vec::new();
        while let Ok(line) = self.events.recv_timeout(PATIENCE) {
            if line == event {
                return others;
            }
            others.push(line);
        }
        panic!("no {event}, but {others:?}");
    }

    /// Everything that has arrived a while later.
    fn rest(&self) -> Vec<String> {
        let end = Instant::now() + A_WHILE;
        let left = || end.saturating_duration_since(Instant::now());
        std::iter::from_fn(|| self.events.recv_timeout(left()).ok()).collect()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = self.app.kill();
        let _ = self.app.wait();
    }
}

/// The person at this desk is the test, and it says yes to its own window. A no of the rules stays a no.
pub fn approve(action: &Action, target: &Target) -> Approved {
    let told = Told {
        words: Some("Try every control of the test window.".into()),
        ..Told::default()
    };
    match Rules::default().judge(action, target, &told) {
        Verdict::Go(approved) => approved,
        Verdict::Ask(question) => question.person_said_yes(),
        Verdict::Never(why) => panic!("the rules do not allow it: {why}"),
    }
}

fn control<'a>(look: &'a Look, role: Role, name: &str) -> &'a Control {
    let is_it = |it: &&Control| it.role == role && it.name == name;
    let mut found = look.controls.iter().filter(is_it);
    match (found.next(), found.next()) {
        (Some(control), None) => control,
        (None, _) => panic!("no {role:?} {name:?} in {:#?}", look.controls),
        _ => panic!("more than one {role:?} {name:?} in {:#?}", look.controls),
    }
}

fn id(look: &Look, role: Role, name: &str) -> ControlId {
    control(look, role, name).id
}

fn keys(key: &str, main: bool) -> Keys {
    Keys {
        key: key.into(),
        main,
        ..Keys::default()
    }
}

fn plain(text: Option<&str>) -> String {
    text.unwrap_or_default()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

#[test]
#[ignore = "needs a screen"]
fn a_look_shows_what_is_in_the_window_and_never_a_password() {
    let mut bench = Bench::new();
    let start = Instant::now();
    let look = bench.look();
    println!("the first look took {:?}", start.elapsed());
    let window = look.window.as_ref().unwrap();
    assert_eq!(window.title, TITLE);
    assert!(!window.dialog);
    assert_eq!(window.address, None);
    assert_eq!(look.front.pid, bench.app.id());
    assert!(look.front.id.ends_with(".exe"), "{:?}", look.front);
    assert!(!look.cut);
    assert_eq!(look.others, []);

    assert!(
        control(&look, Role::TextField, "Name").focused,
        "{:#?}",
        look.controls
    );
    assert_eq!(
        control(&look, Role::PasswordField, "Secret word").value,
        None
    );
    let everything = format!("{look:?}");
    assert!(!everything.contains("sesame") && !everything.contains('\u{25cf}'));

    control(&look, Role::TextArea, "Message");
    assert!(!control(&look, Role::Button, "Switched off").enabled);
    assert!(control(&look, Role::Button, "Send").enabled);
    let value = |role, name| control(&look, role, name).value.as_deref();
    assert_eq!(value(Role::CheckBox, "Loud"), Some("off"));
    assert_eq!(value(Role::PopUpButton, "Color"), Some("Red"));
    control(&look, Role::Row, "Line 1");
    assert!(
        !look.controls.iter().any(|it| it.name == "Line 40"),
        "out of view"
    );

    let mut times: Vec<_> = (0..15)
        .map(|_| {
            let start = Instant::now();
            bench.look();
            start.elapsed()
        })
        .collect();
    times.sort_unstable();
    let controls = look.controls.len();
    println!(
        "{controls} controls: {:?} in the middle, {:?} at most",
        times[7], times[14]
    );
    assert!(times[7] < Duration::from_millis(250));
}

#[test]
#[ignore = "needs a screen"]
fn an_action_is_judged_by_what_it_would_reach() {
    let mut bench = Bench::new();
    let look = bench.look();
    let mut find = |action| bench.windows.find(&action, &look).unwrap();

    let send = find(Action::Press(id(&look, Role::Button, "Send")));
    assert_eq!(send.control.unwrap().name, "Send");
    assert_eq!(send.language.as_deref(), Some("en"));
    let name = id(&look, Role::TextField, "Name");
    let save = find(Action::Key(name, keys("s", true)));
    assert_eq!(save.menu_item, ["File", "Save"]);
    assert_eq!(save.pressed_by_key, None);
    let bin = find(Action::Key(name, keys("delete", true)));
    assert_eq!(bin.menu_item, ["Edit", "Move to Bin"]);
    let sent = find(Action::Key(name, keys("return", false)));
    assert_eq!(sent.pressed_by_key.unwrap().name, "Send");
    let typed = find(Action::Type(name, "Hello\n".into()));
    assert_eq!(typed.pressed_by_key.unwrap().name, "Send");
    let letter = find(Action::Type(name, "Hello".into()));
    assert_eq!(letter.pressed_by_key, None);
    let menu = find(Action::Menu(vec!["file".into(), "Save As\u{2026}".into()]));
    assert_eq!(menu.menu_item, ["File", "Save As..."]);
    let gone = Action::Menu(vec!["File".into(), "Print".into()]);
    let Err(Trouble::NotInMenu(instead)) = bench.windows.find(&gone, &look) else {
        panic!("found it")
    };
    assert!(instead.contains("Save, Save As..."), "{instead}");
    assert_eq!(
        bench.rest(),
        Vec::<String>::new(),
        "finding alone does nothing"
    );
}

#[test]
#[ignore = "needs a screen"]
fn a_target_tells_all_fields_and_what_is_selected() {
    let mut bench = Bench::new();
    let look = bench.look();
    let name = id(&look, Role::TextField, "Name");
    let sam = Action::SetValue(name, "Sam".into());
    assert_eq!(bench.run(&look, sam), Ok(None));
    let send = Action::Press(id(&look, Role::Button, "Send"));
    let start = Instant::now();
    let target = bench.windows.find(&send, &look).unwrap();
    println!("found in {:?}", start.elapsed());
    // Everything answers here. If this fails, some answer of a healthy app is taken for one that did not come.
    assert!(target.complete, "{target:?}");
    let content = |name: &str| {
        let field = target.fields.iter().find(|it| it.name == name);
        let field = field.unwrap_or_else(|| panic!("no {name} in {:?}", target.fields));
        field.content.as_str()
    };
    assert_eq!(
        ["Name", "Message", "Secret word", "PIN"].map(content),
        ["Sam", "", "", ""]
    );
    let all = target.around.join("\n");
    assert!(all.contains("Sam") && all.contains("PIN"), "{all}");
    assert!(!all.contains("4711") && !all.contains("sesame"), "{all}");
    // Also what is scrolled out of view.
    assert!(all.contains("Line 40"), "{all}");
    assert_eq!(target.unticked, ["Loud"]);

    let line = id(&look, Role::Row, "Line 2");
    assert_eq!(bench.run(&look, Action::Press(line)), Ok(None));
    let bin = Action::Key(line, keys("delete", true));
    let target = bench.windows.find(&bin, &look).unwrap();
    assert_eq!(target.selected, ["Line 2"]);
}

#[test]
#[ignore = "needs a screen"]
fn a_number_that_changes_ends_an_approval_and_a_clock_does_not() {
    let mut bench = Bench::with("ticking");
    let look = bench.look();
    let send = Action::Press(id(&look, Role::Button, "Send"));
    let target = bench.windows.find(&send, &look).unwrap();
    // The person thinks about it.
    thread::sleep(Duration::from_secs(4));
    let approved = approve(&send, &target);
    assert_eq!(bench.windows.act(approved, &Signal::default()), Ok(None));
    bench.expect("pressed Send");

    let target = bench.windows.find(&send, &look).unwrap();
    let mut other = Windows::only(bench.app.id());
    let now = other.look(false).unwrap();
    let write = Action::SetValue(id(&now, Role::TextField, "Name"), "5".into());
    let first = other.find(&write, &now).unwrap();
    let written = other.act(approve(&write, &first), &Signal::default());
    assert_eq!(written, Ok(None));
    let approved = approve(&send, &target);
    let result = bench.windows.act(approved, &Signal::default());
    assert_eq!(result, Err(Trouble::Gone));
}

#[test]
#[ignore = "needs a screen"]
fn every_kind_of_control_does_what_was_asked() {
    let mut bench = Bench::new();
    let look = bench.look();
    let button = |name| id(&look, Role::Button, name);
    assert_eq!(bench.run(&look, Action::Press(button("Send"))), Ok(None));
    for _ in 0..2 {
        // The second time it is on already and must not go off again.
        let look = bench.look();
        let loud = Action::SetValue(id(&look, Role::CheckBox, "Loud"), "on".into());
        assert_eq!(bench.run(&look, loud), Ok(None));
    }
    let name = id(&look, Role::TextField, "Name");
    assert_eq!(
        bench.run(&look, Action::SetValue(name, "Zoe".into())),
        Ok(None)
    );
    assert_eq!(
        bench.run(&look, Action::ReadText(name)),
        Ok(Some("Zoe".into()))
    );
    assert_eq!(
        bench.run(&look, Action::Key(name, keys("s", true))),
        Ok(None)
    );
    let menu = Action::Menu(vec!["File".into(), "Save As".into()]);
    assert_eq!(bench.run(&look, menu), Ok(None));
    let line = id(&look, Role::Row, "Line 2");
    assert_eq!(bench.run(&look, Action::DoubleClick(line)), Ok(None));
    let off = bench.run(&look, Action::Press(button("Switched off")));
    assert!(matches!(off, Err(Trouble::Failed(_))), "{off:?}");
    let secret = id(&look, Role::PasswordField, "Secret word");
    let read = Action::ReadText(secret);
    let target = bench.windows.find(&read, &look).unwrap();
    assert_eq!(target.control.unwrap().value, None);
    assert_eq!(
        bench.run(&look, Action::Type(secret, "abc".into())),
        Ok(None)
    );

    let lines = bench.rest();
    let count = |event| lines.iter().filter(|it| *it == event).count();
    for once in [
        "pressed Send",
        "pressed Loud",
        "chosen Save",
        "chosen Save As",
        "double_clicked Lines",
    ] {
        assert_eq!(count(once), 1, "{once} in {lines:?}");
    }
    assert_eq!(count("changed Secret word"), 3, "{lines:?}");
    let look = bench.look();
    assert_eq!(
        control(&look, Role::CheckBox, "Loud").value.as_deref(),
        Some("on")
    );
    assert_eq!(
        control(&look, Role::TextField, "Name").value.as_deref(),
        Some("Zoe")
    );

    let send = Action::Key(id(&look, Role::TextField, "Name"), keys("return", false));
    assert_eq!(bench.run(&look, send), Ok(None));
    bench.expect("pressed Send");
}

/// The bar is open while the person asks for it.
#[test]
#[ignore = "needs a screen"]
fn a_picture_of_the_screen_shows_the_apps_and_not_our_own_windows() {
    let bench = Bench::new();
    let area = system::seen(bench.handle).unwrap();
    // Where the window of the app is empty.
    let (left, top) = (area.right - 60, area.bottom - 60);
    // SAFETY: the window belongs to this thread and is gone before it ends.
    let own = unsafe {
        let style = WS_POPUP | WS_VISIBLE | WINDOW_STYLE(SS_BLACKRECT.0);
        let kind = WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let own = CreateWindowExW(
            kind,
            w!("STATIC"),
            w!(""),
            style,
            left,
            top,
            40,
            40,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let _ = UpdateWindow(own);
        own
    };
    let look = || Err(Trouble::NoAnswer);
    let taken = screenshot::of_screen(
        false,
        &Rules::default(),
        &Signal::default(),
        &mut WindowsCamera,
        look,
    );
    // SAFETY: only reads a state and closes the window from above.
    let still_hidden = unsafe {
        let mut hidden = 1;
        GetWindowDisplayAffinity(own, &mut hidden).unwrap();
        DestroyWindow(own).unwrap();
        hidden
    };
    let taken = Pixels::from_png(&taken.expect("no picture")[0]).unwrap();
    // SAFETY: only reads numbers.
    let start = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
        )
    };
    let at = |x: i32, y: i32| {
        let place = ((y - start.1) as usize * taken.width + (x - start.0) as usize) * 4;
        &taken.bytes[place..place + 3]
    };
    assert_eq!(
        at(left + 20, top + 20),
        at(left - 20, top + 20),
        "our own window is in it"
    );
    assert_ne!(
        at(left - 20, top + 20),
        [0; 3],
        "the window of the app is not in it"
    );
    assert_eq!(
        still_hidden, 0,
        "a picture that the person takes themselves would miss it"
    );
}

#[test]
#[ignore = "needs a screen"]
fn a_picture_of_one_app_shows_its_window_and_nothing_around_it() {
    let mut bench = Bench::new();
    let look = bench.look();
    let pid = look.front.pid;
    let window = system::app_windows()
        .into_iter()
        .find(|it| system::app_of(*it) == pid)
        .unwrap();
    let area = system::seen(window).unwrap();
    let png = picture::of_window(window).expect("no picture");
    let taken = Pixels::from_png(&png).unwrap();
    let size = |it: i32| usize::try_from(it).unwrap();
    assert_eq!(
        (taken.width, taken.height),
        (size(area.width()), size(area.height()))
    );
    // Away from the screen there is nothing to show, and never something else instead.
    // SAFETY: only changes how the window of the test app is shown.
    let _ = unsafe { ShowWindow(window, SW_MINIMIZE) };
    let name = look.front.name.clone();
    let taken = bench.run(&look, Action::Photograph(name, None));
    assert_eq!(
        taken,
        Err(Trouble::Failed(crate::screenshot::NO_WINDOW.into()))
    );
}

#[test]
#[ignore = "needs a screen"]
fn a_text_arrives_as_it_is_whatever_the_keyboard() {
    let mut bench = Bench::new();
    let look = bench.look();
    let message = id(&look, Role::TextArea, "Message");
    let text = "Größe: 5 €, naïve?\nSecond line, with a long tail of words so that it takes several inputs. 你好 👋 end";
    assert_eq!(
        bench.run(&look, Action::Type(message, text.into())),
        Ok(None)
    );
    // Like the task loop. The first letters of another script can keep an app busy for a moment.
    bench.windows.settle(LONG);
    let look = bench.look();
    let there = control(&look, Role::TextArea, "Message");
    assert!(there.focused);
    assert_eq!(plain(there.value.as_deref()), text);
}

/// An editor adds brackets and spaces to what comes letter by letter.
#[test]
#[ignore = "needs a screen"]
fn code_is_pasted_and_the_clipboard_is_given_back() {
    let code = "def total(rows):\n    if not rows:\n\t\treturn 0\n";
    let own = wide("what the person had copied");
    copy(&[("text", &own)]);
    let mut bench = Bench::new();
    let look = bench.look();
    let message = id(&look, Role::TextArea, "Message");
    let before = control(&look, Role::TextArea, "Message").value.clone();
    assert_eq!(
        bench.run(&look, Action::Type(message, code.into())),
        Ok(None)
    );
    let look = bench.look();
    let now = &control(&look, Role::TextArea, "Message").value;
    let wanted = plain(before.as_deref()) + code;
    assert_eq!(plain(now.as_deref()), wanted);
    let typed = bench.rest();
    let is_letter = |it: &&String| it.starts_with("letter ");
    assert_eq!(typed.iter().find(is_letter), None);
    assert_eq!(copied("text"), Some(own));
}

/// Each part behind the one before, and nothing of what was there is lost.
#[test]
#[ignore = "needs a screen"]
fn a_long_story_is_pasted_part_by_part() {
    let own = wide("what the person had copied");
    copy(&[("text", &own)]);
    let mut bench = Bench::new();
    let look = bench.look();
    let before = control(&look, Role::TextArea, "Message").value.clone();
    let mut wanted = plain(before.as_deref());
    for number in 1..=3 {
        let line = "\u{201c}Come back,\u{201d} it said. वह लौट आया। The sea is not angry any more.";
        let lines: Vec<_> = (0..20).map(|it| format!("{number}.{it} {line}")).collect();
        let part = lines.join("\n\n");
        let look = bench.look();
        let message = id(&look, Role::TextArea, "Message");
        let done = bench.run(&look, Action::Type(message, part.clone()));
        assert_eq!(done, Ok(None), "{number}");
        wanted += &part;
    }
    let look = bench.look();
    let message = id(&look, Role::TextArea, "Message");
    let there = bench.run(&look, Action::ReadText(message)).unwrap();
    assert_eq!(plain(there.as_deref()), wanted);
    let typed = bench.rest();
    let is_letter = |it: &&String| it.starts_with("letter ");
    assert_eq!(typed.iter().find(is_letter), None);
    assert_eq!(copied("text"), Some(own));
}

/// The rules compare a new text with the old one, and have to know that this is not all of it.
#[test]
#[ignore = "needs a screen"]
fn a_text_that_is_too_long_for_the_list_never_looks_complete() {
    let mut bench = Bench::with("silent");
    for text in ["word ".repeat(1000), "👍".repeat(1100)] {
        let look = bench.look();
        let message = id(&look, Role::TextArea, "Message");
        let set = Action::SetValue(message, text.clone());
        assert_eq!(bench.run(&look, set), Ok(None));
        let look = bench.look();
        let message = control(&look, Role::TextArea, "Message");
        let value = message.value.as_deref().unwrap();
        assert!(value.ends_with('…'), "{} characters", value.chars().count());
        let read = Action::ReadText(message.id);
        assert_eq!(bench.run(&look, read), Ok(Some(text)));
    }
}

/// It was judged as a text for this field. The next one can be the one that sends or pays.
#[test]
#[ignore = "needs a screen"]
fn a_text_with_a_tab_does_not_go_on_in_the_next_field() {
    let mut bench = Bench::new();
    let look = bench.look();
    let name = id(&look, Role::TextField, "Name");
    let result = bench.run(&look, Action::Type(name, "Zoe\tabc".into()));
    assert_eq!(result, Err(Trouble::Unclear));
    let lines = bench.rest();
    assert!(
        !lines.iter().any(|it| it == "changed Secret word"),
        "{lines:?}"
    );
    let look = bench.look();
    assert_eq!(
        control(&look, Role::TextField, "Name").value.as_deref(),
        Some("Zoe")
    );
}

#[test]
#[ignore = "needs a screen"]
fn the_row_that_moved_up_is_not_pressed_instead() {
    let mut bench = Bench::new();
    let look = bench.look();
    let line = Action::DoubleClick(id(&look, Role::Row, "Line 1"));
    let target = bench.windows.find(&line, &look).unwrap();
    let approved = approve(&line, &target);

    // Somebody else changes the list while the person thinks about the question.
    let mut other = Windows::only(bench.app.id());
    let now = other.look(false).unwrap();
    let remove = Action::Press(id(&now, Role::Button, "Remove first"));
    let first = other.find(&remove, &now).unwrap();
    assert_eq!(
        other.act(approve(&remove, &first), &Signal::default()),
        Ok(None)
    );
    bench.expect("pressed Remove first");

    assert_eq!(
        bench.windows.act(approved, &Signal::default()),
        Err(Trouble::Gone)
    );
    assert_eq!(bench.windows.find(&line, &look), Err(Trouble::Gone));
    let lines = bench.rest();
    assert!(
        !lines.iter().any(|it| it.contains("double_clicked")),
        "{lines:?}"
    );
}

/// Many lists select what gets the focus, or their first line. The question named something else.
#[test]
#[ignore = "needs a screen"]
fn a_key_does_not_go_to_what_a_list_selects_when_it_gets_the_focus() {
    let mut wrong = Vec::new();
    for special in ["chooses", "chooses_later"] {
        for chosen in [None, Some("Line 3")] {
            let mut bench = Bench::with(special);
            let look = bench.look();
            if let Some(name) = chosen {
                let line = id(&look, Role::Row, name);
                assert_eq!(bench.run(&look, Action::Press(line)), Ok(None));
                let name = id(&look, Role::TextField, "Name");
                assert_eq!(bench.run(&look, Action::Press(name)), Ok(None));
                bench.rest();
            }
            let delete = Action::Key(id(&look, Role::Row, "Line 2"), keys("delete", false));
            let named = bench.windows.find(&delete, &look).unwrap().selected;
            let mut result = bench.run(&look, delete.clone());
            let mut lines = bench.rest();
            // On a busy computer, the list can need longer than openctrl waits. Then nothing was pressed, and it is asked again.
            for _ in 0..4 {
                if !lines.is_empty() || !matches!(result, Err(Trouble::Failed(_))) {
                    break;
                }
                result = bench.run(&look, delete.clone());
                lines = bench.rest();
            }
            if result != Err(Trouble::Gone) || lines.iter().any(|it| it == "key Lines") {
                wrong.push(format!("{special} {named:?}: {result:?} {lines:?}"));
                continue;
            }
            // A question that names what is selected now counts, and then the key goes out.
            let look = bench.look();
            let named = bench.windows.find(&delete, &look).unwrap().selected;
            let [selected] = &named[..] else {
                panic!("{named:?}");
            };
            let delete = Action::Key(id(&look, Role::Row, selected), keys("delete", false));
            assert_eq!(bench.run(&look, delete), Ok(None));
            bench.expect("key Lines");
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Nothing came to the front, so the AI must not hear that. It would try the same once more.
#[test]
#[ignore = "needs a screen"]
fn a_control_that_cannot_have_the_focus_is_named_together_with_what_has_it() {
    let mut bench = Bench::new();
    let look = bench.look();
    // Even a classic text can have it, but not a button in the title of the window.
    let button = id(&look, Role::Button, "Minimize window");
    let escape = Action::Key(button, keys("escape", false));
    let result = bench.run(&look, escape);
    let Err(Trouble::Failed(why)) = result else {
        panic!("{result:?}");
    };
    let expected =
        "\u{201c}Minimize window\u{201d} cannot have the keyboard. \u{201c}Name\u{201d} has it.";
    assert!(why.starts_with(expected), "{why}");
    assert_eq!(bench.rest(), [""; 0]);
}

#[test]
#[ignore = "needs a screen"]
fn another_window_in_front_is_still_named_as_that() {
    let mut bench = Bench::new();
    let look = bench.look();
    let escape = Action::Key(id(&look, Role::Text, "Here"), keys("escape", false));
    let target = bench.windows.find(&escape, &look).unwrap();
    let _other = Bench::new();
    let approved = approve(&escape, &target);
    let result = bench.windows.act(approved, &Signal::default());
    assert!(matches!(result, Err(Trouble::LostFocus(_))), "{result:?}");
    assert_eq!(bench.rest(), [""; 0]);
}

#[test]
#[ignore = "needs a screen"]
fn a_key_goes_to_a_list_that_keeps_what_is_selected() {
    let mut bench = Bench::new();
    let look = bench.look();
    let line = id(&look, Role::Row, "Line 2");
    assert_eq!(bench.run(&look, Action::Press(line)), Ok(None));
    let name = id(&look, Role::TextField, "Name");
    assert_eq!(bench.run(&look, Action::Press(name)), Ok(None));
    for key in ["delete", "down"] {
        let look = bench.look();
        let key = Action::Key(id(&look, Role::Row, "Line 2"), keys(key, false));
        assert_eq!(bench.run(&look, key.clone()), Ok(None), "{key:?}");
        bench.expect("key Lines");
    }
}

/// openctrl waits until two clicks at one place are no double click. In that time something else can come there.
#[test]
#[ignore = "needs a screen"]
fn a_click_does_not_go_to_what_came_there_while_openctrl_waited() {
    let mut wrong = Vec::new();
    let how = Click::Once;
    for by_point in [false, true] {
        let mut bench = Bench::with("covers");
        let look = bench.windows.look(true).unwrap();
        let here = control(&look, Role::Text, "Here");
        let (x, y) = (here.place.x + 5.0, here.place.y + 5.0);
        let click = match by_point {
            false => Action::Press(here.id),
            true => Action::ClickAt { x, y, how },
        };
        assert_eq!(bench.run(&look, click.clone()), Ok(None));
        bench.expect("down window");
        let result = bench.run(&look, click);
        let lines = bench.rest();
        let is_covered = lines.iter().any(|it| it == "covered Here");
        if !is_covered || result.is_ok() || lines.iter().any(|it| it == "pressed Trap") {
            wrong.push(format!("by point {by_point}: {result:?} {lines:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Nobody has judged that button.
#[test]
#[ignore = "needs a screen"]
fn a_click_does_not_press_a_button_in_the_middle_of_it() {
    let mut bench = Bench::with("holds");
    let look = bench.windows.look(true).unwrap();
    let here = control(&look, Role::Text, "Here");
    assert_eq!(bench.run(&look, Action::Press(here.id)), Ok(None));
    bench.expect("down window");
}

#[test]
#[ignore = "needs a screen"]
fn two_clicks_at_one_place_are_two_clicks() {
    let mut bench = Bench::new();
    let look = bench.look();
    let here = Action::Press(id(&look, Role::Text, "Here"));
    for _ in 0..2 {
        assert_eq!(bench.run(&look, here.clone()), Ok(None));
        bench.expect("down window");
    }
}

/// A key that a person holds. It is let go in any case, or every other test would suffer.
struct Holding(VIRTUAL_KEY);

impl Holding {
    fn new(key: VIRTUAL_KEY) -> Holding {
        move_as_a_person(key, true);
        Holding(key)
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        move_as_a_person(self.0, false);
    }
}

/// With Control, a click opens or selects something else, and a drag makes a copy.
#[test]
#[ignore = "needs a screen"]
fn a_key_that_somebody_holds_does_not_change_what_the_mouse_does() {
    let mut bench = Bench::new();
    let look = bench.look();
    let line = Action::DoubleClick(id(&look, Role::Row, "Line 2"));
    let (from, to) = (
        id(&look, Role::Text, "Waiting"),
        id(&look, Role::Text, "Here"),
    );
    let mut wrong = Vec::new();
    for action in [line.clone(), Action::Drag { from, to }] {
        let holding = Holding::new(VK_CONTROL);
        let result = bench.run(&look, action.clone());
        drop(holding);
        let mut lines = bench.rest();
        // That is Control itself.
        lines.retain(|it| it != "key Lines");
        if result != Err(Trouble::Held) || !lines.is_empty() {
            wrong.push(format!("{action:?}: {result:?} {lines:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");

    // One that is let go soon only makes it wait.
    let holding = Holding::new(VK_CONTROL);
    let person = thread::spawn(move || {
        thread::sleep(Duration::from_millis(400));
        drop(holding);
    });
    assert_eq!(bench.run(&look, line), Ok(None));
    person.join().unwrap();
    bench.expect("double_clicked Lines");
}

/// The points where the button went down, was held and went up, seen from the corner of the area.
fn ways(lines: &[String], what: &str) -> Vec<(i32, i32)> {
    let way = |line: &String| {
        let (x, y) = line.strip_prefix(what)?.trim().split_once(' ')?;
        Some((x.parse().ok()?, y.parse().ok()?))
    };
    lines.iter().filter_map(way).collect()
}

#[test]
#[ignore = "needs a screen"]
fn a_drawing_arrives_as_it_was_meant() {
    let mut bench = Bench::with("sheet");
    let look = bench.look();
    let sheet = look.controls.iter().find(|it| it.free.is_some());
    let sheet = sheet.unwrap_or_else(|| panic!("no area in {:#?}", look.controls));
    // The rules have to know that a click there is one on a sheet.
    let (x, y) = sheet.free.map(|it| (it.x + 9.0, it.y + 9.0)).unwrap();
    let how = Click::Once;
    let click = bench.windows.find(&Action::ClickAt { x, y, how }, &look);
    assert!(click.unwrap().control.unwrap().free.is_some());
    let lines = Drawing::read("M 20 30 L 220 30 L 220 130 M 300 40 h 100").unwrap();
    let drawing = Action::Draw(sheet.id, lines);
    let scale = system::scale(bench.handle).factor;
    assert_eq!(bench.run(&look, drawing), Ok(None));
    let told = bench.rest();
    let pixel = |x: f32, y: f32| ((x * scale) as i32, (y * scale) as i32);
    let is_near = |a: &(i32, i32), b: (i32, i32)| a.0.abs_diff(b.0) < 3 && a.1.abs_diff(b.1) < 3;
    let (down, up) = (ways(&told, "sheet down"), ways(&told, "sheet up"));
    assert_eq!((down.len(), up.len()), (2, 2), "{told:?}");
    assert!(is_near(&down[0], pixel(20.0, 30.0)), "{told:?}");
    assert!(is_near(&up[0], pixel(220.0, 130.0)), "{told:?}");
    assert!(is_near(&down[1], pixel(300.0, 40.0)), "{told:?}");
    assert!(is_near(&up[1], pixel(400.0, 40.0)), "{told:?}");
    // The app has to see the corner and enough of the way, not only the ends.
    let held = ways(&told, "sheet held");
    assert!(held.len() > 20, "{told:?}");
    assert!(
        held.iter().any(|it| is_near(it, pixel(220.0, 30.0))),
        "{told:?}"
    );
}

#[test]
#[ignore = "needs a screen"]
fn a_movement_from_point_to_point_arrives_as_it_was_meant() {
    let mut bench = Bench::with("sheet");
    let look = bench.windows.look(true).unwrap();
    let sheet = look.controls.iter().find(|it| it.free.is_some()).unwrap();
    let (corner, id) = (sheet.place, sheet.id);
    let at = |x: f32, y: f32| (corner.x + x, corner.y + y);
    let (from, to) = (at(80.0, 90.0), at(280.0, 90.0));
    let movement = Action::DragAt { from, to };
    let target = bench.windows.find(&movement, &look).unwrap();
    for control in [&target.control, &target.drop] {
        assert!(control.as_ref().unwrap().free.is_some(), "{id:?}");
    }
    let scale = system::scale(bench.handle).factor;
    assert_eq!(bench.run(&look, movement), Ok(None));
    let told = bench.rest();
    let pixel = |x: f32, y: f32| ((x * scale) as i32, (y * scale) as i32);
    let is_near = |a: &(i32, i32), b: (i32, i32)| a.0.abs_diff(b.0) < 3 && a.1.abs_diff(b.1) < 3;
    let (down, up) = (ways(&told, "sheet down"), ways(&told, "sheet up"));
    assert_eq!((down.len(), up.len()), (1, 1), "{told:?}");
    assert!(is_near(&down[0], pixel(80.0, 90.0)), "{told:?}");
    assert!(is_near(&up[0], pixel(280.0, 90.0)), "{told:?}");
    assert!(ways(&told, "sheet held").len() > 15, "{told:?}");
}

#[test]
#[ignore = "needs a screen"]
fn stop_in_the_middle_of_a_line_lets_go_of_the_button() {
    let mut bench = Bench::with("sheet");
    let look = bench.look();
    let sheet = look.controls.iter().find(|it| it.free.is_some()).unwrap();
    let line = Drawing::read("M 10 10 H 500 V 200 H 10 Z").unwrap();
    let signal = Signal::default();
    let person = signal.clone();
    let stopping = thread::spawn(move || {
        thread::sleep(Duration::from_millis(900));
        person.stop();
    });
    let drawn = bench.run_until(&look, Action::Draw(sheet.id, line), &signal);
    assert_eq!(drawn, Err(Trouble::Stopped));
    stopping.join().unwrap();
    let told = bench.rest();
    assert_eq!(ways(&told, "sheet down").len(), 1, "{told:?}");
    assert_eq!(ways(&told, "sheet up").len(), 1, "{told:?}");
}

#[test]
#[ignore = "needs a screen"]
fn a_question_is_judged_with_all_its_words() {
    let mut bench = Bench::new();
    assert_eq!(bench.press(Role::Button, "Ask"), Ok(None));
    bench.expect("pressed Ask");
    bench.windows.settle(LONG);
    let look = bench.look();
    assert!(look.window.as_ref().unwrap().dialog, "{:?}", look.window);
    let ok = Action::Press(id(&look, Role::Button, "OK"));
    let around = bench.windows.find(&ok, &look).unwrap().around.join("\n");
    for words in ["Delete 3 files?", "This cannot be undone.", "OK", "Cancel"] {
        assert!(around.contains(words), "{words} is missing in {around}");
    }
    let anything = id(&look, Role::Button, "Cancel");
    let sent = bench
        .windows
        .find(&Action::Key(anything, keys("return", false)), &look)
        .unwrap();
    assert_eq!(
        sent.pressed_by_key.unwrap().name,
        "Cancel",
        "the button with the focus wins"
    );
    assert_eq!(bench.run(&look, Action::Press(anything)), Ok(None));
    bench.expect("answered Cancel");
}

/// The app's own window is behind it, and that one can move while it waits.
#[test]
#[ignore = "needs a screen"]
fn a_message_in_front_is_in_the_picture_and_its_window_moves() {
    let mut bench = Bench::new();
    assert_eq!(bench.press(Role::Button, "Ask"), Ok(None));
    bench.expect("pressed Ask");
    bench.windows.settle(LONG);
    let look = bench.look();
    let message = look.window.as_ref().unwrap().id;
    let area = system::seen(system::front_window().unwrap()).unwrap();
    let pictures = || -> Vec<_> {
        let folder = std::fs::read_dir(dials::folder().unwrap()).unwrap();
        folder.map(|it| it.unwrap().path()).collect()
    };
    let before = pictures();
    let name = look.front.name.clone();
    let taken = bench.run(&look, Action::Photograph(name, Some(message)));
    assert!(matches!(taken, Ok(Some(_))), "{taken:?}");
    let mut new = pictures();
    new.retain(|it| !before.contains(it));
    let [file] = &new[..] else { panic!("{new:?}") };
    let taken = Pixels::from_png(&std::fs::read(file).unwrap()).unwrap();
    std::fs::remove_file(file).unwrap();
    let size = (taken.width as i32, taken.height as i32);
    assert_eq!(size, (area.width(), area.height()));

    let left = Action::Arrange(message, Position::Left);
    assert_eq!(bench.run(&look, left), Ok(None));
    let (_, free) = system::areas(system::display(bench.handle)).unwrap();
    let seen = system::seen(bench.handle).unwrap();
    assert!(seen.left.abs_diff(free.left) <= 8, "{seen:?} of {free:?}");
    let middle = free.left + free.width() / 2;
    assert!(seen.right.abs_diff(middle) <= 8, "{seen:?} of {free:?}");
    assert_eq!(bench.press(Role::Button, "Cancel"), Ok(None));
    bench.expect("answered Cancel");
}

/// Its title is only "Manage Accounts", and the rules know the page by the way to it. This looks at the real one.
#[test]
#[ignore = "needs a screen"]
fn a_page_of_the_control_panel_and_a_folder_are_told_apart() {
    system::count_in_pixels();
    let shown = |program: &str, arguments: &[&str], title: &str| {
        let started = std::process::Command::new(program).args(arguments).spawn();
        started.unwrap().wait().unwrap();
        let is_there = || {
            let mut all = system::app_windows().into_iter();
            all.find(|it| system::title(*it).starts_with(title))
        };
        let until = Instant::now() + Duration::from_secs(30);
        let window = loop {
            match is_there() {
                Some(window) => break window,
                None if Instant::now() < until => thread::sleep(Duration::from_millis(100)),
                None => panic!("{title} did not open"),
            }
        };
        let mut windows = Windows::only(system::app_of(window));
        assert_eq!(bring(window, &Signal::default()), Ok(()));
        windows.settle(LONG);
        let look = windows.look(false).unwrap();
        // SAFETY: only asks this window to close.
        unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
        look
    };
    let search = |look: &Look| {
        let mut fields = look.controls.iter().filter(|it| it.role == Role::TextField);
        fields.any(|it| it.name.contains("Search"))
    };
    let page = ["/name", "Microsoft.UserAccounts", "/page", "pageAdminTasks"];
    let look = shown("control.exe", &page, "Manage Accounts");
    let title = look.window.as_ref().unwrap().title.clone();
    assert_eq!(title, "User Accounts > User Accounts > Manage Accounts");
    assert!(search(&look), "{:?}", look.controls);
    let look = shown("explorer.exe", &["C:\\Windows\\Web"], "Web");
    let title = look.window.as_ref().unwrap().title.clone();
    assert!(title.starts_with("Web"), "{title}");
    assert!(search(&look), "{:?}", look.controls);
}

/// Such as the one to choose a file. It has no address of its own, and without one the rules let nothing happen in it.
#[test]
#[ignore = "needs a screen"]
fn a_question_of_a_browser_has_the_address_of_the_page_behind_it() {
    let mut bench = Bench::with("page");
    bench.windows = Windows::only_browser(bench.app.id());
    let page = Some(Ok(page::ADDRESS.to_string()));
    let look = bench.look();
    assert_eq!(look.window.as_ref().unwrap().address, page);
    let ask = Action::Press(id(&look, Role::Button, "Ask"));
    assert_eq!(bench.run(&look, ask), Ok(None));
    bench.expect("pressed Ask");
    bench.windows.settle(LONG);
    let look = bench.look();
    let window = look.window.as_ref().unwrap();
    assert!(window.dialog, "{window:?}");
    assert_eq!(window.address, page);
    // The same wherever the rules get it from.
    let cancel = Action::Press(id(&look, Role::Button, "Cancel"));
    let wait = Action::WaitFor("undone".into(), Duration::ZERO);
    for action in [&cancel, &wait, &Action::FocusWindow(window.id)] {
        let target = bench.windows.find(action, &look).unwrap();
        assert_eq!(target.window.unwrap().address, page, "{action:?}");
    }
    assert_eq!(bench.run(&look, cancel), Ok(None));
    bench.expect("answered Cancel");
}

#[test]
#[ignore = "needs a screen"]
fn an_app_that_hangs_does_not_hang_openctrl() {
    let mut bench = Bench::new();
    let look = bench.look();
    let hang = Action::Press(id(&look, Role::Button, "Hang"));
    let start = Instant::now();
    assert_eq!(bench.run(&look, hang.clone()), Ok(None));
    println!("pressed after {:?}", start.elapsed());
    bench.expect("pressed Hang");
    assert_eq!(bench.windows.settle(LONG), Settled::Quiet);
    println!("it answers again after {:?}", start.elapsed());

    // While it hangs, a look comes back at once.
    let pid = bench.app.id();
    let looking = thread::spawn(move || {
        let mut windows = Windows::only(pid);
        thread::sleep(Duration::from_millis(300));
        let start = Instant::now();
        let look = windows.look(true);
        (look.map(|it| it.cut), start.elapsed())
    });
    assert_eq!(bench.run(&look, hang), Ok(None));
    let (look, took) = looking.join().unwrap();
    println!("a look at an app that hangs: {look:?} after {took:?}");
    assert!(took < Duration::from_secs(4));
}

#[test]
#[ignore = "needs a screen"]
fn an_item_is_chosen_from_a_menu_that_opened() {
    let mut bench = Bench::new();
    let look = bench.look();
    let status = id(&look, Role::Text, "Waiting");
    assert_eq!(bench.run(&look, Action::RightClick(status)), Ok(None));
    bench.windows.settle(LONG);
    assert_eq!(bench.press(Role::MenuItem, "Forget it"), Ok(None));
    bench.expect("chosen Forget it");

    assert_eq!(bench.press(Role::PopUpButton, "Color"), Ok(None));
    bench.windows.settle(LONG);
    let look = bench.look();
    let blue = look.controls.iter().find(|it| it.name == "Blue");
    let blue = blue
        .unwrap_or_else(|| panic!("no Blue in {:#?}", look.controls))
        .id;
    assert_eq!(bench.run(&look, Action::Press(blue)), Ok(None));
    bench.windows.settle(LONG);
    let look = bench.look();
    assert_eq!(
        control(&look, Role::PopUpButton, "Color").value.as_deref(),
        Some("Blue")
    );
}

/// Windows says that the taskbar and the windows of all other apps are in a box whose list is open. If they were judged with its
/// entries, a click would fail whenever the clock in the taskbar goes on.
#[test]
#[ignore = "needs a screen"]
fn a_list_that_opened_holds_nothing_of_other_windows() {
    let mut bench = Bench::new();
    let without_its_list = |mut texts: Vec<String>| {
        texts.retain(|it| !["Red", "Green", "Blue"].contains(&it.as_str()));
        texts
    };
    let names = |look: &Look| look.controls.iter().map(|it| it.name.clone()).collect();
    let look = bench.look();
    let color = Action::Press(id(&look, Role::PopUpButton, "Color"));
    let (seen, judged) = (names(&look), bench.windows.find(&color, &look).unwrap());
    assert_eq!(bench.run(&look, color), Ok(None));
    bench.windows.settle(LONG);

    let look = bench.look();
    let blue = Action::Press(id(&look, Role::Row, "Blue"));
    let now = bench.windows.find(&blue, &look).unwrap();
    assert_eq!(without_its_list(names(&look)), without_its_list(seen));
    assert_eq!(
        without_its_list(now.around),
        without_its_list(judged.around)
    );
}

#[test]
#[ignore = "needs a screen"]
fn a_list_scrolls_and_the_mouse_goes_where_it_should() {
    let mut bench = Bench::new();
    let look = bench.look();
    // Otherwise an AI takes the lines that it sees for all of them.
    let list = |look: &Look| {
        let mut lists = look.controls.iter().filter(|it| it.role == Role::List);
        let list = lists.next().unwrap_or_else(|| panic!("{look:#?}"));
        (list.beyond.above, list.beyond.below)
    };
    assert_eq!(list(&look), (false, true));
    let down = Action::Scroll {
        control: Some(id(&look, Role::Row, "Line 3")),
        direction: Direction::Down,
        pages: 1.0,
    };
    assert_eq!(bench.run(&look, down), Ok(None));
    assert_eq!(bench.windows.settle(LONG), Settled::Quiet);
    let look = bench.windows.look(true).unwrap();
    assert!(
        !look.controls.iter().any(|it| it.name == "Line 3"),
        "{:#?}",
        look.controls
    );
    assert!(look.controls.iter().any(|it| it.role == Role::Row));
    assert!(list(&look).0);

    let send = control(&look, Role::Button, "Send").place;
    let (x, y) = (send.x + send.width / 2.0, send.y + send.height / 2.0);
    let how = Click::Once;
    assert_eq!(bench.run(&look, Action::ClickAt { x, y, how }), Ok(None));
    bench.expect("pressed Send");
    let (x, y) = (-5000.0, 1.0);
    let outside = Action::ClickAt { x, y, how };
    assert!(bench.windows.find(&outside, &look).is_err());

    let (from, to) = (
        id(&look, Role::Text, "Waiting"),
        id(&look, Role::Text, "Here"),
    );
    assert_eq!(bench.run(&look, Action::Drag { from, to }), Ok(None));
    bench.expect("down window");
    bench.expect("up window");
    let ask = id(&look, Role::Button, "Ask");
    assert_eq!(bench.run(&look, Action::Hover(ask)), Ok(None));
    thread::sleep(A_WHILE);
    let (x, y) = pointer().unwrap();
    let at = system::scale(bench.handle).point((x, y));
    let place = control(&look, Role::Button, "Ask").place;
    assert!(
        (place.x..place.x + place.width).contains(&at.0),
        "{at:?} is not in {place:?}"
    );
    assert!(
        (place.y..place.y + place.height).contains(&at.1),
        "{at:?} is not in {place:?}"
    );
}

#[test]
#[ignore = "needs a screen"]
fn a_clock_in_the_window_does_not_keep_openctrl_waiting() {
    let mut bench = Bench::with("ticking");
    bench.look();
    thread::sleep(A_WHILE);
    assert_eq!(bench.press(Role::Button, "Later"), Ok(None));
    let start = Instant::now();
    assert_eq!(bench.windows.settle(LONG), Settled::Quiet);
    println!("quiet after {:?}", start.elapsed());
}

#[test]
#[ignore = "needs a screen"]
fn a_picture_shows_this_window_and_its_words_can_be_read() {
    let mut bench = Bench::new();
    let start = Instant::now();
    let look = bench.windows.look(true).unwrap();
    println!("a look with a picture took {:?}", start.elapsed());
    let place = look.window.as_ref().unwrap().place;
    let picture = look.picture.as_ref().expect("no picture");
    assert_eq!(picture.place, place);
    let pixels = Pixels::from_png(&picture.png).unwrap();
    let shape = pixels.width as f32 / pixels.height as f32;
    assert!((shape - place.width / place.height).abs() < 0.02);
    let colors: HashSet<_> = pixels.bytes.chunks(4).collect();
    println!("{} bytes, {} colors", picture.png.len(), colors.len());
    assert!(colors.len() > 5, "the picture is empty");

    let start = Instant::now();
    let lines = match text::lines(picture) {
        Ok(lines) => lines,
        // Not every Windows has a language for it installed, and then it has to say so.
        Err(trouble) => return println!("no text recognition here: {trouble:?}"),
    };
    println!("{} lines of text in {:?}", lines.len(), start.elapsed());
    // Windows does not find every single word, so nothing that has to be hidden may depend on this alone.
    let words: Vec<_> = lines.iter().flatten().collect();
    let buttons = ["Send", "Ask", "Hang", "Later", "Remove", "Steal"];
    let mut found = 0;
    for button in &look.controls {
        let name = button.name.split(' ').next().unwrap_or_default();
        if button.role != Role::Button || !buttons.contains(&name) {
            continue;
        }
        let Some(word) = words.iter().find(|it| it.text == name) else {
            println!("Windows did not read {name}");
            continue;
        };
        found += 1;
        let (at, place) = (word.place, button.place);
        let (x, y) = (at.x + at.width / 2.0, at.y + at.height / 2.0);
        assert!(
            (place.x..place.x + place.width).contains(&x)
                && (place.y..place.y + place.height).contains(&y),
            "{at:?} is not in {place:?}"
        );
    }
    assert!(found >= 4, "{words:?}");
}

#[test]
#[ignore = "needs a screen"]
fn a_window_goes_where_it_is_put() {
    let mut bench = Bench::new();
    let look = bench.look();
    let window = look.window.as_ref().unwrap().id;
    let (_, free) = system::areas(system::display(bench.handle)).unwrap();
    for position in [
        Position::Left,
        Position::Right,
        Position::Full,
        Position::Left,
        Position::RightOf(window),
    ] {
        assert_eq!(
            bench.run(&look, Action::Arrange(window, position)),
            Ok(None),
            "{position:?}"
        );
        let seen = system::seen(bench.handle).unwrap();
        println!("{position:?}: {seen:?} of {free:?}");
        let half = free.width() / 2;
        let near = |a: i32, b: i32| a.abs_diff(b) <= 8;
        let (left, right) = match position {
            Position::Left => (free.left, free.left + half),
            Position::Right | Position::RightOf(_) => (free.left + half, free.right),
            _ => (free.left, free.right),
        };
        assert!(
            near(seen.left, left) && near(seen.right, right),
            "{position:?}: {seen:?}"
        );
        assert!(
            near(seen.top, free.top) && near(seen.bottom, free.bottom),
            "{position:?}: {seen:?}"
        );
    }
    let gone = Action::Arrange(window, Position::RightOf(WindowId(4711)));
    assert_eq!(bench.run(&look, gone), Err(Trouble::Gone));
    let small = Action::Arrange(window, Position::Minimized);
    assert_eq!(bench.run(&look, small), Ok(None));
    assert!(system::is_minimized(bench.handle));
    assert_eq!(bench.run(&look, Action::FocusWindow(window)), Ok(None));
    assert!(!system::is_minimized(bench.handle));
    assert_eq!(system::front_window(), Some(bench.handle));
}

/// The machine that tests this has one display, and this window is no browser.
#[test]
#[ignore = "needs a screen"]
fn a_place_that_does_not_exist_is_told_and_no_key_goes_out() {
    let mut bench = Bench::new();
    // Only the list tells of keys, and this one shows that it does. A key goes to a list only if everybody knows what is selected.
    let look = bench.look();
    let line = id(&look, Role::Row, "Line 2");
    assert_eq!(bench.run(&look, Action::Press(line)), Ok(None));
    let look = bench.look();
    let down = Action::Key(id(&look, Role::Row, "Line 2"), keys("down", false));
    assert_eq!(bench.run(&look, down), Ok(None));
    bench.expect("key Lines");
    let look = bench.look();
    let window = look.window.as_ref().unwrap().id;
    let mut put = |position| bench.run(&look, Action::Arrange(window, position));
    assert_eq!(put(Position::NoFullScreen), Ok(None));
    let done = put(Position::FullScreen);
    assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
    // SAFETY: only reads a setting.
    if unsafe { GetSystemMetrics(SM_CMONITORS) } == 1 {
        assert_eq!(put(Position::NextDisplay), Err(no_other_display()));
    }
    let lines = bench.rest();
    assert!(!lines.iter().any(|it| it.starts_with("key")), "{lines:?}");
}

#[test]
#[ignore = "needs a screen"]
fn words_that_appear_later_are_waited_for_and_an_app_is_closed() {
    let mut bench = Bench::new();
    assert_eq!(bench.press(Role::Button, "Later"), Ok(None));
    let look = bench.look();
    assert_eq!(
        bench.run(&look, Action::WaitFor("ready".into(), LONG)),
        Ok(None)
    );
    let start = Instant::now();
    let never = Action::WaitFor("never there".into(), Duration::from_millis(500));
    assert!(matches!(bench.run(&look, never), Err(Trouble::Failed(_))));
    assert!(start.elapsed() < LONG);
    let close = Action::CloseApp(look.front.name.clone());
    assert_eq!(bench.run(&look, close), Ok(None));
    assert!(bench.app.wait().unwrap().success());
}

/// After five seconds, Windows shows a picture of its own in the place of such a window.
#[test]
#[ignore = "needs a screen"]
fn an_app_that_hangs_is_ended_without_asking_it() {
    let mut bench = Bench::with("hangs");
    let look = bench.look();
    let name = look.front.name.clone();
    let _ = bench.press(Role::Button, "Hang"); // nobody answers
    thread::sleep(Duration::from_secs(7));
    let closed = bench.run(&look, Action::CloseApp(name.clone()));
    let Err(Trouble::Failed(why)) = closed else {
        panic!("{closed:?}")
    };
    let words = format!("say \u{201c}force quit {name}\u{201d}");
    assert!(why.contains(&words), "{why}");
    assert!(bench.app.try_wait().unwrap().is_none());
    assert_eq!(bench.run(&look, Action::EndApp(name)), Ok(None));
    assert!(!bench.app.wait().unwrap().success());
}

#[test]
#[ignore = "needs a screen"]
fn a_program_with_a_window_is_known_by_its_process() {
    let mut bench = Bench::new();
    let look = bench.look();
    assert_eq!(apps::of_process(bench.app.id()), Some(look.front));
    assert!(permissions::can_control(bench.app.id() as i32));
}
