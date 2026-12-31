//! Where the programs of this computer are. Windows tells that to a program only when it starts. A coding agent that is installed while
//! openctrl runs can add a folder of its own, and would not be found until openctrl starts again.

use std::env;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStringExt;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW,
};
use windows::core::{PCWSTR, w};

/// For everybody at this computer, and for this person.
const PLACES: [(HKEY, PCWSTR); 2] = [
    (
        HKEY_LOCAL_MACHINE,
        w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment"),
    ),
    (HKEY_CURRENT_USER, w!("Environment")),
];

/// Adds the folders that have come since openctrl started.
pub fn look_again() {
    let known = env::var_os("PATH").unwrap_or_default();
    let now: Vec<_> = PLACES.iter().filter_map(|it| folders(*it)).collect();
    if let Some(path) = with_new(&known, &now) {
        // SAFETY: Windows allows this at any time, also while other threads read it.
        unsafe { env::set_var("PATH", path) };
    }
}

fn folders((root, place): (HKEY, PCWSTR)) -> Option<OsString> {
    let ask = |into: Option<&mut Vec<u16>>, size: &mut u32| {
        let into = into.map(|it| it.as_mut_ptr().cast());
        // SAFETY: writes at most `size` bytes to `into`, which has that many, and says how many there are.
        unsafe {
            RegGetValueW(
                root,
                place,
                w!("Path"),
                RRF_RT_REG_SZ,
                None,
                into,
                Some(size),
            )
        }
    };
    let mut size = 0;
    ask(None, &mut size).ok().ok()?;
    let mut text = vec![0; size as usize / 2 + 1];
    ask(Some(&mut text), &mut size).ok().ok()?;
    let length = text.iter().position(|it| *it == 0)?;
    Some(OsString::from_wide(&text[..length]))
}

/// Nothing if there is no new one. What was known stays, because whoever started openctrl may have added something.
fn with_new(known: &OsStr, now: &[OsString]) -> Option<OsString> {
    let mut all: Vec<_> = env::split_paths(known).collect();
    let before = all.len();
    for folder in now.iter().flat_map(|it| env::split_paths(it)) {
        let is_same = |it: &std::path::PathBuf| it.as_os_str().eq_ignore_ascii_case(&folder);
        if folder.is_absolute() && !all.iter().any(is_same) {
            all.push(folder);
        }
    }
    (all.len() > before).then(|| env::join_paths(all).ok())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_came_later_is_added_and_nothing_gets_lost() {
        let known = OsStr::new(r"C:\Windows;D:\mine");
        let now = [r"c:\windows;C:\Agent\bin", r"C:\Agent\bin;relative;D:\new"];
        let path = with_new(known, &now.map(OsString::from));
        let expected = r"C:\Windows;D:\mine;C:\Agent\bin;D:\new";
        assert_eq!(path.as_deref(), Some(OsStr::new(expected)));
        assert_eq!(with_new(known, &[OsString::from(r"D:\MINE")]), None);
    }

    #[test]
    fn windows_knows_folders_for_everybody() {
        let folders = folders(PLACES[0]).unwrap_or_default();
        let folders = folders.to_string_lossy().to_lowercase();
        // The variables in it are filled in.
        assert!(folders.contains(r":\windows\system32"), "{folders}");
    }
}
