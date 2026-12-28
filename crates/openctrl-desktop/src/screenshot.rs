//! Where the pictures go that the person asked for.

use openctrl_core::screen::Trouble;
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::Path;

#[cfg(any(target_os = "macos", target_os = "windows"))]
pub const NO_WINDOW: &str =
    "This app has no open window that I could take a picture of. Open it first.";

/// More with the same second in their name are a mistake.
const MOST: usize = 100;

/// One file for each, with the time in its name: year, month, day, hour, minute, second. Never replaces a file. Gives back the
/// name of the folder.
pub fn save(folder: &Path, time: &[i32; 6], pictures: &[Vec<u8>]) -> Result<String, Trouble> {
    let [year, month, day, hour, minute, second] = time;
    let name =
        format!("Screenshot {year}-{month:02}-{day:02} at {hour:02}.{minute:02}.{second:02}");
    let place = folder.file_name().unwrap_or(folder.as_os_str());
    let place = place.to_string_lossy().into_owned();
    let failed = || {
        Trouble::Failed(format!(
            "I could not save the picture in the folder {place}."
        ))
    };
    let mut names = (1..=MOST).map(|number| match number {
        1 => format!("{name}.png"),
        number => format!("{name} ({number}).png"),
    });
    for picture in pictures {
        let mut file = loop {
            let name = names.next().ok_or_else(failed)?;
            match File::create_new(folder.join(name)) {
                Err(why) if why.kind() == ErrorKind::AlreadyExists => {}
                file => break file.map_err(|_| failed())?,
            }
        };
        file.write_all(picture).map_err(|_| failed())?;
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
        assert_eq!(save(&folder, &time, &two), Ok(name.clone()));
        assert_eq!(save(&folder, &time, &[b"later".to_vec()]), Ok(name));
        let read = |name: &str| fs::read(folder.join(name)).unwrap();
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34.png"), b"left");
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34 (2).png"), b"right");
        assert_eq!(read("Screenshot 2026-12-09 at 01.04.34 (3).png"), b"later");
        fs::remove_dir_all(&folder).unwrap();
        let gone = save(&folder, &time, &two);
        assert!(matches!(gone, Err(Trouble::Failed(_))), "{gone:?}");
    }
}
