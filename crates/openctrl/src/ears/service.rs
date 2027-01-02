//! The speech service that the person chose, for whoever listens: its key, and what this computer can do without it.

use crate::services::Store;
use crate::speech_service;
use crate::voice::{Reach, Tell};
use crate::{home, models::Models};
use openctrl_cloud_speech::{Before, Recording, Service};
use openctrl_core::settings::{Speech, SpeechBy};
use openctrl_speech::{Installed, Language, Lost};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::thread;
use std::time::{Duration, Instant};

/// For the key. Usually it is there at once. But the system may ask the person first, and somebody has to hear "stop" meanwhile.
const KEY: Duration = Duration::from_secs(1);
const STILL_ASKS: &str =
    "Your computer asks whether openctrl may use your key. Please answer that first.";

/// Reads the key on a thread of its own. All copies are the same one.
#[derive(Clone, Default)]
pub struct Asks(Arc<AtomicBool>);

impl Asks {
    /// What `read` finds, if that is there within `limit`. If it comes later, `reach` hears that something has changed.
    fn soon<T: Send + 'static>(
        &self,
        limit: Duration,
        reach: &Reach,
        read: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        // One question on the screen is enough.
        if self.0.swap(true, Ordering::SeqCst) {
            return Err(STILL_ASKS.into());
        }
        let (tell, answer) = sync_channel(0);
        let (asks, late) = (self.0.clone(), reach.clone());
        let reads = thread::Builder::new().spawn(move || {
            let found = read();
            let is_there = found.is_ok();
            asks.store(false, Ordering::SeqCst);
            // Nobody has waited so long.
            if tell.send(found).is_err() && is_there {
                late.has_changed();
            }
        });
        if let Err(error) = reads {
            self.0.store(false, Ordering::SeqCst);
            return Err(format!("The key could not be read: {error}"));
        }
        answer
            .recv_timeout(limit)
            .unwrap_or_else(|_| Err(STILL_ASKS.into()))
    }
}

/// For one time of listening. The key may change meanwhile, because a task can take hours.
pub struct ByService {
    pub reach: Reach,
    folder: PathBuf,
    before: Before,
    asks: Asks,
    /// Commands come in English as well.
    translates: bool,
    now: Result<Option<Service>, String>,
    /// The changes of the settings that are in this.
    changes: u64,
}

impl ByService {
    /// Nothing if the person did not choose one.
    pub fn of(
        set: &Speech,
        folder: PathBuf,
        before: Before,
        (reach, asks): (Reach, Asks),
        translates: bool,
    ) -> Option<ByService> {
        if set.by != SpeechBy::Sarvam {
            return None;
        }
        let mut it = ByService {
            changes: reach.changes(),
            reach,
            folder,
            before,
            asks,
            translates,
            now: Ok(None),
        };
        it.reads(set.clone());
        Some(it)
    }

    fn reads(&mut self, set: Speech) {
        let read = move || speech_service::chosen(&set, &Store);
        let (before, translates) = (self.before.clone(), self.translates);
        let found = self.asks.soon(KEY, &self.reach, read);
        self.now = found.map(|service| {
            service.map(|service| Service {
                before,
                translates,
                ..service
            })
        });
        self.reach_knows();
    }

    fn reach_knows(&self) {
        match &self.now {
            Ok(Some(_)) => self.reach.has_key(),
            Ok(None) => self.reach.fails(Lost::NoKey, Instant::now()),
            Err(_) => self.reach.fails(Lost::KeyLocked, Instant::now()),
        }
    }

    pub fn has_key(&self) -> bool {
        matches!(self.now, Ok(Some(_)))
    }

    /// Why the system does not give the key away.
    pub fn locked_key(&self) -> Option<&str> {
        self.now.as_ref().err().map(String::as_str)
    }

    /// Nothing without a key.
    pub fn listen(&mut self, tell: Tell) -> Option<Recording> {
        let changes = self.reach.changes();
        if std::mem::replace(&mut self.changes, changes) != changes {
            let set = home::look(&self.folder).map(|settings| settings.speech);
            // Whoever chose another way meanwhile gets it with the next time of listening.
            if let Some(set) = set.filter(|set| set.by == SpeechBy::Sarvam) {
                self.reads(set);
            }
        }
        Some(self.now.as_ref().ok()?.as_ref()?.listen(tell))
    }

    /// What understands the person here, in the language that they speak most. `own` is the one of this computer.
    pub fn stands_in(
        &self,
        set: &Speech,
        models: &Models,
        own: Option<&'static Language>,
    ) -> Option<(Installed, &'static Language)> {
        let language = spoken(set, &self.before, own)?;
        Some((models.ready_for(language)?, language))
    }
}

/// Nothing if it is one that no model knows.
fn spoken(
    set: &Speech,
    before: &Before,
    own: Option<&'static Language>,
) -> Option<&'static Language> {
    match set.service_language.clone().or_else(|| before.code()) {
        Some(code) => Language::read(&code),
        None => own,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// For something that takes a moment, also on a slow computer.
    const SOON: Duration = Duration::from_secs(20);

    /// The system asks the person whether openctrl may have the key, and they do not see that for minutes.
    #[test]
    fn nobody_is_deaf_while_the_system_asks_about_the_key() {
        let (asks, reach) = (Asks::default(), Reach::default());
        reach.fails(Lost::KeyLocked, Instant::now());
        let (answers, answer) = channel::<Result<&str, String>>();
        let wait = Duration::from_millis(20);
        let read = move || answer.recv().unwrap_or(Err("never".into()));
        assert!(asks.soon(wait, &reach, read).is_err());
        let second = || -> Result<&str, String> { panic!("one question is enough") };
        assert!(asks.soon(wait, &reach, second).is_err());
        assert_eq!(reach.changes(), 0);
        answers.send(Ok("a key")).unwrap();
        let since = Instant::now();
        while reach.changes() == 0 {
            assert!(since.elapsed() < SOON, "nobody hears that it is there");
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(reach.why_not(Instant::now()), None, "it is tried now");
        assert_eq!(asks.soon(SOON, &reach, || Ok("a key")), Ok("a key"));
    }

    /// Then there is nothing new, and asking again would bring the same question again.
    #[test]
    fn a_no_that_comes_late_changes_nothing() {
        let (asks, reach) = (Asks::default(), Reach::default());
        let (answers, answer) = channel::<Result<&str, String>>();
        let read = move || answer.recv().unwrap_or(Err("never".into()));
        assert!(asks.soon(Duration::ZERO, &reach, read).is_err());
        answers.send(Err("no".into())).unwrap();
        let since = Instant::now();
        // It can ask again as soon as the answer is there.
        while asks.soon(SOON, &reach, || Ok(())).is_err() {
            assert!(since.elapsed() < SOON);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(reach.changes(), 0);
    }

    #[test]
    fn this_computer_stands_in_for_the_language_that_they_speak() {
        let english = Some(Language::english());
        let code = |set: &Speech, before: Option<&str>, own| {
            let before = Before::new(before.map(String::from));
            spoken(set, &before, own).map(|language| language.code)
        };
        let any = Speech::default();
        assert_eq!(code(&any, Some("ta-IN"), english), Some("ta-IN"));
        assert_eq!(code(&any, None, english), Some(Language::english().code));
        assert_eq!(code(&any, None, None), None);
        assert_eq!(
            code(&any, Some("sat-IN"), english),
            None,
            "no model knows it"
        );
        let set = Speech {
            service_language: Some("hi-IN".into()),
            ..Speech::default()
        };
        assert_eq!(code(&set, Some("ta-IN"), english), Some("hi-IN"));
    }
}
