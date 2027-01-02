//! Presentations as files: which app of this computer shows them, opening one there, and where a new one goes.
//!
//! What the system says counts only if the app really changes presentations, see [`choose`]. Whether the person keeps it closed is judged
//! by whoever calls this, before [`open`].

mod place;
#[cfg(test)]
mod tests;

use crate::{apps, keep};
use openctrl_core::screen::{Running, Signal, Trouble};
use openctrl_core::{App, Meaning, understand};
use std::path::Path;

pub use place::{folders, to_trash, write_new, write_over};

pub const ENDING: &str = "pptx";

/// The system can name them for such files, and nobody can change a slide in them: they only show it, unpack it, ask for an app, or send the
/// file to the internet first. By their ids, in small letters.
const NOT_FOR_SLIDES: [&str; 8] = [
    "com.apple.preview",
    "com.apple.textedit",
    "com.apple.archiveutility",
    "com.apple.finder",
    "explorer.exe",
    "notepad.exe",
    "openwith.exe",
    "microsoft.microsoftofficehub_8wekyb3d8bbwe!microsoft.microsoftofficehub",
];

/// The app with this name if it changes presentations, and otherwise the one that the person uses for them. Nothing if there is none. Only
/// asks the system, and that takes a moment.
pub fn app(wished: Option<&str>) -> Option<Running> {
    choose(wished, apps::for_files(ENDING))
}

/// What the apps are called that change presentations, the one of the person first.
pub fn names_of_apps() -> Vec<String> {
    names(apps::for_files(ENDING))
}

fn names(mut apps: Vec<Running>) -> Vec<String> {
    apps.retain(changes_slides);
    apps.into_iter().map(|app| app.name).collect()
}

/// `apps` are all that the system names for such files. The one that it would take itself is the first.
fn choose(wished: Option<&str>, mut apps: Vec<Running>) -> Option<Running> {
    apps.retain(changes_slides);
    let wished = wished.and_then(|name| called(name, &apps));
    wished.or_else(|| apps.first().cloned())
}

fn changes_slides(app: &Running) -> bool {
    !app.id.is_empty() && !NOT_FOR_SLIDES.contains(&app.id.to_lowercase().as_str())
}

/// The name as people say it, without the maker or the year. It means the same as in "open …".
fn called(name: &str, apps: &[Running]) -> Option<Running> {
    let app = |app: &Running| App {
        name: app.name.clone(),
        path: app.id.clone().into(),
    };
    let known: Vec<App> = apps.iter().map(app).collect();
    let meant = match understand(&format!("open {name}"), &known) {
        Meaning::Open(app) => app,
        // The system has the best one first.
        Meaning::Several(all) => all.into_iter().next()?,
        _ => return None,
    };
    let is_it = |app: &&Running| Path::new(&app.id) == meant.path;
    apps.iter().find(is_it).cloned()
}

/// Shows the file in exactly this app and brings that to the front. Without an app, which is one without an id, the folder of the file
/// opens, and the file is selected in it. Blocks until the system has handed it over. Judge the app before.
pub fn open(file: &Path, app: &Running, signal: &Signal) -> Result<(), Trouble> {
    open_by(file, app, signal, |file| match app.id.is_empty() {
        true => keep::show_in_folder(file),
        false => apps::show_file_in(app, file, signal),
    })
}

fn open_by(
    file: &Path,
    app: &Running,
    signal: &Signal,
    hand_over: impl FnOnce(&Path) -> Result<(), Trouble>,
) -> Result<(), Trouble> {
    signal.check()?;
    // A system can run what a file says, so it never gets another kind. A link could lead to one.
    let is_kind = file.extension().is_some_and(|it| it == ENDING);
    let is_file = file.symlink_metadata().is_ok_and(|it| it.is_file());
    if !is_kind || !is_file {
        return Err(Trouble::Failed(NOT_THERE.into()));
    }
    if !app.id.is_empty() && !changes_slides(app) {
        return Err(Trouble::Failed(NO_APP.into()));
    }
    hand_over(file)
}

const NOT_THERE: &str = "The presentation is not where it was saved. Somebody moved or deleted it.\nSay “undo that”, or make it once more.";
const NO_APP: &str =
    "This app cannot change presentations.\nName another one, or install one that can.";
