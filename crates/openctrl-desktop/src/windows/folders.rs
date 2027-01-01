//! The person's own folders. Windows itself knows where they are, also if somebody has moved one of them.

use super::apps::SHELL;
use super::show;
use super::system::Programs;
use openctrl_core::folder::Folder;
use openctrl_core::screen::{Signal, Trouble};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures,
    FOLDERID_Profile, FOLDERID_Videos, KF_FLAG_CREATE, SHGetKnownFolderPath,
};
use windows::core::GUID;

pub fn open(programs: &mut Programs, folder: Folder, signal: &Signal) -> Result<(), Trouble> {
    show::in_app(programs, None, Path::new(name(folder)), SHELL, signal)
}

/// Where it is on the disk. What was deleted has no folder of this kind.
pub fn place(folder: Folder) -> Option<PathBuf> {
    let id = match folder {
        Folder::Home => &FOLDERID_Profile,
        Folder::Desktop => &FOLDERID_Desktop,
        Folder::Documents => &FOLDERID_Documents,
        Folder::Downloads => &FOLDERID_Downloads,
        Folder::Pictures => &FOLDERID_Pictures,
        Folder::Music => &FOLDERID_Music,
        Folder::Videos => &FOLDERID_Videos,
        Folder::Trash => return None,
    };
    path(id).ok()
}

pub fn path(id: &GUID) -> windows::core::Result<PathBuf> {
    // SAFETY: Windows makes the text, and it is given back once.
    unsafe {
        let folder = SHGetKnownFolderPath(id, KF_FLAG_CREATE, None)?;
        let text = OsString::from_wide(folder.as_wide());
        CoTaskMemFree(Some(folder.0.cast()));
        Ok(PathBuf::from(text))
    }
}

fn name(folder: Folder) -> &'static str {
    match folder {
        Folder::Home => "shell:Profile",
        Folder::Desktop => "shell:Desktop",
        Folder::Documents => "shell:Personal",
        Folder::Downloads => "shell:Downloads",
        Folder::Pictures => "shell:My Pictures",
        Folder::Music => "shell:My Music",
        Folder::Videos => "shell:My Video",
        Folder::Trash => "shell:RecycleBinFolder",
    }
}
