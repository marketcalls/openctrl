//! What openctrl says about windows of Windows itself: the names that the safety rules look for, and lists of other programs.
//!
//! These open the settings, a console and a folder on the screen for a moment, so they run only when asked, like those in
//! `on_screen`. They read these windows. Apart from selecting a file of their own, they send nothing except that they close.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test ends when something is missing"
)]

use super::act::bring;
use super::files::{self, Which};
use super::on_screen::approve;
use super::system::{self, FRAME, class, count_in_pixels};
use super::{Windows, apps, names, opens, window};
use openctrl_core::action::{Action, Direction, Keys, Position};
use openctrl_core::folder::Folder as Place;
use openctrl_core::screen::{
    Control, ControlId, Desktop, Field, Look, Role, Signal, Trouble, Unreadable, Window, WindowId,
};
use openctrl_core::{Address, App};
use std::io::{stderr, stdout};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use std::{env, fs, thread};
use windows::Win32::Foundation::{
    HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, HWND, SetHandleInformation,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SW_MINIMIZE, SetWindowTextW, ShowWindow, WM_CLOSE,
};
use windows::core::w;

/// The first start of a browser on a new machine took more than 20 seconds. Only a test that fails waits so long.
const PATIENCE: Duration = Duration::from_secs(60);

/// A window that was not there before. It closes again at the end.
pub(super) struct Opened(pub(super) HWND, #[expect(dead_code)] Sender<()>);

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
        wait_for(|| (!is_shown(self.0)).then_some(()));
    }
}

/// Windows keeps the frame of an app from the store and only hides it, and uses it again the next time.
fn is_shown(window: HWND) -> bool {
    system::is_visible(window) && !system::is_cloaked(window)
}

pub(super) struct Program(Child);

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
        if ended.recv_timeout(PATIENCE * 3) == Err(RecvTimeoutError::Timeout) {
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
    let mut before = system::windows();
    before.retain(|it| is_shown(*it));
    start();
    let is_wanted = |it: HWND| match kind {
        ANY => system::app_windows().contains(&it),
        _ => class(it) == kind && is_shown(it),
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

/// A browser that has just opened still builds up its window, and that moves the page or makes it anew. The task loop waits for
/// it too, and looks again if something has gone.
pub(super) fn look_at_rest(windows: &mut Windows, is_ready: impl Fn(&Look) -> bool) -> Look {
    // Browsers write into the names of their tabs how much memory these use.
    let shown = |look: &Look| -> Vec<_> {
        let steady = look.controls.iter().filter(|it| it.role != Role::Tab);
        steady.map(|it| (it.name.clone(), it.place)).collect()
    };
    let mut last = look_until(windows, &is_ready);
    let rested = wait_for(|| {
        windows.settle(Duration::from_secs(1));
        let now = windows.look(false).ok().filter(&is_ready)?;
        let (before, now) = (shown(&std::mem::replace(&mut last, now)), shown(&last));
        let changed = before.iter().zip(&now).find(|(before, now)| before != now);
        println!(
            "{} controls, then {}, first change {changed:?}",
            before.len(),
            now.len()
        );
        (before == now).then_some(())
    });
    assert!(rested.is_some(), "never at rest: {last:#?}");
    last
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
    // Windows 10 calls the category differently.
    let titles = [
        "Settings > Privacy & security > Camera",
        "Settings > Privacy > Camera",
    ];
    assert!(titles.contains(&title(&look)), "{}", title(&look));
}

/// Windows puts such an app to sleep when it is closed. It keeps the frame for a while and only hides it.
#[test]
#[ignore = "opens the settings of Windows"]
fn an_app_from_the_store_counts_as_closed_as_soon_as_nobody_sees_it() {
    let opened = open(FRAME, || explorer("ms-settings:display"));
    let frame = system::thread_and_process(opened.0).1;
    let app = wait_for(|| Some(system::app_of(opened.0)).filter(|it| *it != frame));
    let mut windows = Windows::only(app.expect("the frame stays empty"));
    let look = look_until(&mut windows, |it| !it.controls.is_empty());
    let close = Action::CloseApp("Settings".into());
    let target = windows.find(&close, &look).unwrap();
    let start = Instant::now();
    let closed = windows.act(approve(&close, &target), &Signal::default());
    println!("{closed:?} after {:?}", start.elapsed());
    assert_eq!(closed, Ok(None));
    assert!(start.elapsed() < Duration::from_secs(2));
    // It is not on another desktop, so it does not run any more.
    assert!(!system::is_elsewhere(opened.0));
    assert!(!system::app_windows_anywhere().contains(&opened.0));
}

/// The desktop is a window in front like any other, but nobody means it.
#[test]
#[ignore = "shows the desktop"]
fn the_desktop_itself_is_not_minimized() {
    let limit = limit();
    count_in_pixels();
    let mut desktop = system::windows().into_iter();
    let desktop = desktop.find(|it| class(*it) == "Progman");
    let desktop = desktop.expect("no desktop");
    let mut windows = Windows::only(system::app_of(desktop));
    // Another window of it can come to the front instead.
    let _ = bring(desktop, &Signal::default());
    let front = system::front_window().map(class).unwrap_or_default();
    assert!(names::is_part_of_system(&front), "{front}");
    let look = look_until(&mut windows, |it| it.window.is_some());
    let window = look.window.as_ref().unwrap().id;
    for position in [Position::Minimized, Position::Left, Position::Full] {
        let found = windows.find(&Action::Arrange(window, position), &look);
        let nobody = Trouble::Failed("No app is in front.".into());
        assert_eq!(found, Err(nobody), "{position:?}");
    }
    drop(limit);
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
pub(super) struct Folder(PathBuf);

impl Folder {
    pub(super) fn new(name: &str) -> Folder {
        let folder = env::temp_dir().join(format!("openctrl-{name}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    pub(super) fn write(&self, name: &str, text: &str) -> PathBuf {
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
    let button = button_for_files(&look, "Delete");
    let target = windows.find(&Action::Press(button), &look).unwrap();
    assert_eq!(target.selected, ["letter-02"], "{target:?}");
}

/// Windows hides the endings of files, so on the screen a program is called like a document. None of these is opened.
const FILES: [(&str, &str, Option<bool>); 9] = [
    ("letter.txt", "letter", Some(false)),
    ("photo.jpg", "photo", Some(false)),
    ("setup.exe", "setup", Some(true)),
    ("invoice.js", "invoice", Some(true)),
    ("change.reg", "change", Some(true)),
    ("start.lnk", "start", Some(true)),
    ("mystery", "mystery", None),
    // On the screen both have the same name.
    ("same.txt", "same", Some(true)),
    ("same.exe", "same", Some(true)),
];

fn row(look: &Look, name: &str) -> ControlId {
    let is_it = |it: &&Control| it.role == Role::Row && it.name.contains(name);
    let row = look.controls.iter().find(is_it);
    row.unwrap_or_else(|| panic!("no {name} in {look:#?}")).id
}

/// Above the files, an older system shows only "Properties" as long as nobody opens the rest.
fn button_for_files(look: &Look, name: &str) -> ControlId {
    let called = |name: &str| {
        let is_it = |it: &&Control| it.role == Role::Button && it.name == name;
        look.controls.iter().find(is_it)
    };
    let button = called(name).or_else(|| called("Properties"));
    button.expect("no button").id
}

fn key(key: &str, main: bool) -> Keys {
    Keys {
        key: key.into(),
        main,
        ..Keys::default()
    }
}

#[test]
#[ignore = "opens a folder"]
fn a_program_in_a_folder_is_known_although_windows_hides_its_ending() {
    let folder = Folder::new("programs");
    for (name, _, _) in FILES {
        folder.write(name, "not a program");
    }
    fs::create_dir(folder.0.join("inside")).unwrap();
    let opened = open("CabinetWClass", || {
        explorer(&folder.0.display().to_string());
    });
    let mut windows = Windows::only(system::app_of(opened.0));
    let is_there = |it: &Look| {
        let rows = it.controls.iter().filter(|it| it.role == Role::Row);
        rows.filter(|it| FILES.iter().any(|file| it.name.contains(file.1)))
            .count()
            == FILES.len()
    };
    let look = look_until(&mut windows, is_there);
    let runs = |windows: &mut Windows, action: &Action, look: &Look| {
        let start = Instant::now();
        let target = windows.find(action, look).unwrap();
        println!(
            "{action:?} runs {:?} after {:?}",
            target.runs,
            start.elapsed()
        );
        (target.runs, target.selected)
    };
    let mut wrong = Vec::new();
    for (_, name, wanted) in FILES.into_iter().chain([("", "inside", Some(false))]) {
        let open = Action::DoubleClick(row(&look, name));
        let (told, _) = runs(&mut windows, &open, &look);
        if told != wanted {
            wrong.push(format!("double click on {name}: {told:?}"));
        }
    }
    // The list on the left holds folders.
    let place = look.controls.iter().find(|it| {
        it.role == Role::Row && ["Desktop", "Downloads", "This PC"].contains(&it.name.as_str())
    });
    let open = Action::DoubleClick(place.expect("no list on the left").id);
    if runs(&mut windows, &open, &look).0 != Some(false) {
        wrong.push(format!("double click on {:?}", place.unwrap().name));
    }

    for (name, wanted) in [("letter", Some(false)), ("setup", Some(true))] {
        let select = Action::Press(row(&look, name));
        let target = windows.find(&select, &look).unwrap();
        let done = windows.act(approve(&select, &target), &Signal::default());
        assert_eq!(done, Ok(None));
        // The key is meant for another row, but it opens what is selected.
        let open = Action::Key(row(&look, "photo"), key("return", false));
        let is_selected = wait_for(|| {
            let target = windows.find(&open, &look).ok()?;
            (target.selected == [name]).then_some(())
        });
        assert!(is_selected.is_some(), "{name} is not selected");
        let now = windows.look(false).unwrap();
        let button = button_for_files(&now, "Copy");
        for (what, action) in [
            ("return", open),
            (
                "a shortcut",
                Action::Key(row(&now, "photo"), key("o", true)),
            ),
            ("a button", Action::Press(button)),
        ] {
            let told = runs(&mut windows, &action, &now);
            if told != (wanted, vec![name.to_string()]) {
                wrong.push(format!("{what} with {name} selected: {told:?}"));
            }
        }
        let menu = Action::RightClick(row(&now, name));
        let target = windows.find(&menu, &now).unwrap();
        let done = windows.act(approve(&menu, &target), &Signal::default());
        assert_eq!(done, Ok(None));
        let is_open =
            |it: &&Control| it.role == Role::MenuItem && it.name.split('\t').next() == Some("Open");
        let with_menu = look_until(&mut windows, |it| it.controls.iter().any(|it| is_open(&it)));
        let item = with_menu.controls.iter().find(is_open).unwrap().id;
        let told = runs(&mut windows, &Action::Press(item), &with_menu);
        if told.0 != wanted {
            wrong.push(format!("the menu for {name}: {told:?}"));
        }
        super::stop::tests::press_escape_as_a_person();
        look_until(&mut windows, |it| {
            !it.controls.iter().any(|it| is_open(&it))
        });
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
#[ignore = "opens a folder"]
fn a_second_file_is_selected_together_with_the_first() {
    let folder = Folder::new("several");
    let names = ["letter", "photo", "report"];
    for name in names {
        folder.write(&format!("{name}.txt"), "words");
    }
    let opened = open("CabinetWClass", || {
        explorer(&folder.0.display().to_string());
    });
    let mut windows = Windows::only(system::app_of(opened.0));
    let has = |it: &Look, name: &str| {
        let mut rows = it.controls.iter().filter(|it| it.role == Role::Row);
        rows.any(|it| it.name.contains(name))
    };
    let look = look_until(&mut windows, |it| names.iter().all(|name| has(it, name)));
    let run = |windows: &mut Windows, action: Action| {
        let target = windows.find(&action, &look).unwrap();
        windows.act(approve(&action, &target), &Signal::default())
    };
    assert_eq!(
        run(&mut windows, Action::Press(row(&look, "letter"))),
        Ok(None)
    );
    // The second time it stays selected.
    for _ in 0..2 {
        assert_eq!(
            run(&mut windows, Action::Also(row(&look, "report"))),
            Ok(None)
        );
    }
    let bin = Action::Key(row(&look, "report"), key("delete", false));
    let selected = wait_for(|| {
        let target = windows.find(&bin, &look).ok()?;
        (target.selected.len() == 2).then_some(target.selected)
    });
    let selected = selected.expect("not two of them are selected");
    assert!(
        selected[0].contains("letter") && selected[1].contains("report"),
        "{selected:?}"
    );
}

#[test]
#[ignore = "puts a file on the desktop"]
fn a_program_on_the_desktop_is_known_too() {
    let desktop = PathBuf::from(env::var("USERPROFILE").unwrap()).join("Desktop");
    let name = format!("openctrl-{}", std::process::id());
    let file = desktop.join(format!("{name}.exe"));
    fs::write(&file, "not a program").unwrap();
    let window = system::windows()
        .into_iter()
        .find(|it| class(*it) == "Progman");
    let which = Which::Called(name);
    // The desktop shows a new file only after a moment.
    let told = wait_for(|| {
        let start = Instant::now();
        let told = files::runs_something(window?, which.clone());
        println!("{told:?} after {:?}", start.elapsed());
        told
    });
    fs::remove_file(&file).unwrap();
    assert_eq!(told, Some(true));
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

/// Opens a browser of its own, one that nobody has asked anything before.
pub(super) fn browse(folder: &Folder, page: &Path) -> (Opened, Program) {
    let key = format!("{PROGRAMS}\\{}", opens::chosen_browser().id);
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
        child = Some(Program::start(command.arg(page)));
    });
    (opened, child.unwrap())
}

/// The first look counts. The rules leave out a window whose page nobody can tell. A browser that has never run on this computer
/// can be busy for longer than a look may take, so there are three of them.
#[test]
#[ignore = "opens a browser"]
fn a_browser_behind_another_window_tells_its_address_the_first_time() {
    let mut names = ["asleep", "asleep-too", "asleep-as-well"].into_iter();
    assert!(names.any(tells_its_address_the_first_time));
}

fn tells_its_address_the_first_time(name: &str) -> bool {
    let folder = Folder::new(name);
    let page = folder.write("outer.html", OUTER);
    folder.write("inner.html", INNER);
    let (_browser, _program) = browse(&folder, &page);
    let front = open("CabinetWClass", || {
        explorer(&folder.0.display().to_string());
    });
    // The folder can take seconds to open while a browser starts. This one sees only the folder, so nobody asks the browser yet.
    let mut only_folder = Windows::only(system::app_of(front.0));
    let look = look_until(&mut only_folder, |it| !it.controls.is_empty());
    assert!(look.others.iter().all(|it| it.address.is_none()));
    // Not limited to one process, because these are two.
    let mut windows = Windows::new(Path::new(""));
    let start = Instant::now();
    let look = windows.look(false).unwrap();
    println!("the look took {:?}", start.elapsed());
    let front = windows.look_at_front(false).unwrap();
    assert!(front.others.is_empty(), "nobody asked for them");
    let addresses = look.others.iter().filter_map(|it| it.address.clone()?.ok());
    let addresses: Vec<String> = addresses.collect();
    let is_there = addresses.iter().any(|it| it.ends_with("outer.html"));
    if !is_there {
        println!("{:#?}", look.others);
    }
    is_there
}

/// Something that takes long goes on behind the window in which the person works.
#[test]
#[ignore = "opens a browser"]
fn a_page_behind_a_folder_tells_when_it_has_finished() {
    let folder = Folder::new("export");
    let page = folder.write(
        "export.html",
        "<!doctype html><html lang=en><title>Export</title><h1 id=now>Exporting</h1><button>Cancel</button>
        <script>setTimeout(() => now.textContent = 'Finished', 20000)</script>",
    );
    let (opened, _browser) = browse(&folder, &page);
    let mut windows = Windows::only(system::app_of(opened.0));
    let look = look_at_rest(&mut windows, |it| {
        it.controls.iter().any(|it| it.name == "Exporting")
    });
    let window = look.window.unwrap().id;
    let _front = open("CabinetWClass", || {
        explorer(&folder.0.display().to_string());
    });
    let has = |texts: &[String], words: &str| texts.iter().any(|it| it.contains(words));
    let first = windows.texts_in(window).unwrap();
    assert!(
        has(&first, "Exporting") && !has(&first, "Finished"),
        "{first:?}"
    );
    let start = Instant::now();
    let last = wait_for(|| {
        thread::sleep(Duration::from_millis(500));
        windows
            .texts_in(window)
            .ok()
            .filter(|it| has(it, "Finished"))
    });
    println!("finished after {:?}", start.elapsed());
    assert!(!has(&last.expect("it never finished"), "Exporting"));
    drop(opened);
    // Until it has gone, the browser may just not answer.
    let mut is_gone = || windows.texts_in(window) == Err(Trouble::Gone);
    assert!(wait_for(|| is_gone().then_some(())).is_some());
}

/// The heading shows what the page itself knows. Such a field is a part of the page that can be written in.
const CHAT: &str = "<!doctype html><html lang=en><title>Chat</title><h1 id=heard>Nothing</h1>
<div id=message contenteditable role=textbox aria-label=Message>I will come at five</div>
<script>message.oninput = () =>
    heard.textContent = 'Heard ' + message.innerText.trim().replace(/\\n+/g, ' / ')</script>";

#[test]
#[ignore = "opens a browser"]
fn a_page_hears_of_a_message_that_was_changed() {
    let folder = Folder::new("chat");
    let page = folder.write("chat.html", CHAT);
    let (opened, _browser) = browse(&folder, &page);
    let mut windows = Windows::only(system::app_of(opened.0));
    let is_message = |it: &&Control| it.name == "Message" && it.value.is_some();
    let look = look_at_rest(&mut windows, |it| {
        it.controls.iter().any(|it| is_message(&it))
    });
    let message = look.controls.iter().find(is_message).unwrap();
    assert_eq!(message.role, Role::TextArea);
    // Two lines cannot be typed, because Return could send the first one.
    for wanted in ["I will come at six", "Hi Sam\nI will come at seven", ""] {
        let change = Action::SetValue(message.id, wanted.into());
        let target = windows.find(&change, &look).unwrap();
        let start = Instant::now();
        let changed = windows.act(approve(&change, &target), &Signal::default());
        println!("{changed:?} after {:?}", start.elapsed());
        assert_eq!(changed, Ok(None));
        let heard = format!("Heard {}", wanted.replace('\n', " / "));
        look_until(&mut windows, |it| {
            let mut headings = it.controls.iter().filter(|it| it.role == Role::Heading);
            headings.any(|it| it.name.trim() == heard.trim())
        });
    }
}

#[test]
#[ignore = "opens a browser"]
fn a_page_hears_of_words_that_were_changed() {
    let folder = Folder::new("words");
    let page = folder.write("words.html", CHAT);
    let (opened, _browser) = browse(&folder, &page);
    let mut windows = Windows::only(system::app_of(opened.0));
    let is_message = |it: &&Control| it.name == "Message" && it.value.is_some();
    let look = look_at_rest(&mut windows, |it| {
        it.controls.iter().any(|it| is_message(&it))
    });
    let message = look.controls.iter().find(is_message).unwrap();
    for (old, new, wanted) in [
        ("five", "six", "I will come at six"),
        ("will ", "", "I come at six"),
    ] {
        let change = Action::Replace {
            control: message.id,
            old: old.into(),
            new: new.into(),
        };
        let target = windows.find(&change, &look).unwrap();
        let changed = windows.act(approve(&change, &target), &Signal::default());
        // Nobody was in the field before, so the caret is at its end.
        assert_eq!(changed, Ok(Some(String::new())), "{old}");
        let heard = format!("Heard {wanted}");
        look_until(&mut windows, |it| {
            let mut headings = it.controls.iter().filter(|it| it.role == Role::Heading);
            headings.any(|it| it.name.trim() == heard)
        });
    }
}

#[test]
#[ignore = "opens a browser"]
fn no_line_of_a_page_gets_lost_while_scrolling() {
    scroll_a_page("scroll", "");
}

/// Many pages move by themselves, a moment after the wheel.
#[test]
#[ignore = "opens a browser"]
fn a_page_that_scrolls_a_moment_later_is_waited_for() {
    let later = "<script>addEventListener('wheel', it => { it.preventDefault();
        setTimeout(() => scrollBy(0, it.deltaY), 250) }, {passive: false})</script>";
    scroll_a_page("later", later);
}

fn scroll_a_page(name: &str, script: &str) {
    let folder = Folder::new(name);
    let lines: String = (100..400).map(|it| format!("<p>Line {it}</p>")).collect();
    let page = folder.write(
        "lines.html",
        &format!("<!doctype html><title>Lines</title>{script}{lines}"),
    );
    let (opened, _browser) = browse(&folder, &page);
    let mut windows = Windows::only(system::app_of(opened.0));
    // Those that a person can see.
    let shown = |look: &Look| -> Vec<u32> {
        let names = look.controls.iter().map(|it| it.name.as_str());
        let lines = names.filter_map(|it| it.strip_prefix("Line ")?.parse().ok());
        lines.collect()
    };
    let before = look_at_rest(&mut windows, |it| shown(it).len() > 3);
    let goes_on = |look: &Look| {
        let page = look.controls.iter().find(|it| it.beyond.is_any());
        page.map(|it| (it.beyond.above, it.beyond.below))
    };
    assert_eq!(goes_on(&before), Some((false, true)));
    // As "scroll down" does it.
    let down = Action::Scroll {
        control: None,
        direction: Direction::Down,
        pages: 0.8,
    };
    let target = windows.find(&down, &before).unwrap();
    let done = windows.act(approve(&down, &target), &Signal::default());
    assert_eq!(done, Ok(None));
    windows.settle(Duration::from_secs(2));
    let after = windows.look(false).unwrap();
    assert_eq!(goes_on(&after), Some((true, true)));
    let (before, after) = (shown(&before), shown(&after));
    println!("from {before:?} to {after:?}");
    assert!(
        after.iter().min() > before.iter().min(),
        "it did not scroll"
    );
    assert!(after.iter().min() < before.iter().max(), "lines are lost");
}

#[test]
#[ignore = "opens a browser"]
fn a_page_in_a_browser_tells_its_address_its_form_and_the_pages_in_it() {
    let folder = Folder::new("page");
    let page = folder.write("outer.html", OUTER);
    folder.write("inner.html", INNER);
    let (opened, _browser) = browse(&folder, &page);
    let mut windows = Windows::only(system::app_of(opened.0));
    let start = Instant::now();
    let look = look_at_rest(&mut windows, |it| {
        it.controls.iter().any(|it| it.name == "Pay now")
    });
    println!("the page was at rest after {:?}", start.elapsed());
    let is_at = |address: &Option<Result<String, Unreadable>>, end: &str| {
        let address = address.as_ref().and_then(|it| it.as_ref().ok());
        address.is_some_and(|it| it.starts_with("file:///") && it.ends_with(end))
    };
    let shown = look.window.as_ref().unwrap();
    assert!(is_at(&shown.address, "outer.html"), "{shown:?}");
    let named = |name: &str| look.controls.iter().find(|it| it.name == name).unwrap().id;
    let start = Instant::now();
    // A computer that is busy for a moment does not get it all read in time.
    let press = Action::Press(named("Pay now"));
    let pay = wait_for(|| windows.find(&press, &look).ok().filter(|it| it.complete)).unwrap();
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
    // What is dropped on the inner page reaches it too.
    let (from, to) = (named("Send"), named("Pay now"));
    let drag = windows.find(&Action::Drag { from, to }, &look).unwrap();
    assert!(is_at(&drag.window.as_ref().unwrap().address, "outer.html"));
    assert!(is_at(&drag.inner_pages.first().cloned(), "inner.html"));
    let ids: Vec<WindowId> = look.others.iter().map(|it| it.id).collect();
    assert_eq!(ids, []);
}

/// The Start menu of a Windows in English.
fn listed(name: &str) -> App {
    let apps = apps::installed();
    let app = apps.iter().find(|it| it.name == name);
    app.unwrap_or_else(|| panic!("no {name} in {apps:#?}"))
        .clone()
}

/// Opens it as the bar does, and waits until the person is told that it is open.
fn open_for_the_person(open: impl FnOnce(Box<dyn FnOnce(apps::Outcome) + Send>)) {
    let (send, outcome) = channel();
    open(Box::new(move |it| drop(send.send(it))));
    assert_eq!(outcome.recv_timeout(PATIENCE * 2), Ok(Ok(())));
}

#[test]
#[ignore = "opens a folder"]
fn an_app_is_brought_back_and_closed_by_its_name_in_the_start_menu() {
    let manager = listed("File Explorer");
    assert_eq!(apps::id(&manager.path).as_deref(), Some("explorer.exe"));
    let folder = Folder::new("brought-back");
    let opened = open("CabinetWClass", || {
        explorer(&folder.0.display().to_string());
    });
    let folders = || {
        let windows = system::app_windows().into_iter();
        windows.filter(|it| class(*it) == "CabinetWClass").count()
    };
    let before = folders();
    // SAFETY: only changes how the window is shown.
    let _ = unsafe { ShowWindow(opened.0, SW_MINIMIZE) };
    wait_for(|| system::is_minimized(opened.0).then_some(()));
    open_for_the_person(|then| apps::open(&manager.path, then));
    assert_eq!(folders(), before, "a second window");
    assert!(!system::is_minimized(opened.0));
    assert_eq!(system::front_window(), Some(opened.0));

    let mut windows = Windows::only(system::app_of(opened.0));
    let look = look_until(&mut windows, |it| !it.controls.is_empty());
    let close = Action::CloseApp("File Explorer".into());
    let target = windows.find(&close, &look).unwrap();
    let (name, id) = (target.app.name.as_str(), target.app.id.as_str());
    assert_eq!((name, id), ("File Explorer", "explorer.exe"));
    let closed = windows.act(approve(&close, &target), &Signal::default());
    assert_eq!(closed, Ok(None));
    assert!(!system::is_visible(opened.0));
}

/// Whatever the language of Windows, one is for files that were loaded and the other for those that were deleted.
#[test]
#[ignore = "opens folders"]
fn a_folder_of_the_person_opens_in_front_by_its_kind() {
    let mut windows = Windows::new(&env::temp_dir());
    let mut titles = Vec::new();
    for place in [Place::Downloads, Place::Trash] {
        let action = Action::OpenFolder(place);
        let opened = open("CabinetWClass", || {
            let target = windows.find(&action, &Look::default()).unwrap();
            assert_eq!(target.app.id, "explorer.exe");
            let done = windows.act(approve(&action, &target), &Signal::default());
            assert_eq!(done, Ok(None), "{place:?}");
        });
        titles.push(system::title(opened.0));
    }
    println!("{titles:?}");
    assert_ne!(titles[0], titles[1]);
    assert!(titles.iter().all(|title| !title.is_empty()), "{titles:?}");
}

#[test]
#[ignore = "opens a browser"]
fn a_page_that_a_person_opens_comes_to_the_front() {
    let folder = Folder::new("behind");
    let behind = open("CabinetWClass", || {
        explorer(&folder.0.display().to_string());
    });
    let limit = limit();
    let page = Address::read("https://example.com/").unwrap().unwrap();
    open_for_the_person(|then| apps::visit(&page, then));
    let front = system::front_window().unwrap();
    assert_ne!(front, behind.0);
    let opened = Opened(front, limit);
    let program = system::program(system::app_of(opened.0)).unwrap();
    assert_eq!(names::program_id(&program), opens::chosen_browser().id);
    let browser = apps::browser(&apps::installed()).unwrap();
    assert_eq!(apps::id(&browser.path).unwrap(), opens::chosen_browser().id);
}

fn said(window: HWND) -> String {
    let process = system::thread_and_process(window).1;
    format!(
        "{} {:?} {:?} process {process} {:?} visible {} cloaked {} enabled {} hung {} minimized {} owner {:?} at {:?}",
        system::number(window),
        system::class(window),
        system::title(window),
        system::program(process),
        system::is_visible(window),
        system::is_cloaked(window),
        system::is_enabled(window),
        system::is_hung(window),
        system::is_minimized(window),
        system::owner(window).map(system::number),
        system::outer(window),
    )
}

/// Only for trying.
#[test]
#[ignore = "opens a browser"]
fn what_a_page_does() {
    let chosen = opens::chosen_browser().id;
    println!("TRY chosen {chosen}");
    let of_browser = || {
        let all = system::windows().into_iter();
        all.filter(|it| {
            let program = system::program(system::thread_and_process(*it).1);
            program.is_some_and(|it| names::program_id(&it) == chosen)
                && !system::title(*it).is_empty()
        })
        .collect::<Vec<_>>()
    };
    let list = |when: &str| {
        println!("TRY {when}, windows of the browser:");
        for it in of_browser() {
            println!("TRY    {}", said(it));
        }
        println!("TRY    in front {:?}", system::foreground().map(said));
    };
    let names = |window: HWND| {
        let look = Windows::only(system::app_of(window)).look(false);
        let look = look.map(|it| {
            let all = it.controls.iter().filter(|it| !it.name.is_empty());
            all.take(40)
                .map(|it| format!("{:?} {}", it.role, it.name))
                .collect::<Vec<_>>()
        });
        println!("TRY    it shows {look:?}");
    };
    for round in 0..3 {
        println!("TRY ROUND {round}");
        let folder = Folder::new(&format!("behind-{round}"));
        let behind = open("CabinetWClass", || {
            explorer(&folder.0.display().to_string());
        });
        list("before");
        let page = Address::read("https://example.com/").unwrap().unwrap();
        let began = Instant::now();
        let (send, outcome) = channel();
        apps::visit(&page, move |it| drop(send.send(it)));
        let mut last = Vec::new();
        let mut done = None;
        while began.elapsed() < Duration::from_secs(25) {
            if done.is_none()
                && let Ok(it) = outcome.try_recv()
            {
                println!("TRY {:?}: done {it:?}", began.elapsed());
                done = Some(began.elapsed());
            }
            if done.is_some_and(|it| began.elapsed() > it + Duration::from_secs(4))
                && last.len() > 1
            {
                break;
            }
            let mut now: Vec<_> = of_browser()
                .into_iter()
                .filter(|it| system::is_visible(*it))
                .map(said)
                .collect();
            now.push(format!(
                "in front {:?}",
                system::foreground().map(system::number)
            ));
            if now != last {
                println!("TRY {:?}: {now:#?}", began.elapsed());
                last = now;
            }
            thread::sleep(Duration::from_millis(20));
        }
        list("after");
        let shown: Vec<_> = of_browser()
            .into_iter()
            .filter(|it| is_shown(*it))
            .collect();
        for window in shown {
            names(window);
            let began = Instant::now();
            let _ = unsafe {
                PostMessageW(
                    Some(window),
                    WM_CLOSE,
                    Default::default(),
                    Default::default(),
                )
            };
            while is_shown(window) && began.elapsed() < Duration::from_secs(15) {
                thread::sleep(Duration::from_millis(20));
            }
            println!(
                "TRY closing {} took {:?}, still shown {}",
                system::number(window),
                began.elapsed(),
                is_shown(window)
            );
            if is_shown(window) {
                names(window);
            }
        }
        list("closed");
        drop(behind);
    }
}
