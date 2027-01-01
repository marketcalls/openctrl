//! Where the pictures go that the person asked for.

use crate::keep::{name_of, put_new};
use openctrl_core::screen::Trouble;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub const NO_WINDOW: &str =
    "This app has no open window that I could take a picture of. Open it first.";

/// The last one that openctrl saved since it was started. To look through the folder for it, a Mac would ask the person whether
/// openctrl may do that.
static LAST: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn last() -> Result<PathBuf, Trouble> {
    let last = LAST.lock().unwrap_or_else(PoisonError::into_inner).clone();
    last.ok_or_else(|| Trouble::Failed("I have not taken a screenshot since I was started.".into()))
}

/// This one is the last one now.
pub fn remember(picture: PathBuf) {
    *LAST.lock().unwrap_or_else(PoisonError::into_inner) = Some(picture);
}

/// One file for each, with the time in its name: year, month, day, hour, minute, second. Never replaces a file. Gives back the
/// name of the folder.
pub fn save(folder: &Path, time: &[i32; 6], pictures: &[Vec<u8>]) -> Result<String, Trouble> {
    let [year, month, day, hour, minute, second] = time;
    let name =
        format!("Screenshot {year}-{month:02}-{day:02} at {hour:02}.{minute:02}.{second:02}");
    let place = name_of(folder);
    let put = |picture: &Vec<u8>| put_new(folder, &name, "png", picture);
    let saved: Result<Vec<_>, _> = pictures.iter().map(put).collect();
    let saved = saved.map_err(|_| {
        Trouble::Failed(format!(
            "I could not save the picture in the folder {place}."
        ))
    })?;
    // Of several displays, the first one is the main one.
    if let Some(first) = saved.into_iter().next() {
        remember(first);
    }
    Ok(place)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn every_picture_gets_a_file_of_its_own() {
        let name = format!("openctrl-test-{}-pictures", std::process::id());
        let folder = std::env::temp_dir().join(&name);
        fs::create_dir_all(&folder).unwrap();
        let time = [2026, 12, 9, 1, 4, 34];
        let two = [b"left".to_vec(), b"right".to_vec()];
        assert!(matches!(last(), Err(Trouble::Failed(_))));
        assert_eq!(save(&folder, &time, &two), Ok(name.clone()));
        assert_eq!(fs::read(last().unwrap()).unwrap(), b"left");
        assert_eq!(save(&folder, &time, &[b"later".to_vec()]), Ok(name));
        assert_eq!(fs::read(last().unwrap()).unwrap(), b"later");
        let read = |name: &str| fs::read(folder.join(name)).unwrap();
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34.png"), b"left");
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34 (2).png"), b"right");
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34 (3).png"), b"later");
        fs::remove_dir_all(&folder).unwrap();
        let gone = save(&folder, &time, &two);
        assert!(matches!(gone, Err(Trouble::Failed(_))), "{gone:?}");
    }
}
