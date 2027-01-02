//! The apps on this Mac, and opening them and web pages.

use crate::mac::system;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSBundle, NSError, NSFileManager, NSString, NSURL};
use openctrl_core::projects::EDITORS_ON_A_MAC;
use openctrl_core::screen::{FILE_MANAGERS, Running, Signal, Trouble, visible};
use openctrl_core::{Address, App};
use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// Why something did not open, in the words of the system.
pub type Outcome = Result<(), String>;

/// All apps a person can open. Takes a moment, so not on the main thread.
pub fn installed() -> Vec<App> {
    let mut folders = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications"),
    ];
    if let Some(home) = std::env::home_dir() {
        folders.push(home.join("Applications"));
    }
    let mut apps = find(&folders);
    // The one app that people open and that is in none of these folders.
    apps.push(app(PathBuf::from(
        "/System/Library/CoreServices/Finder.app",
    )));
    apps
}

/// What the system knows the app by, whatever its name and place.
pub fn id(app: &Path) -> Option<String> {
    let bundle = NSBundle::bundleWithPath(&NSString::from_str(app.to_str()?))?;
    Some(bundle.bundleIdentifier()?.to_string())
}

/// The app that a program was started from, such as the terminal around a command. Nothing for one that the system started.
pub fn of_process(process: u32) -> Option<Running> {
    first_app(process, parent, |process| {
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(
            process.try_into().ok()?,
        )?;
        Some(Running {
            name: visible(&app.localizedName()?.to_string()),
            id: app.bundleIdentifier()?.to_string(),
            pid: process,
        })
    })
}

fn first_app(
    process: u32,
    parent: impl Fn(u32) -> Option<u32>,
    app: impl Fn(u32) -> Option<Running>,
) -> Option<Running> {
    let mut process = process;
    // Far more than any real chain, and an end for one that leads in a circle.
    for _ in 0..50 {
        if process <= 1 {
            return None;
        }
        if let Some(app) = app(process) {
            return Some(app);
        }
        process = parent(process)?;
    }
    None
}

fn parent(process: u32) -> Option<u32> {
    let mut info = std::mem::MaybeUninit::<libc::proc_bsdinfo>::uninit();
    let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
    // SAFETY: the system writes at most `size` bytes, which is all there is, and says how many it wrote.
    let written = unsafe {
        libc::proc_pidinfo(
            process.try_into().ok()?,
            libc::PROC_PIDTBSDINFO,
            0,
            info.as_mut_ptr().cast(),
            size,
        )
    };
    // SAFETY: all of it was written, and it consists of numbers only.
    (written == size).then(|| unsafe { info.assume_init() }.pbi_ppid)
}

/// The apps in these folders and in the folders inside them, but not the helpers inside other apps. Of two with the same name
/// it takes the one in the folder that was named first.
fn find(folders: &[PathBuf]) -> Vec<App> {
    let mut names = HashSet::new();
    let mut apps = Vec::new();
    for folder in folders {
        let (mut here, others) = look_into(folder);
        here.extend(others.iter().flat_map(|folder| look_into(folder).0));
        here.sort();
        let found = here.into_iter().map(app);
        apps.extend(found.filter(|app| names.insert(app.name.to_lowercase())));
    }
    apps
}

/// The apps and the other folders in there. A folder that cannot be read has none.
fn look_into(folder: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let hidden = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default();
        name.as_encoded_bytes().starts_with(b".")
    };
    let folders = entries
        .map(|entry| entry.path())
        .filter(|path| !hidden(path) && path.is_dir());
    folders.partition(|path| path.extension().is_some_and(|end| end == "app"))
}

fn app(path: PathBuf) -> App {
    // The name in the person's language, as the Finder shows it.
    let shown = NSString::from_str(&path.to_string_lossy());
    let name = NSFileManager::defaultManager().displayNameAtPath(&shown);
    let name = name.to_string();
    App {
        name: visible(name.strip_suffix(".app").unwrap_or(&name)),
        path,
    }
}

/// The one among these that the person has chosen for web pages.
pub fn browser(apps: &[App]) -> Option<App> {
    let chosen = system::chosen_browser()?;
    let chosen = system::real_place(&chosen);
    let is_it = |app: &&App| system::real_place(&app.path) == chosen;
    apps.iter().find(is_it).cloned()
}

/// Opens the app or brings it to the front. `then` runs on any thread, once the system is done.
pub fn open(app: &Path, then: impl FnOnce(Outcome) + Send + 'static) {
    let path = NSString::from_str(&app.to_string_lossy());
    NSWorkspace::sharedWorkspace().openApplicationAtURL_configuration_completionHandler(
        &NSURL::fileURLWithPath(&path),
        &NSWorkspaceOpenConfiguration::configuration(),
        Some(&once(then)),
    );
}

/// Opens the page in the browser that the person chose for that.
pub fn visit(address: &Address, then: impl FnOnce(Outcome) + Send + 'static) {
    let Some(url) = NSURL::URLWithString(&NSString::from_str(address.as_str())) else {
        return then(Err("macOS cannot read this address.".into()));
    };
    NSWorkspace::sharedWorkspace().openURL_configuration_completionHandler(
        &url,
        &NSWorkspaceOpenConfiguration::configuration(),
        Some(&once(then)),
    );
}

/// The code editor in which a project is shown: one that runs already, or else one that is installed.
pub fn editor() -> Option<Running> {
    let running: Vec<_> = system::apps().into_iter().map(system::running).collect();
    let runs = |id: &&&str| running.iter().any(|app| app.id.eq_ignore_ascii_case(id));
    let mut first = EDITORS_ON_A_MAC
        .iter()
        .filter(runs)
        .chain(&EDITORS_ON_A_MAC);
    first.find_map(|id| about(&place(id)?))
}

/// Shows a folder where there is no editor.
pub fn file_manager() -> Option<Running> {
    about(&place(FILE_MANAGERS[0])?)
}

/// The same as an app that can be opened.
pub fn for_folders() -> Option<App> {
    let path = place(FILE_MANAGERS[0])?;
    let name = about(&path)?.name;
    Some(App { name, path })
}

/// The browser that the person chose.
pub fn for_pages() -> Option<Running> {
    about(&system::chosen_browser()?)
}

/// Every app that opens files with this ending. The one that the person uses for them is the first.
pub fn for_files(ending: &str) -> Vec<Running> {
    let apps = system::for_files(ending);
    apps.iter().filter_map(|it| about(it)).collect()
}

/// Where the app with this id is. The case of its letters does not matter to the system.
fn place(id: &str) -> Option<PathBuf> {
    let id = NSString::from_str(id);
    let url = NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&id)?;
    Some(PathBuf::from(url.path()?.to_string()))
}

/// It may not run yet, so it has no process.
fn about(path: &Path) -> Option<Running> {
    Some(Running {
        name: app(path.into()).name,
        id: id(path)?,
        pid: 0,
    })
}

/// Hands a folder or a page to this app and brings it to the front.
pub fn show_in(app: &Running, what: &Path, signal: &Signal) -> Result<(), Trouble> {
    let place = place(&app.id).ok_or(Trouble::Gone)?;
    let (send, answer) = channel();
    NSWorkspace::sharedWorkspace().openURLs_withApplicationAtURL_configuration_completionHandler(
        &NSArray::from_retained_slice(&[file(what)]),
        &file(&place),
        &NSWorkspaceOpenConfiguration::configuration(),
        Some(&once(move |outcome| drop(send.send(outcome)))),
    );
    opened(&answer, signal)
}

/// The same with a file. Here it is no different, and on Windows it is.
pub fn show_file_in(app: &Running, file: &Path, signal: &Signal) -> Result<(), Trouble> {
    show_in(app, file, signal)
}

/// Opens the file in the app that the person uses for such files, and brings that to the front.
pub fn show(what: &Path, signal: &Signal) -> Result<(), Trouble> {
    let (send, answer) = channel();
    NSWorkspace::sharedWorkspace().openURL_configuration_completionHandler(
        &file(what),
        &NSWorkspaceOpenConfiguration::configuration(),
        Some(&once(move |outcome| drop(send.send(outcome)))),
    );
    opened(&answer, signal)
}

fn file(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

fn opened(answer: &Receiver<Outcome>, signal: &Signal) -> Result<(), Trouble> {
    /// An app that starts for the first time is slow.
    const START: Duration = Duration::from_secs(20);
    let end = Instant::now() + START;
    loop {
        match answer.recv_timeout(Duration::from_millis(30)) {
            Ok(outcome) => return outcome.map_err(Trouble::Failed),
            Err(_) if Instant::now() > end => return Err(Trouble::Unclear),
            Err(_) => {}
        }
        // It cannot be called back, but whoever pressed Stop must not have to wait for it.
        if signal.check() == Err(Trouble::Stopped) {
            return Err(Trouble::Stopped);
        }
    }
}

/// Opens a page of the system's settings, such as `microphone::SETTINGS`.
pub fn open_settings(page: &str) {
    if let Some(page) = NSURL::URLWithString(&NSString::from_str(page)) {
        NSWorkspace::sharedWorkspace().openURL(&page);
    }
}

type Finished = RcBlock<dyn Fn(*mut NSRunningApplication, *mut NSError)>;

fn once(then: impl FnOnce(Outcome) + Send + 'static) -> Finished {
    let then = Cell::new(Some(then));
    RcBlock::new(move |_, error: *mut NSError| {
        let Some(then) = then.take() else { return };
        // SAFETY: the system passes nothing or an error that lives during this call.
        let error = unsafe { Retained::retain(error) };
        then(error.map_or(Ok(()), |error| {
            Err(error.localizedDescription().to_string())
        }));
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Some makers put a sign for the direction of writing before the name. Then nobody could ask for the app by its name.
    #[test]
    fn a_name_holds_nothing_that_nobody_sees() {
        let name = format!("openctrl-names-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let path = folder.join("\u{200e}Letters.app");
        fs::create_dir_all(&path).unwrap();
        let named = app(path.clone());
        let _ = fs::remove_dir_all(&folder);
        assert_eq!(named.name, "Letters");
        assert_eq!(
            named.path, path,
            "the file is still called what it is called"
        );
    }

    #[test]
    fn the_chosen_browser_is_one_of_the_apps() {
        let apps = installed();
        let browser = browser(&apps).unwrap();
        assert!(apps.contains(&browser));
        assert!(!browser.name.is_empty());
        assert_eq!(super::browser(&[]), None);
    }

    #[test]
    fn an_app_is_found_by_its_id_in_small_letters() {
        let path = place("com.apple.textedit").unwrap();
        assert_eq!(about(&path).unwrap().id, "com.apple.TextEdit");
        assert_eq!(place("example.there.is.no.such.app"), None);
        assert_eq!(file_manager().unwrap().id, "com.apple.finder");
    }

    #[test]
    fn the_app_around_a_program_is_found_through_its_parents() {
        let parents = |process| match process {
            40 => Some(30),
            30 => Some(20),
            20 => Some(1),
            7 => Some(8), // a program that ended while we looked, and its number was used again
            8 => Some(7),
            _ => None,
        };
        let apps = |process| {
            [20, 1].contains(&process).then(|| Running {
                name: "Shell".into(),
                id: "com.example.shell".into(),
                pid: process,
            })
        };
        assert_eq!(first_app(40, parents, apps).unwrap().pid, 20);
        assert_eq!(first_app(20, parents, apps).unwrap().pid, 20);
        assert_eq!(first_app(7, parents, apps), None);
        assert_eq!(first_app(50, parents, apps), None);
    }

    #[test]
    fn the_system_knows_the_parent_of_a_program() {
        let parent_of_this = std::os::unix::process::parent_id();
        assert_eq!(parent(std::process::id()), Some(parent_of_this));
        assert_eq!(parent(u32::MAX), None);
    }

    #[test]
    fn an_app_has_the_id_of_the_system_and_a_folder_has_none() {
        let finder = Path::new("/System/Library/CoreServices/Finder.app");
        assert_eq!(id(finder).as_deref(), Some("com.apple.finder"));
        assert_eq!(id(Path::new("/there/is/no/such.app")), None);
    }

    #[test]
    fn finds_apps_and_not_what_is_inside_them() {
        let folder = std::env::temp_dir().join(format!("openctrl-apps-{}", std::process::id()));
        for path in [
            "First/One.app/Contents/Helper.app",
            "First/Tools/Two.app",
            "First/Tools/Deep/Deeper/Three.app",
            "First/.Hidden.app",
            "Second/One.app",
        ] {
            fs::create_dir_all(folder.join(path)).unwrap();
        }
        fs::write(folder.join("First/Notes.app.txt"), "").unwrap();
        let found = find(&[
            folder.join("First"),
            folder.join("Second"),
            folder.join("Missing"),
        ]);
        fs::remove_dir_all(&folder).unwrap();

        let names: Vec<_> = found.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["One", "Two"]);
        // The folder that was named first wins.
        assert_eq!(found[0].path, folder.join("First/One.app"));
    }

    #[test]
    fn finds_the_apps_that_every_mac_has() {
        let apps = installed();
        for name in [
            "Calculator",
            "Finder",
            "Safari",
            "System Settings",
            "Terminal",
        ] {
            assert!(
                apps.iter()
                    .any(|app| app.path.ends_with(format!("{name}.app"))),
                "{name} is missing"
            );
        }
    }
}
