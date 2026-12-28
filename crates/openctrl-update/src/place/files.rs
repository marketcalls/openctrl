use std::path::{Path, PathBuf};
use std::{fs, io};

/// What was done so far, so that it can be undone.
#[derive(Debug, Default)]
pub struct WayBack {
    /// From where to where, in the order in which it happened.
    moved: Vec<(PathBuf, PathBuf)>,
}

#[cfg_attr(test, allow(dead_code))]
pub fn work(place: &Path) -> PathBuf {
    place.join(".update")
}

pub fn put_in(new: &Path, place: &Path, work: &Path) -> io::Result<WayBack> {
    let mut way_back = WayBack::default();
    let done = way_back.exchange(new, place, &work.join("old"));
    if let Err(error) = done {
        way_back.go()?;
        return Err(error);
    }
    Ok(way_back)
}

impl WayBack {
    /// Goes on after an error, so that as much as possible of the old version is there again.
    pub fn go(&self) -> io::Result<()> {
        let mut result = Ok(());
        for (from, to) in self.moved.iter().rev() {
            result = result.and(fs::rename(to, from));
        }
        result
    }

    /// Every file of the new version goes into `place`, and the one it replaces into `old`.
    fn exchange(&mut self, new: &Path, place: &Path, old: &Path) -> io::Result<()> {
        fs::create_dir_all(place)?;
        fs::create_dir_all(old)?;
        for entry in fs::read_dir(new)? {
            let entry = entry?;
            let (from, to) = (entry.path(), place.join(entry.file_name()));
            let kept = old.join(entry.file_name());
            if entry.file_type()?.is_dir() {
                self.exchange(&from, &to, &kept)?;
                continue;
            }
            if to.exists() {
                self.rename(to.clone(), kept)?;
            }
            self.rename(from, to)?;
        }
        Ok(())
    }

    fn rename(&mut self, from: PathBuf, to: PathBuf) -> io::Result<()> {
        fs::rename(&from, &to)?;
        self.moved.push((from, to));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(folder: &Path, files: &[(&str, &str)]) {
        for (name, text) in files {
            let file = folder.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
    }

    fn read(folder: &Path, name: &str) -> Option<String> {
        fs::read_to_string(folder.join(name)).ok()
    }

    #[test]
    fn changes_only_the_files_of_openctrl_and_can_undo_it() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("openctrl");
        let (work, new) = (place.join(".update"), place.join(".update/new"));
        write(
            &place,
            &[("openctrl.exe", "old"), ("remove.exe", "its own")],
        );
        write(&new, &[("openctrl.exe", "new"), ("parts/one.dll", "one")]);

        let way_back = put_in(&new, &place, &work).unwrap();
        assert_eq!(read(&place, "openctrl.exe").as_deref(), Some("new"));
        assert_eq!(read(&place, "parts/one.dll").as_deref(), Some("one"));
        assert_eq!(read(&place, "remove.exe").as_deref(), Some("its own"));

        way_back.go().unwrap();
        assert_eq!(read(&place, "openctrl.exe").as_deref(), Some("old"));
        assert_eq!(read(&place, "parts/one.dll"), None);
        assert_eq!(read(&place, "remove.exe").as_deref(), Some("its own"));
    }

    #[test]
    fn half_an_update_is_undone_at_once() {
        let folder = tempfile::tempdir().unwrap();
        let place = folder.path().join("openctrl");
        let (work, new) = (place.join(".update"), place.join(".update/new"));
        // The second file cannot be put in, because its folder is a file here.
        write(&place, &[("a.exe", "old"), ("parts", "a file")]);
        write(
            &new,
            &[("a.exe", "new"), ("parts/one.dll", "one"), ("z.exe", "new")],
        );
        assert!(put_in(&new, &place, &work).is_err());
        assert_eq!(read(&place, "a.exe").as_deref(), Some("old"));
        assert_eq!(read(&place, "parts").as_deref(), Some("a file"));
        assert_eq!(read(&place, "z.exe"), None);
    }
}
