//! What a Mac has for finished pictures.

use openctrl_core::folder::Folder;
use std::path::PathBuf;

pub use super::clipboard::{Lent, copy_picture, copy_words, lend_instead, lend_picture};
pub use super::dials::now;
pub use super::trash::put as to_trash;

pub fn screenshots() -> Option<PathBuf> {
    Some(super::dials::folder())
}

pub fn folder(folder: Folder) -> Option<PathBuf> {
    std::env::home_dir().map(|home| super::folders::place(&home, folder))
}
