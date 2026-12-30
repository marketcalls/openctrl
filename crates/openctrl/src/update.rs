//! Loads and installs new versions, and says in words for the person what went wrong.

use openctrl_core::Address;
use openctrl_desktop::apps;
use openctrl_ui::{Job, NewVersion, Updater};
use openctrl_update::{Installed, News, Previous, SYSTEM, Trouble, Version, Web, hand_over, start};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};
use std::{fs, io};

/// With this option the old version starts itself again after a new one did not run.
pub const FAILED: &str = "--update-failed";
/// With this option openctrl opens itself again, because the person has allowed something that counts only then. A new version can
/// stand in the place of the one that writes it, so no version may drop it.
pub const AGAIN: &str = "--again";
/// With this option openctrl starts itself again after a fault. No version may drop it either.
pub const FAULT: &str = "--after-fault";
/// Comes after one of the others. The old version writes it and the new one reads it, so no version may drop it.
pub const LISTENS: &str = "--listens";
/// Comes after `FAULT`: a task ran at that moment. No version may drop it either.
pub const WORKED: &str = "--worked";
const DOWNLOADS: &str = "https://github.com/marketcalls/openctrl/releases";
/// A little less than a day, or it would be a bit later every day.
const DAY: Duration = Duration::from_secs(23 * 60 * 60);

/// Belongs to the private key that signs releases. With another one, no installed app would accept an update.
const KEY: Option<&str> = Some("d3c3a839821e0cad2298c832d1669ff9aafa5c353fedc5e7222fb3051082f14d");
/// Only set while building, to try an update from one version to the next on one's own computer.
const TRY_KEY: Option<&str> = option_env!("OPENCTRL_TRY_KEY");

/// What the openctrl from a moment ago left for this start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Before {
    /// The new version did not run, so this is the old one again.
    pub failed: bool,
    /// The person spoke to the bar without a key.
    pub listened: bool,
    /// It is the same version once more.
    pub again: bool,
    /// It broke off.
    pub fault: bool,
    /// In the middle of a task.
    pub worked: bool,
}

pub struct Releases {
    /// Empty. It only says when openctrl looked last.
    looked: PathBuf,
    before: Before,
    found: Arc<Mutex<Option<News>>>,
    /// What was replaced a moment ago.
    replaced: Arc<Mutex<Option<(Installed, Previous)>>>,
}

impl Releases {
    pub fn new(folder: &Path, before: Before) -> Releases {
        Releases {
            looked: folder.join("looked-for-updates"),
            before,
            found: Arc::default(),
            replaced: Arc::default(),
        }
    }
}

impl Updater for Releases {
    fn version(&self) -> String {
        Version::own().to_string()
    }

    fn failed(&self) -> Option<String> {
        self.before.failed.then(|| words(Trouble::DidNotStart))
    }

    fn looked_today(&self) -> bool {
        looked_within(&self.looked, DAY)
    }

    fn look(&self) -> Job<Result<Option<NewVersion>, String>> {
        let (looked, found) = (self.looked.clone(), self.found.clone());
        Box::new(move || {
            let news = note_answer(&looked, look()).map_err(words)?;
            let new = news.as_ref().map(|news| NewVersion {
                version: news.version.to_string(),
                notes: news.notes.clone(),
            });
            *lock(&found) = news;
            Ok(new)
        })
    }

    fn install(&self, so_far: Box<dyn Fn(u8) + Send>) -> Job<Result<(), String>> {
        let (found, replaced) = (self.found.clone(), self.replaced.clone());
        Box::new(move || {
            let news = lock(&found)
                .clone()
                .ok_or(Trouble::Offline)
                .map_err(words)?;
            *lock(&replaced) = Some(install(&news, &*so_far).map_err(words)?);
            Ok(())
        })
    }

    fn comes_back(&self) -> bool {
        self.before.listened
    }

    fn open_again(&self, listens: bool) -> Job<bool> {
        Box::new(move || {
            let mut options = vec![AGAIN.as_ref()];
            options.extend(listens.then_some(OsStr::new(LISTENS)));
            let started = Installed::this().map(|this| start(this.place(), &options));
            if let Ok(Err(error)) = &started {
                eprintln!("openctrl could not open itself again: {error}");
            }
            matches!(started, Ok(Ok(())))
        })
    }

    fn was_opened_again(&self) -> bool {
        self.before.again
    }

    fn had_a_fault(&self) -> bool {
        self.before.fault
    }

    fn broke_off(&self) -> bool {
        self.before.fault && self.before.worked
    }

    fn hand_over(&self, listens: bool) -> Job<()> {
        let replaced = self.replaced.clone();
        Box::new(move || {
            let Some((installed, previous)) = lock(&replaced).take() else {
                return;
            };
            let more: &[&OsStr] = if listens { &[LISTENS.as_ref()] } else { &[] };
            let again = [&[FAILED.as_ref()], more].concat();
            if hand_over(&installed, previous, more).is_err()
                && let Err(error) = start(installed.place(), &again)
            {
                eprintln!("openctrl could not start itself again: {error}");
            }
        })
    }

    fn open_download_page(&self) {
        if let Some(Ok(address)) = Address::read(DOWNLOADS) {
            apps::visit(&address, |opened| {
                if let Err(problem) = opened {
                    eprintln!("openctrl could not open the download page: {problem}");
                }
            });
        }
    }
}

fn look() -> Result<Option<News>, Trouble> {
    let key = TRY_KEY.or(KEY).and_then(openctrl_update::key);
    let key = key.ok_or(Trouble::CannotReplace)?;
    if let Ok(installed) = Installed::this() {
        installed.tidy();
    }
    Web::new()?.look(&key, SYSTEM, Version::own())
}

fn install(news: &News, so_far: &dyn Fn(u8)) -> Result<(Installed, Previous), Trouble> {
    // First, or somebody would load a large file for nothing.
    let installed = Installed::this()?;
    let mut told = 0;
    let file = Web::new()?.load(news, &mut |bytes| {
        let percent = (bytes * 100 / news.size.max(1)).min(100) as u8;
        if percent > told {
            told = percent;
            so_far(percent);
        }
    })?;
    let previous = installed.replace(&file)?;
    Ok((installed, previous))
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn words(trouble: Trouble) -> String {
    let now = Version::own();
    match trouble {
        Trouble::Offline => format!(
            "openctrl could not load it. Is this computer online? Version {now} works as before."
        ),
        Trouble::Refused => format!(
            "The download page did not give it. Please try again later. Version {now} works as before."
        ),
        Trouble::Full => format!(
            "There is not enough room on the disk. Make some and try again. Version {now} works as before."
        ),
        Trouble::NotOurs => format!(
            "The file is not the one we signed, so I kept version {now}. It works as before."
        ),
        Trouble::CannotReplace => format!(
            "openctrl cannot replace itself here, but you can load the new version from the download page. Version {now} works as before."
        ),
        Trouble::DidNotStart => {
            format!("The new version did not start, so version {now} is back. It works as before.")
        }
    }
}

fn looked_within(file: &Path, time: Duration) -> bool {
    let age = |modified: SystemTime| modified.elapsed().ok();
    let modified = fs::metadata(file).and_then(|file| file.modified());
    // A time that is still to come has no age, so a wrong clock never stops the updates.
    modified.ok().and_then(age).is_some_and(|age| age < time)
}

/// Without internet, or while the page has a fault, there was no answer, so it looks again within the hour.
fn note_answer<T>(file: &Path, answer: Result<T, Trouble>) -> Result<T, Trouble> {
    if !matches!(answer, Err(Trouble::Offline | Trouble::Refused)) {
        let _ = note_look(file); // or it looks again a bit too early
    }
    answer
}

fn note_look(file: &Path) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(file, "")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a wrong digit no app could ever update itself.
    #[test]
    fn the_app_brings_a_key_that_can_check_an_update() {
        assert!(KEY.and_then(openctrl_update::key).is_some());
    }

    #[test]
    fn looks_only_once_a_day_even_after_a_new_start() {
        let folder = std::env::temp_dir().join(format!("openctrl-looked-{}", std::process::id()));
        let file = folder.join("looked-for-updates");
        assert!(!looked_within(&file, DAY), "it never looked");
        note_look(&file).unwrap();
        assert!(looked_within(&file, DAY));
        assert!(!looked_within(&file, Duration::ZERO), "that was yesterday");
        // A clock that was set back must not stop the updates.
        let later = SystemTime::now() + Duration::from_secs(1_000_000);
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(later)
            .unwrap();
        assert!(!looked_within(&file, DAY));
        fs::remove_dir_all(folder).unwrap();
    }

    /// Whoever opens the computer in a train every morning would otherwise never hear of a new version.
    #[test]
    fn a_look_without_internet_does_not_count() {
        let folder = std::env::temp_dir().join(format!("openctrl-offline-{}", std::process::id()));
        let file = folder.join("looked-for-updates");
        for none in [Trouble::Offline, Trouble::Refused] {
            let _ = note_answer::<()>(&file, Err(none));
            assert!(!looked_within(&file, DAY));
        }
        for answer in [Ok(()), Err(Trouble::NotOurs)] {
            let _ = fs::remove_file(&file);
            assert_eq!(note_answer(&file, answer), answer);
            assert!(looked_within(&file, DAY));
        }
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn every_trouble_says_that_openctrl_still_works() {
        let all = [
            Trouble::Offline,
            Trouble::NotOurs,
            Trouble::Refused,
            Trouble::Full,
            Trouble::CannotReplace,
            Trouble::DidNotStart,
        ];
        let all = all.map(words);
        for words in &all {
            assert!(words.contains(&Version::own().to_string()), "{words}");
            assert!(words.ends_with(" works as before."), "{words}");
        }
        assert!(all[1].contains("not the one we signed"));
    }
}
