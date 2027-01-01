//! Where the pictures go that the person asked for.

use crate::keep::{name_of, put_new};
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Look, Signal, Trouble};
use openctrl_core::taking::{Camera, Shot, screenshots};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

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

type Tells = dyn Fn(&Path, &[i32; 6]) + Send + Sync;

static TELLS: Mutex<Option<Arc<Tells>>> = Mutex::new(None);

/// From now on, `tells` hears of every screenshot as soon as its file is there, and when it was taken. The person waits for it, so it
/// must not take long.
pub fn on_screenshot(tells: impl Fn(&Path, &[i32; 6]) + Send + Sync + 'static) {
    *TELLS.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(tells));
}

/// The whole screen as PNGs: one of each display if they go `apart`, or one of all. Nobody has seen them before they are saved, so
/// what the rules keep out of pictures is not in them. `look` is that of the desktop.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub fn of_screen(
    apart: bool,
    rules: &Rules,
    signal: &Signal,
    camera: &mut dyn Camera,
    look: impl FnOnce() -> Result<Look, Trouble>,
) -> Result<Vec<Vec<u8>>, Trouble> {
    let shots = screenshots(apart, rules, signal, camera, look)?;
    let files: Option<Vec<_>> = shots.iter().map(Shot::to_png).collect();
    files.ok_or_else(|| Trouble::Failed("I could not make a file of the picture.".into()))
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
    let tells = TELLS.lock().unwrap_or_else(PoisonError::into_inner).clone();
    if let Some(tells) = tells {
        saved.iter().for_each(|file| tells(file, time));
    }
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
    use std::sync::mpsc::channel;

    #[test]
    fn every_picture_gets_a_file_of_its_own() {
        let name = format!("openctrl-test-{}-pictures", std::process::id());
        let folder = std::env::temp_dir().join(&name);
        fs::create_dir_all(&folder).unwrap();
        let time = [2026, 12, 9, 1, 4, 34];
        let two = [b"left".to_vec(), b"right".to_vec()];
        assert!(matches!(last(), Err(Trouble::Failed(_))));
        let (send, told) = channel();
        on_screenshot(move |file, time| send.send((file.to_owned(), *time)).unwrap());
        assert_eq!(save(&folder, &time, &two), Ok(name.clone()));
        assert_eq!(fs::read(last().unwrap()).unwrap(), b"left");
        assert_eq!(save(&folder, &time, &[b"later".to_vec()]), Ok(name));
        assert_eq!(fs::read(last().unwrap()).unwrap(), b"later");
        let read = |name: &str| fs::read(folder.join(name)).unwrap();
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34.png"), b"left");
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34 (2).png"), b"right");
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34 (3).png"), b"later");
        // Each of them, also those of the other displays.
        for name in ["", " (2)", " (3)"] {
            let file = folder.join(format!("Screenshot 2026-12-09 at 01.04.34{name}.png"));
            assert_eq!(told.try_recv(), Ok((file, time)));
        }
        fs::remove_dir_all(&folder).unwrap();
        let gone = save(&folder, &time, &two);
        assert!(matches!(gone, Err(Trouble::Failed(_))), "{gone:?}");
        assert!(told.try_recv().is_err(), "nothing was saved");
    }
}
