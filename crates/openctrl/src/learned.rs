//! Keeps what openctrl can do again without the AI in a file. It holds what the person typed, so nobody else may read it.

use crate::home;
use jiff::Zoned;
use openctrl_core::learned::{Memory, Task};
use openctrl_core::task::Report;
use openctrl_ui::SavedTask;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;
use std::{fs, io};

pub struct Learned {
    file: PathBuf,
}

/// What this version did not understand.
const KEPT: &str = "learned-kept.json";

/// The settings window and a task that ends can want to change the file at the same moment.
static CHANGING: Mutex<()> = Mutex::new(());

impl Learned {
    pub fn new(folder: &Path) -> Learned {
        Learned {
            file: folder.join("learned.json"),
        }
    }

    pub fn find(&self, words: &str) -> Option<Task> {
        self.read().find(words).cloned()
    }

    pub fn learn(&self, report: &Report) {
        // If the disk is full, the AI does it again next time.
        let _ = self.change(|memory| memory.learn(report, SystemTime::now()));
    }

    /// Last used first.
    pub fn list(&self) -> Vec<SavedTask> {
        let (memory, today) = (self.read(), Zoned::now());
        let task = |task: &Task| SavedTask {
            words: task.words().into(),
            about: about(task.steps(), task.last_used(), &today),
        };
        memory.tasks().map(task).collect()
    }

    /// The one with these words, or all of them.
    pub fn forget(&self, words: Option<&str>) -> io::Result<()> {
        if let Some(words) = words {
            return self.change(|memory| memory.forget(words));
        }
        let _alone = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        delete(&self.file.with_file_name(KEPT))?;
        delete(&self.file)
    }

    /// Nothing there, or nothing that this version understands, is the same as nothing learned.
    fn read(&self) -> Memory {
        Memory::read(&fs::read_to_string(&self.file).unwrap_or_default())
    }

    fn change(&self, change: impl FnOnce(&mut Memory) -> bool) -> io::Result<()> {
        let _alone = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
        let text = match fs::read(&self.file) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            // It may be fine in a moment, so nothing takes its place.
            text => Some(String::from_utf8_lossy(&text?).into_owned()),
        };
        let mut memory = Memory::read(text.as_deref().unwrap_or_default());
        if change(&mut memory) {
            if text.is_some_and(|text| !Memory::understands(&text)) {
                fs::rename(&self.file, self.file.with_file_name(KEPT))?;
            }
            home::replace(&self.file, &memory.write())?;
        }
        Ok(())
    }
}

fn delete(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Such as "3 steps. Last used yesterday."
fn about(steps: usize, used: SystemTime, now: &Zoned) -> String {
    let steps = match steps {
        1 => "1 step".into(),
        steps => format!("{steps} steps"),
    };
    let used = jiff::Timestamp::try_from(used).map(|used| used.to_zoned(now.time_zone().clone()));
    let days = used.ok().and_then(|used| {
        let between = now.date().since(used.date()).ok()?;
        Some(between.get_days())
    });
    let when = match days {
        Some(0) => "today".into(),
        Some(1) => "yesterday".into(),
        Some(days) if days > 1 => format!("{days} days ago"),
        // The clock was changed.
        _ => return format!("{steps}."),
    };
    format!("{steps}. Last used {when}.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn a_saved_task_says_how_long_it_is_and_when_it_was_used() {
        let now: Zoned = "2026-12-28T01:30:00[Asia/Kolkata]".parse().unwrap();
        let ago = |hours: u64| {
            let now = SystemTime::from(now.timestamp());
            now - Duration::from_secs(hours * 3600)
        };
        for (steps, hours, text) in [
            (1, 0, "1 step. Last used today."),
            (3, 2, "3 steps. Last used yesterday."),
            (3, 26, "3 steps. Last used 2 days ago."),
            (2, 24 * 90, "2 steps. Last used 90 days ago."),
        ] {
            assert_eq!(about(steps, ago(hours), &now), text);
        }
        let tomorrow = SystemTime::from(now.timestamp()) + Duration::from_secs(90_000);
        assert_eq!(about(2, tomorrow, &now), "2 steps.");
    }

    #[test]
    fn a_file_that_is_missing_or_damaged_is_an_empty_memory() {
        let folder = tempfile_folder("damaged");
        let learned = Learned::new(&folder);
        assert!(learned.list().is_empty());
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("learned.json"), "{ half a fi").unwrap();
        assert!(learned.list().is_empty());
        assert!(learned.find("Turn on the light").is_none());
        learned.forget(None).unwrap();
        assert!(learned.list().is_empty());
        fs::remove_dir_all(&folder).unwrap();
    }

    /// It may be from a newer version, and the person went back to this one for a while.
    #[test]
    fn a_file_that_is_not_understood_is_kept_until_everything_is_deleted() {
        let folder = tempfile_folder("newer");
        fs::create_dir_all(&folder).unwrap();
        let newer = r#"{"version": 99, "once": [], "saved": [], "more": 1}"#;
        fs::write(folder.join("learned.json"), newer).unwrap();
        let learned = Learned::new(&folder);
        let read = |name: &str| fs::read_to_string(folder.join(name)).ok();
        learned.change(|_| false).unwrap();
        assert_eq!(read("learned.json").as_deref(), Some(newer));
        assert_eq!(read(KEPT), None);
        learned.change(|_| true).unwrap();
        assert_ne!(read("learned.json").as_deref(), Some(newer));
        assert_eq!(read(KEPT).as_deref(), Some(newer));
        learned.change(|_| true).unwrap();
        assert_eq!(read(KEPT).as_deref(), Some(newer), "not with our own file");
        learned.forget(None).unwrap();
        assert_eq!(read(KEPT), None);
        fs::remove_dir_all(&folder).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_cannot_be_read_now_is_not_replaced() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile_folder("locked");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("learned.json");
        let rights = |mode| fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
        fs::write(&file, "all of it").unwrap();
        rights(0o000);
        assert!(Learned::new(&folder).change(|_| true).is_err());
        rights(0o600);
        assert_eq!(fs::read_to_string(&file).unwrap(), "all of it");
        fs::remove_dir_all(&folder).unwrap();
    }

    fn tempfile_folder(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "openctrl-test-{}-learned-{name}",
            std::process::id()
        ))
    }
}
