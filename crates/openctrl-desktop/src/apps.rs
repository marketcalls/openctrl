//! The apps on this Mac, and opening them and web pages.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSBundle, NSError, NSFileManager, NSString, NSURL};
use openctrl_core::{Address, App};
use std::cell::Cell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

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
        name: name.strip_suffix(".app").unwrap_or(&name).to_string(),
        path,
    }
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
