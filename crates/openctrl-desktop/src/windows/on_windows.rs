//! What openctrl says about windows of Windows itself: the names that the safety rules look for, and lists that it did not make.
//!
//! These open the settings, a console and a folder on the screen for a moment, so they run only when asked, like those in
//! `on_screen`. They read these windows. Apart from selecting a file of their own, they send nothing except that they close.

use super::act::bring;
use super::on_screen::approve;
use super::system::{self, FRAME, class, count_in_pixels};
use super::{Windows, window};
use openctrl_core::action::{Action, Keys};
use openctrl_core::screen::{
    Control, Desktop, Field, Look, Role, Signal, Unreadable, Window, WindowId,
};
use std::io::{stderr, stdout};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use std::{env, fs, thread};
use windows::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, HWND, SetHandleInformation,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetWindowTextW, WM_CLOSE};
use windows::core::w;

const PATIENCE: Duration = Duration::from_secs(20);

/// A window that was not there before. It closes again at the end.
struct Opened(HWND, #[expect(dead_code)] Sender<()>);

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: the message carries nothing. A window that is gone only gives an error.
        let _ = unsafe {
            PostMessageW(
                Some(self.0),
                WM_CLOSE,
                Default::default(),
                Default::default(),
            )
        };
        wait_for(|| (!system::is_visible(self.0)).then_some(()));
    }
}

struct Program(Child);

impl Program {
    /// Whoever reads what this test prints waits until nobody can print there any more. So these programs must not be able to.
    fn start(command: &mut Command) -> Program {
        for handle in [stdout().as_raw_handle(), stderr().as_raw_handle()] {
            // SAFETY: the handle belongs to this program and stays open.
            let _ = unsafe {
                SetHandleInformation(HANDLE(handle), HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0))
            };
        }
        let command = command.stdin(Stdio::null()).stdout(Stdio::null());
        Program(command.stderr(Stdio::null()).spawn().unwrap())
    }
}

/// A test that waits for a window of another program must not wait for ever.
fn limit() -> Sender<()> {
    let (end, ended) = channel();
    thread::spawn(move || {
        if ended.recv_timeout(PATIENCE * 5) == Err(RecvTimeoutError::Timeout) {
            eprintln!("this test hangs");
            std::process::abort();
        }
    });
    end
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for<T>(mut found: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + PATIENCE;
    loop {
        let it = found();
        if it.is_some() || Instant::now() > end {
            return it;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Every window of an app, whatever its class is.
const ANY: &str = "";

/// Does this and waits for a window of this kind.
fn open(kind: &str, start: impl FnOnce()) -> Opened {
    let limit = limit();
    count_in_pixels();
    let before = system::windows();
    start();
    let is_wanted = |it: HWND| match kind {
        ANY => system::app_windows().contains(&it),
        _ => class(it) == kind && system::is_visible(it),
    };
    let is_new = |it: &HWND| !before.contains(it) && is_wanted(*it);
    let found = wait_for(|| system::windows().into_iter().find(is_new));
    let opened = Opened(
        found.unwrap_or_else(|| panic!("no window of the kind {kind}")),
        limit,
    );
    assert_eq!(bring(opened.0, &Signal::default()), Ok(()));
    opened
}

fn explorer(what: &str) {
    // It hands this over to the one that already runs, and says nothing useful at the end.
    let mut started = Program::start(Command::new("explorer.exe").arg(what));
    wait_for(|| started.0.try_wait().ok().flatten());
}

fn describe(window: HWND) -> Window {
    window::Windows::default().describe(window, None)
}

fn look_until(windows: &mut Windows, is_ready: impl Fn(&Look) -> bool) -> Look {
    let look = wait_for(|| windows.look(false).ok().filter(&is_ready));
    look.unwrap_or_else(|| panic!("never ready: {:#?}", windows.look(false)))
}

fn title(look: &Look) -> &str {
    look.window.as_ref().map_or("", |it| it.title.as_str())
}

#[test]
#[ignore = "opens the settings of Windows"]
fn the_settings_say_which_page_is_open() {
    let opened = open(FRAME, || explorer("ms-settings:display"));
    // The frame comes first, and the app moves in a little later.
    let frame = system::thread_and_process(opened.0).1;
    let app = wait_for(|| Some(system::app_of(opened.0)).filter(|it| *it != frame));
    let mut windows = Windows::only(app.expect("the frame stays empty"));
    let look = look_until(&mut windows, |it| title(it) != "Settings");
    assert_eq!(title(&look), "Settings > System > Display");
    let id = "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
    assert_eq!(look.front.id, id);
    assert_eq!(look.window.as_ref().unwrap().app.id, id);

    // The same wherever the rules get it from.
    let scale = look.controls.iter().find(|it| it.role == Role::PopUpButton);
    let press = Action::Press(scale.expect("nothing to choose from").id);
    let front = look.window.as_ref().unwrap().id;
    let wait = Action::WaitFor("Scale".into(), Duration::ZERO);
    for action in [press, wait, Action::FocusWindow(front)] {
        let target = windows.find(&action, &look).unwrap();
        let window = target.window.unwrap();
        assert_eq!(window.title, "Settings > System > Display", "{action:?}");
        assert_eq!(window.app.id, id);
    }

    explorer("ms-settings:privacy-webcam");
    let look = look_until(&mut windows, |it| title(it).contains("Camera"));
    assert_eq!(title(&look), "Settings > Privacy & security > Camera");
}

const OWN_CONSOLE: u32 = 0x10;
/// Something that takes a while and asks nobody for anything.
const INSIDE: &str = "title openctrl & ping -n 60 127.0.0.1";

#[test]
#[ignore = "opens a console"]
fn a_program_in_a_console_is_reported_as_the_console() {
    // Not the terminal that Windows would choose. Without anything else to start it shows the command line.
    let opened = open(system::CONSOLE, || {
        let folder = env::var("SystemRoot").unwrap();
        explorer(&format!("{folder}\\System32\\conhost.exe"));
    });
    let window = describe(opened.0);
    println!("{window:?}");
    assert_eq!(window.app.id, "conhost.exe");
    let mut windows = Windows::only(window.app.pid);
    let look = look_until(&mut windows, |it| !it.controls.is_empty());
    println!("{look:?}");
    assert_eq!(look.front.id, "conhost.exe");
    let shell = super::apps::of_process(window.app.pid);
    assert_eq!(shell.map(|it| it.id).as_deref(), Some("conhost.exe"));
}

#[test]
#[ignore = "opens a terminal"]
fn a_program_in_a_terminal_is_reported_as_the_terminal() {
    let mut inside = None;
    let limit = limit();
    count_in_pixels();
    let mut shell = Command::new("cmd.exe");
    shell.args(["/c", INSIDE]).creation_flags(OWN_CONSOLE);
    let before = system::app_windows();
    inside.replace(Program::start(&mut shell));
    let is_new = |it: &HWND| !before.contains(it);
    let found = wait_for(|| system::app_windows().into_iter().find(is_new));
    let opened = Opened(found.expect("no terminal"), limit);
    let window = describe(opened.0);
    println!("{window:?}");
    let known = ["conhost.exe", "microsoft.windowsterminal_8wekyb3d8bbwe!app"];
    assert!(known.contains(&window.app.id.as_str()), "{window:?}");
}

#[test]
#[ignore = "opens the window to run a program"]
fn the_window_to_run_a_program_is_known_without_its_title() {
    let opened = open("#32770", || {
        explorer("shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}");
    });
    // As in another language.
    let other = w!("Ausf\u{fc}hren");
    // SAFETY: the text is a constant.
    unsafe { SetWindowTextW(opened.0, other) }.unwrap();
    assert_eq!(system::title(opened.0), "Ausf\u{fc}hren");
    let window = describe(opened.0);
    assert_eq!(
        (window.title.as_str(), window.app.id.as_str()),
        ("Run", "explorer.exe")
    );
    let mut windows = Windows::only(window.app.pid);
    let look = look_until(&mut windows, |it| it.controls.len() > 3);
    assert_eq!(title(&look), "Run");
    let field = look.controls.iter().find(|it| it.role == Role::TextField);
    let start = Action::Key(
        field.expect("no field").id,
        Keys {
            key: "return".into(),
            ..Keys::default()
        },
    );
    let target = windows.find(&start, &look).unwrap();
    println!("{target:#?}");
    assert_eq!(target.window.unwrap().title, "Run");
    assert_eq!(target.pressed_by_key.unwrap().name, "OK");
    assert!(target.certain && target.complete);
}

/// A folder that is gone at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let folder = env::temp_dir().join(format!("openctrl-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "opens a folder"]
fn a_folder_tells_what_is_in_it_and_what_is_selected() {
    let folder = Folder::new("folder");
    for number in 1..=60 {
        folder.write(&format!("letter-{number:02}.txt"), "a");
    }
    let opened = open("CabinetWClass", || {
        explorer(&folder.0.display().to_string());
    });
    let mut windows = Windows::only(system::app_of(opened.0));
    let start = Instant::now();
    let is_it = |it: &&Control| it.role == Role::Row && it.name.contains("letter-02");
    let look = look_until(&mut windows, |it| it.controls.iter().any(|it| is_it(&it)));
    println!("the first look came after {:?}", start.elapsed());
    let mut times: Vec<Duration> = Vec::new();
    for _ in 0..9 {
        let start = Instant::now();
        windows.look(false).unwrap();
        times.push(start.elapsed());
    }
    times.sort_unstable();
    let (count, middle, most) = (look.controls.len(), times[4], times[8]);
    println!("{count} controls: {middle:?} in the middle, {most:?} at most");

    let row = look.controls.iter().find(is_it).unwrap().id;
    let press = Action::Press(row);
    let target = windows.find(&press, &look).unwrap();
    // The app makes its other rows only when they come into view, so nobody knows everything that is in this folder.
    assert!(!target.complete, "{target:?}");
    let pressed = windows.act(approve(&press, &target), &Signal::default());
    assert_eq!(pressed, Ok(None));
    let bin = Action::Key(
        row,
        Keys {
            key: "delete".into(),
            ..Keys::default()
        },
    );
    let start = Instant::now();
    let target = wait_for(|| {
        let target = windows.find(&bin, &look).ok();
        target.filter(|it| !it.selected.is_empty())
    });
    println!("found in {:?}: {target:?}", start.elapsed());
    let target = target.expect("nothing is selected");
    assert_eq!(target.selected, ["letter-02"]);
    assert_eq!(target.app.id, "explorer.exe");
    // The same for a button that does something with whatever is selected.
    let look = windows.look(false).unwrap();
    let is_bin = |it: &&Control| it.role == Role::Button && it.name == "Delete";
    let bin = look.controls.iter().find(is_bin).expect("no button").id;
    let target = windows.find(&Action::Press(bin), &look).unwrap();
    assert_eq!(target.selected, ["letter-02"], "{target:?}");
}

/// Where Windows notes the files of programs.
const PROGRAMS: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths";
const OUTER: &str = "<!doctype html><html lang=en><title>Order</title><h1>Your order</h1>
<label>Name <input value=Sam></label><button>Send</button>
<iframe title=Payment src=inner.html width=600 height=300></iframe>";
const INNER: &str = "<!doctype html><html lang=en><title>Payment</title><form aria-label=Payment>
<p>Pay 5 euros to Kim</p><label>Note <input value=Lunch></label>
<label>CVV <input value=123></label><label>Password <input type=password value=sesame></label>
<button>Pay now</button></form>";

#[test]
#[ignore = "opens a browser"]
fn a_page_in_a_browser_tells_its_address_its_form_and_the_pages_in_it() {
    let folder = Folder::new("page");
    let page = folder.write("outer.html", OUTER);
    folder.write("inner.html", INNER);
    let key = format!("{PROGRAMS}\\{}", system::chosen_browser().id);
    let known = |hive| system::value(hive, &key, "");
    let browser = [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
        .into_iter()
        .find_map(known);
    let browser = browser.unwrap_or_else(|| panic!("no browser at {key}"));
    let mut child = None;
    let opened = open(ANY, || {
        let mut command = Command::new(&browser);
        command.args(["--no-first-run", "--no-default-browser-check"]);
        command.arg(format!(
            "--user-data-dir={}",
            folder.0.join("profile").display()
        ));
        child = Some(Program::start(command.arg(&page)));
    });
    let mut windows = Windows::only(system::app_of(opened.0));
    let start = Instant::now();
    let look = look_until(&mut windows, |it| {
        it.controls.iter().any(|it| it.name == "Pay now")
    });
    println!("the first look came after {:?}", start.elapsed());
    let is_at = |address: &Option<Result<String, Unreadable>>, end: &str| {
        let address = address.as_ref().and_then(|it| it.as_ref().ok());
        address.is_some_and(|it| it.starts_with("file:///") && it.ends_with(end))
    };
    let shown = look.window.as_ref().unwrap();
    assert!(is_at(&shown.address, "outer.html"), "{shown:?}");
    let named = |name: &str| look.controls.iter().find(|it| it.name == name).unwrap().id;
    let start = Instant::now();
    let pay = windows
        .find(&Action::Press(named("Pay now")), &look)
        .unwrap();
    println!("found in {:?}: {pay:#?}", start.elapsed());
    assert!(is_at(&pay.window.as_ref().unwrap().address, "outer.html"));
    assert_eq!(pay.inner_pages.len(), 1);
    assert!(is_at(&pay.inner_pages.first().cloned(), "inner.html"));
    assert!(pay.certain && pay.complete);
    assert_eq!(pay.language.as_deref(), Some("en"));
    let field = |name: &str, content: &str| Field {
        name: name.into(),
        content: content.into(),
    };
    let fields = [
        field("Note", "Lunch"),
        field("CVV", ""),
        field("Password", ""),
    ];
    assert_eq!(pay.fields, fields);
    let all = pay.around.join("\n");
    assert!(all.contains("Pay 5 euros to Kim"), "{all}");
    assert!(!all.contains("123") && !all.contains("sesame"), "{all}");
    let send = windows.find(&Action::Press(named("Send")), &look).unwrap();
    assert_eq!(send.inner_pages, []);
    let ids: Vec<WindowId> = look.others.iter().map(|it| it.id).collect();
    assert_eq!(ids, []);
}
