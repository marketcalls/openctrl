//! Where the pictures go that the person asked for.

use crate::keep::{name_of, put_new};
use openctrl_core::safety::{Approved, Rules};
use openctrl_core::screen::{Look, Signal, Trouble};
use openctrl_core::taking::{Camera, Shot, screenshots};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub const NO_WINDOW: &str =
    "This app has no open window that I could take a picture of. Open it first.";

/// Who wanted a picture. One of a coding agent is a file, and no more than that: the person did not ask for it, so it is not in their
/// library and not what they mean with "the last one".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Person,
    #[cfg_attr(
        not(any(target_os = "macos", target_os = "windows", test)),
        allow(dead_code)
    )]
    Agent,
}

impl From<&Approved> for Whose {
    fn from(approved: &Approved) -> Whose {
        match approved.is_by_agent() {
            true => Whose::Agent,
            false => Whose::Person,
        }
    }
}

struct Last {
    of_person: Option<PathBuf>,
    of_agent: Option<PathBuf>,
}

/// Those that openctrl saved since it was started. To look through the folder for them, a Mac would ask the person whether openctrl
/// may do that.
static LAST: Mutex<Last> = Mutex::new(Last {
    of_person: None,
    of_agent: None,
});

/// An agent gets its own one. If it took none, it means the one of the person.
pub fn last(whose: Whose) -> Result<PathBuf, Trouble> {
    let last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let of_agent = last.of_agent.as_ref().filter(|_| whose == Whose::Agent);
    let last = of_agent.or(last.of_person.as_ref()).cloned();
    last.ok_or_else(|| Trouble::Failed("I have not taken a screenshot since I was started.".into()))
}

/// This one is the last one now.
pub fn remember(picture: PathBuf, whose: Whose) {
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    match whose {
        Whose::Person => last.of_person = Some(picture),
        Whose::Agent => last.of_agent = Some(picture),
    }
}

type Tells = dyn Fn(&Path, &[i32; 6]) + Send + Sync;

static TELLS: Mutex<Option<Arc<Tells>>> = Mutex::new(None);

/// From now on, `tells` hears of every screenshot that the person wanted as soon as its file is there, and when it was taken. They
/// wait for it, so it must not take long.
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
pub fn save(
    folder: &Path,
    time: &[i32; 6],
    pictures: &[Vec<u8>],
    whose: Whose,
) -> Result<String, Trouble> {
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
    if let Some(tells) = tells.filter(|_| whose == Whose::Person) {
        saved.iter().for_each(|file| tells(file, time));
    }
    // Of several displays, the first one is the main one.
    if let Some(first) = saved.into_iter().next() {
        remember(first, whose);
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
        let last = |whose| last(whose).map(|it| fs::read(it).unwrap());
        assert!(matches!(last(Whose::Person), Err(Trouble::Failed(_))));
        let save = |pictures: &[Vec<u8>]| save(&folder, &time, pictures, Whose::Person);
        let (send, told) = channel();
        on_screenshot(move |file, time| send.send((file.to_owned(), *time)).unwrap());
        assert_eq!(save(&two), Ok(name.clone()));
        assert_eq!(last(Whose::Person).unwrap(), b"left");
        assert_eq!(save(&[b"later".to_vec()]), Ok(name.clone()));
        assert_eq!(last(Whose::Person).unwrap(), b"later");
        let read = |name: &str| fs::read(folder.join(name)).unwrap();
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34.png"), b"left");
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34 (2).png"), b"right");
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34 (3).png"), b"later");
        // Each of them, also those of the other displays.
        for name in ["", " (2)", " (3)"] {
            let file = folder.join(format!("Screenshot 2026-12-09 at 01.04.34{name}.png"));
            assert_eq!(told.try_recv(), Ok((file, time)));
        }
        // The person did not ask for the one of an agent. So "my last picture" and the library are what they were.
        assert_eq!(last(Whose::Agent).unwrap(), b"later");
        let of_agent = [b"for the agent".to_vec()];
        let saved = super::save(&folder, &time, &of_agent, Whose::Agent);
        assert_eq!(saved, Ok(name));
        assert_eq!(
            read("Screenshot 2026-12-09 at 01.04.34 (4).png"),
            of_agent[0]
        );
        assert_eq!(last(Whose::Agent).unwrap(), of_agent[0]);
        assert_eq!(last(Whose::Person).unwrap(), b"later");
        assert!(told.try_recv().is_err());
        fs::remove_dir_all(&folder).unwrap();
        let gone = save(&two);
        assert!(matches!(gone, Err(Trouble::Failed(_))), "{gone:?}");
        assert!(told.try_recv().is_err(), "nothing was saved");
    }
}
