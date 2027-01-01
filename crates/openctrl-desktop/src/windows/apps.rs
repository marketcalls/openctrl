//! The apps on this computer, and opening them and web pages.

use super::names::{FOLDERS, id_of_entry, is_from_store, opens_a_part, program_id, started_by};
use super::system::{self, Programs};
use super::{opens, show};
use openctrl_core::projects::EDITORS_ON_WINDOWS;
use openctrl_core::screen::{Running, Signal, Trouble, visible};
use openctrl_core::{Address, App};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{CloseHandle, HWND, PROPERTYKEY};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, IEnumShellItems, IShellItem, IShellItem2, SE_ERR_NOASSOC,
    SHCreateItemFromParsingName, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR, w};

/// Why something did not open, in the words of the system.
pub type Outcome = Result<(), String>;

/// All apps a person can open: what the Start menu lists. Takes a moment, so not on the main thread.
pub fn installed() -> Vec<App> {
    with_com(|| list().unwrap_or_default())
}

fn list() -> windows::core::Result<Vec<App>> {
    let mut apps = Vec::new();
    // SAFETY: COM is ready on this thread. `item` is only read after the system filled it.
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut item = [None];
            let mut count = 0;
            let next = items.Next(&mut item, Some(&mut count));
            let Some(item) = item[0].take().filter(|_| next.is_ok() && count == 1) else {
                return Ok(apps);
            };
            let name = text(&item, SIGDN_NORMALDISPLAY).map(|name| visible(&name));
            let id = text(&item, SIGDN_PARENTRELATIVEPARSING);
            if let (Some(name), Some(id)) = (name, id)
                && is_app(&name, &id)
            {
                let path = PathBuf::from(id);
                apps.push(App { name, path });
            }
        }
    }
}

/// The file that an entry of the Start menu starts, and the words after it.
const TARGET: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb9b4b3fc_2b51_4a42_b5d8_324146afcf25),
    pid: 2,
};
const ARGUMENTS: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x436f2667_14e2_4feb_b30a_146c53b5b674),
    pid: 100,
};

/// The one among these that the person has chosen for web pages.
pub fn browser(apps: &[App]) -> Option<App> {
    let chosen = with_com(opens::chosen_browser);
    let is_it = |app: &&App| id(&app.path).as_deref() == Some(&chosen.id);
    // Its id takes a moment for every app, and nearly always the name is the same.
    let mut same = apps.iter().filter(|app| app.name == chosen.name);
    same.find(is_it)
        .or_else(|| apps.iter().find(is_it))
        .cloned()
}

/// The same as a running app has as its id, so that an app that the person hides in the settings is recognized. See `names`.
pub fn id(app: &Path) -> Option<String> {
    let entry = app.to_str().filter(|it| !it.is_empty())?;
    let started = with_com(|| started_program(entry));
    Some(id_of_entry(entry, started.as_deref()))
}

/// Whether every window of the program is what this entry opens. See `names`.
pub fn is_whole(app: &Path) -> bool {
    let behind = with_com(|| app.to_str().and_then(behind));
    !behind.is_some_and(|(target, arguments)| opens_a_part(&target, &arguments))
}

fn started_program(entry: &str) -> Option<String> {
    let (target, arguments) = behind(entry)?;
    Some(started_by(&target, &arguments)).filter(|it| !it.is_empty())
}

/// What an entry starts, and with which arguments.
fn behind(entry: &str) -> Option<(String, String)> {
    let path = HSTRING::from(format!("shell:AppsFolder\\{entry}"));
    // SAFETY: COM is ready on this thread, and the system allocates the texts, which are given back exactly once.
    unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&path, None).ok()?;
        let target = own(item.GetString(&TARGET).ok()?)?;
        let arguments = item.GetString(&ARGUMENTS).ok().and_then(|it| own(it));
        Some((target, arguments.unwrap_or_default()))
    }
}

/// Deeper than every real one.
const MOST_PARENTS: usize = 20;
/// Starts everything that the person opens, so it is the app of nothing.
pub const SHELL: &str = "explorer.exe";

/// The app that a process runs in: the first one with a window among itself and those that started it.
///
/// If none is known, it is the outermost one that was started for it, such as the command line.
pub fn of_process(process: u32) -> Option<Running> {
    let (parents, terminals) = (parents(), terminals());
    let mut programs = Programs::default();
    let with_window: Vec<(u32, HWND)> = system::app_windows_anywhere()
        .into_iter()
        .map(|it| (system::app_of(it), it))
        .collect();
    let mut chain: Vec<Running> = Vec::new();
    let mut next = Some(process).filter(|it| *it != 0);
    while let Some(pid) = next.filter(|_| chain.len() < MOST_PARENTS) {
        let began = system::started(pid);
        let app = programs.running(pid);
        if app.id == SHELL || began.is_none() {
            break;
        }
        if let Some((_, window)) = with_window.iter().find(|it| it.0 == pid) {
            return Some(programs.of(*window));
        }
        if let Some((_, terminal)) = terminals.iter().find(|it| it.0 == pid) {
            return Some(programs.running(*terminal));
        }
        chain.push(app);
        // The number of a program that has ended can belong to another one by now, which then began later.
        let parent = parents.iter().find(|it| it.0 == pid).map(|it| it.1);
        next = parent
            .filter(|it| *it != 0 && system::started(*it).is_some_and(|it| Some(it) <= began));
    }
    chain.pop().filter(|it| !it.id.is_empty())
}

/// Command lines, each with the terminal that shows it. Windows hands them over to a terminal that did not start them. What says
/// so is a hidden window that belongs to the command line and is owned by the window of the terminal.
fn terminals() -> Vec<(u32, u32)> {
    let mut windows = system::windows();
    windows.retain(|it| system::class(*it) == "PseudoConsoleWindow");
    let shown = |it: HWND| {
        Some((
            system::thread_and_process(it).1,
            system::app_of(system::owner(it)?),
        ))
    };
    windows.into_iter().filter_map(shown).collect()
}

/// Every process, with the one that started it.
pub(crate) fn parents() -> Vec<(u32, u32)> {
    let mut found = Vec::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..PROCESSENTRY32W::default()
    };
    // SAFETY: `entry` says how large it is, and the list is closed once.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let mut more = Process32FirstW(list, &mut entry).is_ok();
        while more {
            found.push((entry.th32ProcessID, entry.th32ParentProcessID));
            more = Process32NextW(list, &mut entry).is_ok();
        }
        let _ = CloseHandle(list);
    }
    found
}

/// The Start menu also lists links to web pages, manuals and programs that remove others.
fn is_app(name: &str, id: &str) -> bool {
    let (name, id) = (name.to_lowercase(), id.to_lowercase());
    let not_an_app = [".url", ".txt", ".pdf", ".chm", ".html", ".htm", ".rtf"];
    !(name.starts_with("uninstall ")
        || id.contains("://")
        || not_an_app.iter().any(|end| id.ends_with(end)))
}

fn text(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: the system allocates the text, and it is given back exactly once.
    unsafe { own(item.GetDisplayName(kind).ok()?) }
}

/// # Safety
/// `text` comes from the system, which leaves it to the caller to give it back.
pub unsafe fn own(text: PWSTR) -> Option<String> {
    // SAFETY: as promised by the caller.
    unsafe {
        let copy = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const c_void));
        copy
    }
}

/// Brings the app to the front, and starts it only if it has no window yet. `then` runs on another thread, once the person sees
/// it.
pub fn open(app: &Path, then: impl FnOnce(Outcome) + Send + 'static) {
    let app = app.to_path_buf();
    for_the_person(then, move |programs| {
        let id = id(&app).unwrap_or_default();
        show::app(programs, &app, &id, &Signal::default())
    });
}

/// Opens the page in the browser that the person chose for that. `then` as above.
pub fn visit(address: &Address, then: impl FnOnce(Outcome) + Send + 'static) {
    let address = address.clone();
    for_the_person(then, move |programs| {
        let browser = opens::chosen_browser().id;
        show::page(programs, &address, &browser, &Signal::default())
    });
}

/// Nobody waits for it, so it gets its own thread.
fn for_the_person(
    then: impl FnOnce(Outcome) + Send + 'static,
    open: impl FnOnce(&mut Programs) -> Result<(), Trouble> + Send + 'static,
) {
    std::thread::spawn(move || {
        let done = with_com(|| open(&mut Programs::default()));
        then(done.map_err(show::reason));
    });
}

/// Only starts it, also if it is open already. `then` runs on another thread, once the system is done.
pub fn start(app: &Path, then: impl FnOnce(Outcome) + Send + 'static) {
    execute(format!("shell:AppsFolder\\{}", app.display()), then);
}

/// The same for a page.
pub fn load(address: &Address, then: impl FnOnce(Outcome) + Send + 'static) {
    execute(address.as_str().to_string(), then);
}

/// The code editor in which a project is shown: one that runs already, or else one that is installed.
pub fn editor() -> Option<Running> {
    with_com(|| {
        let mut programs = Programs::default();
        let windows = system::app_windows_anywhere();
        let running: Vec<_> = windows.into_iter().map(|it| programs.of(it)).collect();
        let runs = |id: &&str| running.iter().find(|app| app.id == *id).cloned();
        EDITORS_ON_WINDOWS.iter().find_map(runs).or_else(|| {
            let installed = installed_programs();
            let is_there = |id: &&str| {
                let app = installed.iter().find(|(app, _)| app.id == *id);
                app.map(|(app, _)| app.clone())
            };
            EDITORS_ON_WINDOWS.iter().find_map(is_there)
        })
    })
}

/// Shows a folder where there is no editor.
pub fn file_manager() -> Option<Running> {
    Some(Running {
        name: "File Explorer".into(),
        id: SHELL.into(),
        pid: 0,
    })
}

/// The same as an app that can be opened.
pub fn for_folders() -> App {
    App {
        name: "File Explorer".into(),
        path: FOLDERS.into(),
    }
}

/// The browser that the person chose.
pub fn for_pages() -> Option<Running> {
    Some(with_com(opens::chosen_browser)).filter(|it| !it.id.is_empty())
}

/// What the Start menu can open, with the file of its program. Takes a moment for every app.
fn installed_programs() -> Vec<(Running, String)> {
    let known = list().unwrap_or_default().into_iter().filter_map(|app| {
        let (target, arguments) = behind(app.path.to_str()?)?;
        let id = started_by(&target, &arguments);
        let app = Running {
            name: app.name,
            id,
            pid: 0,
        };
        Some((app, target))
    });
    known.collect()
}

/// The file of this program.
fn program_of(app: &Running) -> Option<String> {
    let files = system::app_windows_anywhere().into_iter();
    let mut files = files.filter_map(|it| system::program(system::app_of(it)));
    let is_it = |file: &String| program_id(file) == app.id;
    files
        .find(is_it)
        .or_else(|| opens::browser_program().filter(is_it))
        .or_else(|| {
            let mut installed = installed_programs().into_iter().map(|(_, file)| file);
            installed.find(is_it)
        })
}

/// Hands a folder or a page to this app and brings it to the front.
pub fn show_in(app: &Running, what: &Path, signal: &Signal) -> Result<(), Trouble> {
    with_com(|| {
        // Windows itself opens a folder, and a page for a browser from the store, which has no program that can be started.
        let is_from_windows = app.id == SHELL || is_from_store(&app.id);
        let program = match is_from_windows {
            true => None,
            false => Some(program_of(app).ok_or(Trouble::Gone)?),
        };
        show::in_app(&mut Programs::default(), program, what, &app.id, signal)
    })
}

/// Every app that opens files with this ending. The one that the person uses for them is the first.
pub fn for_files(ending: &str) -> Vec<Running> {
    with_com(|| opens::for_files(ending))
}

/// The same with a file, in exactly this app. Windows gives it to the app in the way that the app has asked for, and to one that has not
/// asked for anything by the name of the file.
pub fn show_file_in(app: &Running, file: &Path, signal: &Signal) -> Result<(), Trouble> {
    with_com(|| {
        let program = match opens::takes(&app.id, file) {
            true => None,
            false => Some(program_of(app).ok_or(Trouble::Gone)?),
        };
        show::file_in_app(&mut Programs::default(), program, file, &app.id, signal)
    })
}

/// Only starts it. `then` runs on another thread, once the system is done.
pub fn hand_over(
    program: Option<String>,
    what: &Path,
    then: impl FnOnce(Outcome) + Send + 'static,
) {
    let what = what.display().to_string();
    match program {
        // No name of a file has a quotation mark in it.
        Some(program) => run(program, format!("\"{what}\""), then),
        None => execute(what, then),
    }
}

/// Opens a page of the system's settings, such as `microphone::SETTINGS`.
pub fn open_settings(page: &str) {
    execute(page.to_string(), |_| {});
}

fn execute(what: String, then: impl FnOnce(Outcome) + Send + 'static) {
    run(what, String::new(), then);
}

/// A Windows for servers has no app that only shows a picture, but one to change it.
pub fn show_picture(file: &Path, then: impl FnOnce(Outcome) + Send + 'static) {
    let file = file.display().to_string();
    std::thread::spawn(move || {
        let shown = with_com(|| {
            ask_windows(w!("open"), &file, "").or_else(|_| ask_windows(w!("edit"), &file, ""))
        });
        then(shown);
    });
}

/// Can take seconds, so it gets its own thread.
fn run(what: String, with: String, then: impl FnOnce(Outcome) + Send + 'static) {
    std::thread::spawn(move || then(with_com(|| ask_windows(w!("open"), &what, &with))));
}

fn ask_windows(verb: PCWSTR, what: &str, with: &str) -> Outcome {
    // SAFETY: all texts live until the call returns.
    let done = unsafe {
        ShellExecuteW(
            None,
            verb,
            &HSTRING::from(what),
            &HSTRING::from(with),
            None,
            SW_SHOWNORMAL,
        )
    };
    // Everything up to 32 is an error. The reason is with the thread, but only until the next call, and not for this one.
    match done.0 as usize as u32 {
        33.. => Ok(()),
        SE_ERR_NOASSOC => Err("Windows knows no app that opens this.".into()),
        _ => Err(windows::core::Error::from_thread().message()),
    }
}

pub fn with_com<T>(work: impl FnOnce() -> T) -> T {
    // SAFETY: every success is paired with one `CoUninitialize` on the same thread.
    unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let result = work();
        if ready.is_ok() {
            CoUninitialize();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_what_is_no_app() {
        assert!(is_app("Mail", "example.mail_8wekyb3d8bbwe!App"));
        assert!(is_app("Notes", "{6D809377}\\Notes\\notes.exe"));
        assert!(!is_app("Uninstall Notes", "{6D809377}\\Notes\\remove.exe"));
        assert!(!is_app("Notes on the web", "https://example.com/notes"));
        assert!(!is_app("Read me", "{6D809377}\\Notes\\readme.txt"));
    }

    #[test]
    fn finds_apps_on_this_computer() {
        assert!(!installed().is_empty());
    }

    /// Otherwise hiding an app in the settings would hide nothing.
    #[test]
    fn an_entry_of_the_start_menu_has_the_id_of_the_program_that_runs() {
        let apps = installed();
        let ids: Vec<_> = apps.iter().filter_map(|it| id(&it.path)).collect();
        assert_eq!(ids.len(), apps.len());
        assert!(
            ids.iter()
                .all(|it| !it.is_empty() && *it == it.to_lowercase())
        );
        assert!(ids.iter().any(|it| it.ends_with(".exe")), "{ids:?}");
    }

    #[test]
    fn a_program_started_by_another_belongs_to_what_started_it() {
        // The test runs without a window, in whatever started the tests.
        let app = of_process(std::process::id()).unwrap();
        assert!(!app.id.is_empty() && app.id != SHELL, "{app:?}");
        assert_eq!(of_process(u32::MAX - 3), None);
    }

    #[test]
    fn says_why_an_app_did_not_open() {
        let (send, outcome) = std::sync::mpsc::channel();
        open(Path::new("there is no such app"), move |outcome| {
            let _ = send.send(outcome);
        });
        let outcome = outcome.recv_timeout(std::time::Duration::from_secs(20));
        assert!(!outcome.unwrap().unwrap_err().is_empty());
    }
}
