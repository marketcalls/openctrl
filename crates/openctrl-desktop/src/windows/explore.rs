//! Prints what Windows says about some of its own windows. Only to learn from, not to keep.

use super::system::{self, class, count_in_pixels, owner, program, thread_and_process, title};
use super::uia::{Element, Uia, flag, number, text};
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{GetDlgCtrlID, PostMessageW, WM_CLOSE};

fn ready() -> Uia {
    count_in_pixels();
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    Uia::new().unwrap()
}

fn about(window: HWND) -> String {
    let (thread, pid) = thread_and_process(window);
    let file = program(pid).unwrap_or_default();
    let file = file.rsplit('\\').next().unwrap_or_default().to_string();
    let app = system::app_of(window);
    let mut programs = system::Programs::default();
    let owned = owner(window).map(|it| (class(it), title(it), system::is_visible(it)));
    format!(
        "{:?} class {:?} title {:?} file {file} thread {thread} pid {pid} app {:?} owner {owned:?} style {:#x} visible {}",
        window.0,
        class(window),
        title(window),
        programs.running(app),
        system::style(window),
        system::is_visible(window),
    )
}

fn windows() -> Vec<HWND> {
    let mut all = system::windows();
    all.retain(|it| system::is_visible(*it));
    all
}

fn show_windows(what: &str) {
    println!("=== windows: {what}");
    println!("front: {:?}", system::front_window().map(about));
    for window in windows() {
        println!("  {}", about(window));
    }
}

fn children(window: HWND) {
    for part in system::windows_in(window) {
        let id = unsafe { GetDlgCtrlID(part) };
        println!("    part id {id} {}", about(part));
    }
}

fn wait_for(limit: u64, mut is_there: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(limit);
    while Instant::now() < end {
        if is_there() {
            return true;
        }
        sleep(Duration::from_millis(100));
    }
    false
}

fn dump(uia: &Uia, element: &Element, depth: usize, left: &mut usize) {
    if *left == 0 || depth > 24 {
        return;
    }
    *left -= 1;
    let ask = |what| element.now(what).ok();
    let words = |what| ask(what).as_ref().and_then(text).unwrap_or_default();
    let is = |what| ask(what).as_ref().and_then(flag) == Some(true);
    let count = |what| ask(what).as_ref().and_then(number);
    let mut more = String::new();
    for (name, what) in [
        ("off", UIA_IsOffscreenPropertyId),
        ("dialog", UIA_IsDialogPropertyId),
        ("chosen", UIA_SelectionItemIsSelectedPropertyId),
        ("selects", UIA_IsSelectionPatternAvailablePropertyId),
        ("holds", UIA_IsItemContainerPatternAvailablePropertyId),
        ("virtual", UIA_IsVirtualizedItemPatternAvailablePropertyId),
        ("scrolls", UIA_IsScrollPatternAvailablePropertyId),
        ("focus", UIA_HasKeyboardFocusPropertyId),
    ] {
        if is(what) {
            more += &format!(" {name}");
        }
    }
    for (name, what) in [
        ("heading", UIA_HeadingLevelPropertyId),
        ("landmark", UIA_LandmarkTypePropertyId),
        ("set", UIA_SizeOfSetPropertyId),
        ("position", UIA_PositionInSetPropertyId),
    ] {
        if let Some(it) = count(what).filter(|it| *it != 0 && *it != 80050) {
            more += &format!(" {name}={it}");
        }
    }
    println!(
        "{}{} {:?} id {:?} class {:?} aria {:?} value {:?} frame {:?} runtime {:?}{more}",
        "  ".repeat(depth),
        count(UIA_ControlTypePropertyId).unwrap_or(0),
        words(UIA_NamePropertyId),
        words(UIA_AutomationIdPropertyId),
        words(UIA_ClassNamePropertyId),
        words(UIA_AriaRolePropertyId),
        words(UIA_ValueValuePropertyId),
        words(UIA_FrameworkIdPropertyId),
        element.id(),
    );
    match uia.inside(element) {
        Ok(inside) => {
            for child in inside {
                dump(uia, &child, depth + 1, left);
            }
        }
        Err(failed) => println!("{}failed: {failed:?}", "  ".repeat(depth + 1)),
    }
}

fn show(uia: &Uia, window: HWND, most: usize) {
    match uia.window(window) {
        Ok(root) => dump(uia, &root, 1, &mut { most }),
        Err(failed) => println!("  no answer: {failed:?}"),
    }
}

fn close(window: HWND) {
    let _ = unsafe {
        PostMessageW(
            Some(window),
            WM_CLOSE,
            Default::default(),
            Default::default(),
        )
    };
    wait_for(5, || !system::is_visible(window));
}

struct Ends(Child);

impl Drop for Ends {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "only to learn from"]
fn explore_settings() {
    let uia = ready();
    show_windows("before");
    for page in ["display", "", "nightlight", "yourinfo", "privacy-webcam"] {
        let _ = Command::new("explorer.exe")
            .arg(format!("ms-settings:{page}"))
            .status();
        let is_settings = |it: &HWND| class(*it) == system::FRAME;
        wait_for(20, || windows().iter().any(is_settings));
        sleep(Duration::from_secs(4));
        println!("=== settings {page}");
        let Some(window) = windows().into_iter().find(is_settings) else {
            show_windows("no settings");
            continue;
        };
        println!("{}", about(window));
        children(window);
        show(&uia, window, if page == "display" { 260 } else { 120 });
    }
    show_windows("with settings");
    if let Some(window) = windows().into_iter().find(|it| class(*it) == system::FRAME) {
        close(window);
    }
}

#[test]
#[ignore = "only to learn from"]
fn explore_console() {
    use std::os::windows::process::CommandExt;
    let uia = ready();
    let before = windows();
    let console = Command::new("cmd.exe")
        .args(["/k", "ping -n 60 127.0.0.1"])
        .creation_flags(0x10)
        .spawn();
    let console = Ends(console.unwrap());
    wait_for(10, || windows().iter().any(|it| !before.contains(it)));
    sleep(Duration::from_secs(2));
    show_windows("console");
    println!("started {}", console.0.id());
    for window in windows().into_iter().filter(|it| !before.contains(it)) {
        println!("{}", about(window));
        children(window);
        show(&uia, window, 40);
    }
}

#[test]
#[ignore = "only to learn from"]
fn explore_run() {
    let uia = ready();
    let before = windows();
    let _ = Command::new("explorer.exe")
        .arg("shell:::{2559a1f3-21d7-11d4-bdaf-00c04f60b9f0}")
        .status();
    wait_for(20, || windows().iter().any(|it| !before.contains(it)));
    sleep(Duration::from_secs(2));
    show_windows("run");
    for window in windows().into_iter().filter(|it| !before.contains(it)) {
        println!("{}", about(window));
        children(window);
        show(&uia, window, 60);
        close(window);
    }
}

#[test]
#[ignore = "only to learn from"]
fn explore_folder() {
    let uia = ready();
    let folder = std::env::temp_dir().join("openctrl-folder");
    std::fs::create_dir_all(&folder).unwrap();
    for number in 1..=80 {
        std::fs::write(folder.join(format!("letter {number}.txt")), "a").unwrap();
    }
    let before = windows();
    let _ = Command::new("explorer.exe").arg(&folder).status();
    wait_for(20, || windows().iter().any(|it| !before.contains(it)));
    sleep(Duration::from_secs(4));
    show_windows("folder");
    for window in windows().into_iter().filter(|it| !before.contains(it)) {
        println!("{}", about(window));
        show(&uia, window, 260);
        close(window);
    }
    let _ = std::fs::remove_dir_all(&folder);
}
