//! What a Mac has for finished pictures.

use objc2_app_kit::{NSBitmapImageRep, NSWorkspace};
use objc2_foundation::{NSArray, NSData, NSURL};
use openctrl_core::folder::Folder;
use openctrl_core::screen::{Signal, Trouble};
use std::path::{Path, PathBuf};

pub use super::clipboard::{
    Lent, Number, copy_file, copy_picture, copy_words, lend, lend_for_paste, lend_instead,
    take_away, words_there,
};
pub use super::dials::now;
pub use super::trash::put as to_trash;

pub fn screenshots() -> Option<PathBuf> {
    Some(super::dials::folder())
}

pub fn folder(folder: Folder) -> Option<PathBuf> {
    std::env::home_dir().map(|home| super::folders::place(&home, folder))
}

pub fn show_in_folder(file: &Path) -> bool {
    let Some(url) = NSURL::from_file_path(file) else {
        return false;
    };
    NSWorkspace::sharedWorkspace()
        .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
    true
}

pub fn print(png: &[u8], title: &str, signal: &Signal) -> Result<(), Trouble> {
    let size = size(png)
        .ok_or_else(|| Trouble::Failed("This is no picture that can be printed.".into()))?;
    super::print::print(png, size, title, signal)
}

/// In pixels. Nothing if the system cannot read it.
fn size(png: &[u8]) -> Option<(u32, u32)> {
    let picture = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(png))?;
    let size = [picture.pixelsWide(), picture.pixelsHigh()].map(|it| u32::try_from(it).ok());
    Some((size[0]?, size[1]?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_picture_has_a_size() {
        assert_eq!(size(include_bytes!("clipboard/four.png")), Some((2, 2)));
        assert_eq!(size(b"no picture"), None);
        // So it never gets to the printer.
        assert!(print(b"no picture", "", &Signal::default()).is_err());
    }
}
