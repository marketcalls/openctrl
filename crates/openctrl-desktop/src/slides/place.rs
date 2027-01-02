//! Where a presentation goes, so that nothing is lost that somebody has made or changed.

use super::ENDING;
use crate::keep::{self, NotTrashed, Trashed};
use openctrl_core::folder::Folder;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// Where a new one goes, the best place first. The system can keep openctrl out of one of them. They have other names in other languages,
/// and some lie in a folder that goes to the cloud, so only the system knows where they are.
pub fn folders() -> Vec<(Folder, PathBuf)> {
    let places = [Folder::Documents, Folder::Downloads, Folder::Home].into_iter();
    places
        .filter_map(|folder| Some((folder, keep::place_of(folder)?)))
        .collect()
}

/// Under this name, or with a number behind it if there is one already. Never half of a file, and never in the place of another one.
pub fn write_new(folder: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    keep::put_new(folder, name, ENDING, bytes)
}

/// In the place of this file. Or beside it under this name, if somebody has worked on it, an app shows it at this moment, or the system
/// protects it. `is_ours` says at the last moment, and before every further try, whether it is still what openctrl wrote. Gives back
/// where the new one is.
pub fn write_over(
    file: &Path,
    name: &str,
    bytes: &[u8],
    is_ours: impl Fn() -> bool,
) -> io::Result<PathBuf> {
    let may = || is_closed(file, CLOSES) && is_ours();
    keep::put_over(file, name, bytes, may)
}

/// Into the trash of the system. An error says why it is still where it was. No copy stays beside the trash, because whoever wrote the
/// presentation knows what stands in it.
pub fn to_trash(file: &Path) -> Result<Trashed, NotTrashed> {
    // On Windows, the trash takes no file that an app still holds. If it holds it for longer, the system says so.
    is_closed(file, CLOSES);
    let nowhere = file.with_extension("no-such-folder");
    keep::to_trash(file, &nowhere)
}

/// The window was closed a moment ago, and the app still has to tidy up.
const CLOSES: Duration = Duration::from_secs(1);

/// Whether no app says that it shows the file. Windows locks one that is open, and a Mac does not. But most apps for presentations put a
/// small file beside it as long as they have it open, so that two people do not work on it at once. After a crash that one can stay, and
/// then the new presentation comes beside the old one, which costs nobody anything. The app that comes from the maker of the Mac puts
/// nothing there. It works on a copy of its own and never writes into the file, so there it can be replaced at any time.
fn is_closed(file: &Path, patience: Duration) -> bool {
    let end = Instant::now() + patience;
    while is_open(file) {
        if Instant::now() > end {
            return false;
        }
        thread::sleep(Duration::from_millis(25));
    }
    true
}

fn is_open(file: &Path) -> bool {
    let Some(name) = file.file_name().and_then(|it| it.to_str()) else {
        return false;
    };
    [format!("~${name}"), format!(".~lock.{name}#")]
        .iter()
        .any(|sign| file.with_file_name(sign).exists())
}
