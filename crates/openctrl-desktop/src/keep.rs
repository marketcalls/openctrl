//! What happens with a finished picture: it is copied, saved, printed, pasted or deleted. It comes as the bytes of a PNG file, so this
//! knows nothing about the editor.
//!
//! All of this can take a moment, so it never runs on the UI thread. Nothing here presses a key.

#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
mod copied;
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
mod free;
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
mod loan;
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
mod paper;
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
mod save;
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
mod trash;

use crate::screenshot::{self, Whose};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use loan::Slot;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use openctrl_core::action::Keys;
use openctrl_core::folder::Folder;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use openctrl_core::insert::Loan;
use openctrl_core::screen::{Signal, Trouble, visible};
use std::path::{Path, PathBuf};
#[cfg(all(any(target_os = "macos", target_os = "windows"), not(test)))]
use std::sync::LazyLock;

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub use copied::copied_words;
pub use copied::{Copied, NotCopied};
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) use loan::{Lease, Stays};
#[cfg(target_os = "windows")]
pub(crate) use paper::{Laid, Paper, lay};
pub(crate) use save::{Beside, put_new};
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) use save::{put_over, take_half_away, to_disk};
pub use trash::{NotTrashed, Trashed};

#[cfg(target_os = "macos")]
use crate::mac::keep as system;
#[cfg(target_os = "windows")]
use crate::windows::keep as system;

/// For good: the person wants to paste it somewhere themselves.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn copy_picture(png: &[u8]) -> Result<(), Trouble> {
    copied(system::copy_picture(png))
}

/// As plain text, without the picture: most apps would paste only one of the two, and nobody can know which.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn copy_words(text: &str) -> Result<(), Trouble> {
    copied(system::copy_words(text))
}

/// As if the person had copied it where the system shows files, so it comes along when they paste it into a mail or a chat. Nobody reads
/// it before that, so it has to stay where it is.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn copy_file(file: &Path) -> Result<(), Trouble> {
    copied(file.is_file() && system::copy_file(file))
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn copied(is_there: bool) -> Result<(), Trouble> {
    is_there.then_some(()).ok_or_else(|| {
        Trouble::Failed(
            "It did not get onto the clipboard.\nSay “copy it” to try again, or “save it”.".into(),
        )
    })
}

/// For [`openctrl_core::insert::insert`]. An error says what the person can do instead, and then the clipboard is as it was.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn lend_picture(png: &[u8]) -> Result<Box<dyn Loan>, String> {
    lend(What::Picture(png))
}

/// The same with a file, which has to stay where it is until the app has read it.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn lend_file(file: &Path) -> Result<Box<dyn Loan>, String> {
    if !file.is_file() {
        return Err(Stays::Failed.in_words());
    }
    lend(What::File(file))
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn lend(what: What) -> Result<Box<dyn Loan>, String> {
    let slot = slot();
    let lent = match slot.take() {
        Some(before) => system::lend_instead(before, what),
        None => system::lend_for_paste(what),
    };
    let lent = lent.map_err(Stays::in_words)?;
    Ok(Box::new(Lent(slot.keep(lent))))
}

/// The same with a text that is pasted in one piece. Nothing if it has to be typed, because a picture or a file is still needed there
/// or what lies there could not come back.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn lend_words(text: &str) -> Option<LentWords> {
    let slot = slot();
    if !slot.makes_room() {
        return None;
    }
    system::lend(text).map(|lent| LentWords(slot.keep(lent)))
}

/// Before openctrl ends: what the person had copied comes back at once.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn give_back_now() {
    if let Some(lent) = slot().take() {
        let _ = lent.give_back();
    }
}

/// Before these keys go to an app. Whoever says "paste" means what they copied, and not what still lies there for an app that has had its
/// time to fetch it.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn before_keys(keys: &Keys) {
    if loan::pastes(keys) {
        slot().makes_room(); // a picture that is pasted right now stays
    }
}

/// There is one clipboard, so there is one of these. In tests each thread has its own, because they all run at the same time.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn slot() -> Slot<system::Lent> {
    #[cfg(not(test))]
    {
        static SLOT: LazyLock<Slot<system::Lent>> = LazyLock::new(Slot::new);
        SLOT.clone()
    }
    #[cfg(test)]
    {
        thread_local! {
            static SLOT: Slot<system::Lent> = Slot::new();
        }
        SLOT.with(Slot::clone)
    }
}

/// The number of a text in [`slot`].
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) struct LentWords(u64);

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl LentWords {
    /// At once. What somebody has copied since stays.
    pub(crate) fn give_back(self) {
        slot().give_back(self.0);
    }

    /// For an app that may still paste. Whatever is on the clipboard at that moment goes into its field. Does not wait for that.
    pub(crate) fn give_back_later(self) {
        // Without a screen, the test says when that is.
        #[cfg(all(test, target_os = "macos"))]
        if crate::mac::fake::is_on() {
            slot().is_pasted(self.0);
            return;
        }
        slot().give_back_when_they_go(self.0, |since| {
            let did = crate::person::did();
            did.clicked.max(did.switched).is_some_and(|at| at > since)
        });
    }
}

/// The number of a picture or a file in [`slot`].
#[cfg(any(target_os = "macos", target_os = "windows"))]
struct Lent(u64);

#[cfg(any(target_os = "macos", target_os = "windows"))]
impl Loan for Lent {
    fn is_there(&self) -> bool {
        slot().is_there(self.0)
    }

    fn give_back(self: Box<Self>) {
        slot().give_back(self.0);
    }

    fn give_back_later(self: Box<Self>) {
        slot().give_back_later(self.0);
    }
}

/// What an app pastes.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(crate) enum What<'a> {
    /// A PNG.
    Picture(&'a [u8]),
    File(&'a Path),
}

/// Where a file goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    /// Where the system puts its own.
    Screenshots,
    Folder(Folder),
    /// It has to be there already.
    Path(PathBuf),
}

/// A file that is there now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub file: PathBuf,
    /// For the person: what it is called and where it is. Also if it is called otherwise than they wanted.
    pub told: String,
}

/// By the clock of the person: year, month, day, hour, minute, second.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn now() -> [i32; 6] {
    system::now()
}

/// `ending` is that of the file, such as "png". `replaces` only if the person said so. Otherwise the new one gets a number.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn save(
    bytes: &[u8],
    name: &str,
    ending: &str,
    place: &Where,
    replaces: bool,
) -> Result<Saved, Trouble> {
    save_in(bytes, name, ending, &folder_of(place)?, replaces)
}

/// Where this folder of the person is. Nothing if the system does not say.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn place_of(folder: Folder) -> Option<PathBuf> {
    system::folder(folder)
}

/// Where that is on this computer.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn folder_of(place: &Where) -> Result<PathBuf, Trouble> {
    let folder = match place {
        Where::Screenshots => system::screenshots(),
        Where::Folder(Folder::Trash) => None,
        Where::Folder(folder) => system::folder(*folder),
        Where::Path(path) => Some(path.clone()).filter(|it| it.is_absolute()),
    };
    folder.ok_or_else(|| Trouble::Failed(NO_FOLDER.into()))
}

#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
const NO_FOLDER: &str =
    "The system does not say where this folder is.\nSay “save it” to try again, or “copy it”.";

#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
fn save_in(
    bytes: &[u8],
    name: &str,
    ending: &str,
    folder: &Path,
    replaces: bool,
) -> Result<Saved, Trouble> {
    let beside = Beside::write(folder, bytes);
    let beside = beside.map_err(|why| Trouble::Failed(save::in_words(&why, &name_of(folder))))?;
    put(beside, name, ending, replaces)
}

/// For a file that is written somewhere else and takes long, such as a video: first under this name, and then [`put`] gives it its own.
/// If nothing can be written there, one hears that now and not at the end.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn beside(place: &Where) -> Result<Beside, Trouble> {
    let folder = folder_of(place)?;
    Beside::empty(&folder).map_err(|why| Trouble::Failed(save::in_words(&why, &name_of(&folder))))
}

#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(crate) fn put(
    beside: Beside,
    name: &str,
    ending: &str,
    replaces: bool,
) -> Result<Saved, Trouble> {
    let wished = save::name_for(name, ending);
    let place = name_of(beside.folder());
    let failed = |why| Trouble::Failed(save::in_words(&why, &place));
    let (file, is_kept) = match replaces {
        true => beside.put_over(&wished, ending),
        false => beside.put_new(&wished, ending).map(|file| (file, false)),
    }
    .map_err(failed)?;
    if ["png", "jpg", "jpeg"].contains(&ending) {
        screenshot::remember(file.clone(), Whose::Person);
    }
    let called = file.file_stem().unwrap_or_default().to_string_lossy();
    let mut told = format!("Saved as “{called}” in {place}");
    if is_kept {
        told +=
            &format!("\n“{wished}” is open in another app or protected, so it stayed as it was.");
    } else if called != wished {
        told += &format!("\n“{wished}” was there already.");
    }
    Ok(Saved { file, told })
}

/// One picture on one sheet, as large as it fits, on the printer that the person uses otherwise. Opens no window and asks nothing.
/// Gives back what to tell. After [`Trouble::Unclear`] the printer may have it, so never do it again without asking.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn print(png: &[u8], title: &str, signal: &Signal) -> Result<String, Trouble> {
    system::print(png, &title_for(title), signal)?;
    Ok("Sent to the printer".into())
}

/// Printing uses neither the mouse nor the keyboard, so it goes on while the person has them.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(crate) fn unless_stopped(signal: &Signal) -> Result<(), Trouble> {
    match signal.check() {
        Err(Trouble::Stopped) => Err(Trouble::Stopped),
        _ => Ok(()),
    }
}

/// It stands in the list of the printer, and some print it, too.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
fn title_for(wish: &str) -> String {
    const MOST: usize = 60;
    let title: String = visible(wish).chars().take(MOST).collect();
    match title.trim() {
        "" => "Picture".into(),
        title => title.into(),
    }
}

/// Into the trash of the system, never away for good. An error says why the file is still where it was. A copy of it stays in the
/// folder `beside`, because a system can keep openctrl out of its trash. Only the person may look into that folder.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn to_trash(file: &Path, beside: &Path) -> Result<Trashed, NotTrashed> {
    Trashed::put(file, beside, system::to_trash)
}

/// Opens the folder of this file where the system shows files, with the file chosen in it.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub fn show_in_folder(file: &Path) -> Result<(), Trouble> {
    let is_there = file.is_file() && system::show_in_folder(file);
    is_there.then_some(()).ok_or_else(|| {
        let why = "I could not show this file. Maybe somebody moved or deleted it.";
        Trouble::Failed(why.into())
    })
}

/// The same with a folder and everything in it, whatever that is.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn folder_to_trash(folder: &Path) -> Result<Trashed, NotTrashed> {
    Trashed::put_folder(folder, system::to_trash)
}

/// For the person. The whole path has their name in it, and nobody says it aloud.
pub(crate) fn name_of(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_a_stop_ends_what_needs_no_mouse() {
        let signal = Signal::default();
        assert_eq!(unless_stopped(&signal), Ok(()));
        signal.pause();
        assert_eq!(unless_stopped(&signal), Ok(()));
        signal.stop();
        assert_eq!(unless_stopped(&signal), Err(Trouble::Stopped));
    }

    #[test]
    fn the_list_of_the_printer_shows_one_short_line() {
        assert_eq!(title_for("Report\nfor\tSam"), "Report for Sam");
        assert_eq!(title_for(" "), "Picture");
        assert_eq!(title_for(&"ü".repeat(500)).chars().count(), 60);
    }

    #[test]
    fn the_person_hears_what_it_is_called() {
        let name = format!("openctrl-test-{}-keep-told", std::process::id());
        let folder = std::env::temp_dir().join(&name);
        fs::create_dir_all(&folder).unwrap();
        let save = |wish: &str, replaces| save_in(b"x", wish, "pdf", &folder, replaces).unwrap();
        assert_eq!(save("a/b", false).told, format!("Saved as “a-b” in {name}"));
        let second = save("a/b", false);
        assert_eq!(second.file, folder.join("a-b (2).pdf"));
        assert!(second.told.ends_with("“a-b” was there already."));
        assert_eq!(save("a-b.pdf", true).file, folder.join("a-b.pdf"));
        fs::remove_dir_all(&folder).unwrap();
        let gone = save_in(b"x", "a", "pdf", &folder, false);
        let Err(Trouble::Failed(why)) = gone else {
            panic!("{gone:?}");
        };
        assert!(why.contains("not there any more"), "{why}");
        assert!(!why.contains(std::path::MAIN_SEPARATOR), "{why}");
    }
}
