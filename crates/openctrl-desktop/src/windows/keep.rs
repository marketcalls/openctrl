//! What Windows has for finished pictures.

use super::apps::with_com;
use openctrl_core::folder::Folder;
use std::path::{Path, PathBuf};
use std::thread;
use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
use windows::core::HSTRING;

pub use super::clipboard::{
    Lent, Number, copy_file, copy_picture, copy_words, lend, lend_for_paste, lend_instead,
    take_away, words_there,
};
pub use super::dials::now;
pub use super::print::print;
pub use super::trash::put as to_trash;

pub fn screenshots() -> Option<PathBuf> {
    super::dials::folder().ok()
}

pub fn folder(folder: Folder) -> Option<PathBuf> {
    super::folders::place(folder)
}

pub fn show_in_folder(file: &Path) -> bool {
    let file = HSTRING::from(file);
    // It needs a thread of its own kind, and nobody knows of which kind this one is.
    let shown = thread::spawn(move || {
        with_com(|| {
            // SAFETY: COM is ready on this thread, and the place of the file is freed once, after it was used.
            unsafe {
                let place = ILCreateFromPathW(&file);
                if place.is_null() {
                    return false;
                }
                // Without any items, it opens the folder above this place and chooses it there.
                let shown = SHOpenFolderAndSelectItems(place, None, 0);
                ILFree(Some(place));
                shown.is_ok()
            }
        })
    });
    shown.join().unwrap_or(false)
}
