//! The requests that worked once, and the tasks that worked twice.

use super::deed::Deed;
use super::fixed::qualifies;
use super::record::Ending;
use super::request::Request;
use super::step::{Step, Way};
use crate::action::Action;
use crate::task::{Outcome, Report};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::{Duration, SystemTime};

/// Of each kind. The ones that were not used for the longest time make room.
pub(super) const MOST: usize = 100;

/// A file with another number was written by a version that may mean something else with the same words.
const VERSION: u32 = 1;

/// What openctrl can do without the AI. It holds what the person typed, so only they may read the file that it is kept in.
#[derive(Clone, Default)]
pub struct Memory {
    once: Vec<Task>,
    saved: Vec<Task>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    words: String,
    /// In seconds since 1970.
    used: u64,
    pub(super) way: Way,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    once: Vec<Task>,
    saved: Vec<Task>,
}

impl Task {
    /// The request, as the person wrote it.
    pub fn words(&self) -> &str {
        &self.words
    }

    pub fn steps(&self) -> usize {
        self.way.steps.len()
    }

    /// Without what openctrl has opened for it a moment ago.
    pub fn after_opening(&self, opened: &[Action]) -> Task {
        let mut task = self.clone();
        let is_open = |(step, action): &(&Step, &Action)| match (&step.deed, action) {
            (Deed::OpenApp(name), Action::OpenApp(open)) => name == open,
            (Deed::OpenUrl(address), Action::OpenUrl(open)) => address == open.as_str(),
            _ => false,
        };
        let steps = self.way.steps.iter().zip(opened);
        let done = steps.take_while(is_open).count();
        task.way.steps.drain(..done);
        task
    }

    /// Or saved, if it was not used since.
    pub fn last_used(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(self.used)
    }

    /// Also a file that somebody changed must not do what could not have been saved.
    fn is_sound(&self) -> bool {
        self.words == self.words.trim()
            && self.used <= u64::from(u32::MAX) * 2 // a time that the system can show
            && qualifies(&self.words, &Request::new(&self.words), &self.way)
    }
}

impl File {
    fn read(text: &str) -> Option<File> {
        let file = serde_json::from_str::<File>(text).ok();
        file.filter(|file| file.version == VERSION)
    }
}

impl Memory {
    /// Otherwise the file may be from a newer version.
    pub fn understands(file: &str) -> bool {
        File::read(file).is_some()
    }

    /// Whatever cannot be understood completely is an empty memory. Then the AI does it again, and nothing is lost but time.
    pub fn read(file: &str) -> Memory {
        let Some(file) = File::read(file) else {
            return Memory::default();
        };
        let sound = |tasks: Vec<Task>| {
            let sound = tasks.into_iter().filter(Task::is_sound);
            sound.take(MOST).collect()
        };
        Memory {
            once: sound(file.once),
            saved: sound(file.saved),
        }
    }

    pub fn write(&self) -> String {
        let file = File {
            version: VERSION,
            once: self.once.clone(),
            saved: self.saved.clone(),
        };
        serde_json::to_string(&file).expect("only text, numbers and lists")
    }

    /// After every task that the person typed into openctrl, however it ended. Never after one that a coding agent or a program
    /// asked for. Gives back whether anything is different now and has to be written.
    pub fn learn(&mut self, report: &Report, now: SystemTime) -> bool {
        let record = &report.record;
        let Some(words) = record.words() else {
            return false;
        };
        let now = now.duration_since(SystemTime::UNIX_EPOCH);
        let now = now.unwrap_or_default().as_secs();
        if matches!(report.outcome, Outcome::Stopped | Outcome::Refused) {
            return self.forget(words);
        }
        match record.ending {
            Ending::Corrected | Ending::Misfit => return self.forget(words),
            Ending::FromMemory => {
                let used = self.saved.iter_mut().find(|task| task.words == words);
                let known = used.is_some();
                if let Some(task) = used {
                    task.used = now;
                }
                self.saved.sort_by_key(|task| std::cmp::Reverse(task.used));
                return known;
            }
            // It can still go on.
            Ending::Open if report.rest.is_some() => return false,
            Ending::Open | Ending::ByAi => {}
        }
        let before = take(&mut self.once, words);
        let Some(way) = record.way() else {
            return before.is_some();
        };
        let both = before.and_then(|before| before.way.and(&way));
        let request = Request::new(words);
        let saved = both.filter(|way| qualifies(words, &request, way));
        let task = |way| Task {
            words: words.into(),
            used: now,
            way,
        };
        match saved {
            Some(way) => {
                take(&mut self.saved, words);
                keep(&mut self.saved, task(way));
            }
            None => keep(&mut self.once, task(way)),
        }
        true
    }

    /// The task for exactly these words. Only spaces around them do not count.
    pub fn find(&self, words: &str) -> Option<&Task> {
        self.saved.iter().find(|task| task.words == words.trim())
    }

    /// The saved ones for the settings, the newest first.
    pub fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.saved.iter()
    }

    /// Because the person deleted it, undid it, or wants it to be done afresh. Gives back whether there was anything.
    pub fn forget(&mut self, words: &str) -> bool {
        let words = words.trim();
        let once = take(&mut self.once, words).is_some();
        take(&mut self.saved, words).is_some() || once
    }

    pub fn forget_all(&mut self) {
        *self = Memory::default();
    }
}

fn take(tasks: &mut Vec<Task>, words: &str) -> Option<Task> {
    let place = tasks.iter().position(|task| task.words == words)?;
    Some(tasks.remove(place))
}

fn keep(tasks: &mut Vec<Task>, task: Task) {
    tasks.insert(0, task);
    tasks.truncate(MOST);
}

/// Without what the person typed.
impl fmt::Debug for Memory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Memory({} tasks)", self.saved.len())
    }
}

impl fmt::Debug for Task {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Task({} steps)", self.steps())
    }
}
