//! What the windows need of the app, in memory, for tests. It writes down what it was asked for.

use super::*;
use gpui::{AppContext, Entity};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Default)]
pub struct FakeHome {
    pub first: Settings,
    /// Every time something was kept.
    pub kept: RefCell<Vec<Settings>>,
    /// What a task has changed since then.
    pub changed: RefCell<Option<Settings>>,
    /// The disk is full, for example.
    pub refuses: Cell<bool>,
    pub login: Cell<bool>,
    pub granted: Cell<[bool; 3]>,
    /// Like Windows.
    pub allows_everything: bool,
    pub asked: RefCell<Vec<usize>>,
    pub known: Vec<KnownApp>,
    /// What a service answers, by its name or address.
    pub answers: RefCell<HashMap<String, Connecting>>,
    /// Every key that was tried, with its service.
    pub tried: RefCell<Vec<(String, Option<String>)>>,
    pub forgot: RefCell<Vec<String>>,
    pub agent: RefCell<Option<String>>,
    pub saved: RefCell<Vec<SavedTask>>,
    pub speech: RefCell<SpeechNow>,
    /// What was asked for on the page about speech.
    pub about_speech: RefCell<Vec<&'static str>>,
    /// What the service for speech says about a key.
    pub refuses_speech_key: RefCell<Option<String>>,
    pub speech_keys: RefCell<Vec<String>>,
    pub costs: Cell<Costs>,
    pub fixed_effort: Cell<bool>,
    /// Whose sign-in was started.
    pub signed_in: RefCell<Vec<String>>,
    pub decision_keys: Arc<FakeKeys>,
}

/// The keys for decision models, in memory.
#[derive(Default)]
pub struct FakeKeys(Mutex<KeysNow>);

#[derive(Default)]
pub struct KeysNow {
    pub there: Vec<(KeyOf, String)>,
    /// The key store says nothing else.
    pub locked: Option<String>,
    /// What a company says about a new key.
    pub refuses: Option<String>,
    /// Every key that was tried, with where it was for.
    pub tried: Vec<(DecisionsFrom, String)>,
    /// Whose key was read, each time.
    pub read: Vec<KeyOf>,
    /// Why this source is not asked at the moment.
    pub trouble: Option<(DecisionsFrom, String)>,
}

impl FakeKeys {
    pub fn now(&self) -> MutexGuard<'_, KeysNow> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn open(&self) -> Result<MutexGuard<'_, KeysNow>, String> {
        let now = self.now();
        match &now.locked {
            Some(why) => Err(why.clone()),
            None => Ok(now),
        }
    }
}

impl DecisionKeys for FakeKeys {
    fn are_there(&self) -> Result<Vec<KeyOf>, String> {
        Ok(self.open()?.there.iter().map(|(whose, _)| *whose).collect())
    }

    fn end_of(&self, whose: KeyOf) -> Result<Option<String>, String> {
        let mut now = self.open()?;
        now.read.push(whose);
        let key = now.there.iter().find(|(other, _)| *other == whose);
        Ok(key.and_then(|(_, key)| Some(key.get(key.len().checked_sub(4)?..)?.into())))
    }

    fn trouble(&self, from: DecisionsFrom, _: Deciding) -> Option<String> {
        let trouble = self.now().trouble.clone();
        trouble
            .filter(|(whose, _)| *whose == from)
            .map(|(_, why)| why)
    }

    fn connect(&self, to: DecisionsFrom, key: &str) -> Result<(), String> {
        self.now().tried.push((to, key.into()));
        let mut now = self.open()?;
        if let Some(why) = &now.refuses {
            return Err(why.clone());
        }
        now.there.retain(|(other, _)| *other != to.key());
        now.there.push((to.key(), key.into()));
        Ok(())
    }
}

impl Default for SpeechNow {
    fn default() -> SpeechNow {
        let choice = |(id, name): (&str, &str)| Choice {
            id: id.into(),
            name: name.into(),
        };
        let languages = [
            ("en-US", "English"),
            ("fr-FR", "French"),
            ("hi-IN", "Hindi"),
        ];
        SpeechNow {
            model: SpeechModel::Missing {
                size: 463_945_051,
                here: 0,
            },
            larger: None,
            understands: Some(Understands {
                language: "English".into(),
                others: vec![],
                commands: Commands::All,
            }),
            license: "From a maker, under a license".into(),
            microphone_allowed: true,
            keys_allowed: true,
            keys: vec![HoldKey::RightCommand, HoldKey::RightAlt],
            microphones: [("inside", "Built-in"), ("cable", "Headset")]
                .map(choice)
                .into(),
            about_microphone: None,
            languages: languages.map(choice).into(),
            system_language: Some("English".into()),
            can_wake: true,
            service: SpeechService {
                has_key: false,
                languages: [("hi-IN", "Hindi"), ("ta-IN", "Tamil")].map(choice).into(),
            },
        }
    }
}

impl Home for FakeHome {
    fn settings(&self) -> (Settings, Option<String>) {
        (self.first.clone(), None)
    }

    fn newest(&self) -> Option<Settings> {
        self.changed.borrow().clone()
    }

    fn keep(&self, settings: &Settings) -> Result<(), String> {
        if self.refuses.get() {
            return Err("The disk is full.".into());
        }
        self.kept.borrow_mut().push(settings.clone());
        self.changed.take(); // what is kept last is the newest
        Ok(())
    }

    fn opens_at_login(&self) -> bool {
        self.login.get()
    }

    fn open_at_login(&self, on: bool) -> Result<(), String> {
        if self.refuses.get() {
            return Err("The system does not allow it.".into());
        }
        self.login.set(on);
        Ok(())
    }

    fn permissions(&self) -> Vec<Permission> {
        let names = [
            "Control other apps",
            "Notice Esc and the mouse",
            "See the screen",
        ];
        let permission = |(name, granted): (&str, bool)| Permission {
            name: name.into(),
            reason: format!("Why: {name}"),
            granted,
            new_start: name == "See the screen",
        };
        let asked_for = if self.allows_everything {
            0
        } else {
            names.len()
        };
        names
            .into_iter()
            .zip(self.granted.get())
            .take(asked_for)
            .map(permission)
            .collect()
    }

    fn ask_for(&self, permission: usize) {
        self.asked.borrow_mut().push(permission);
    }

    fn apps(&self) -> Box<dyn FnOnce() -> Vec<KnownApp> + Send> {
        let known = self.known.clone();
        Box::new(move || known)
    }

    fn services(&self) -> Vec<Service> {
        let service = |(name, tested): (&str, bool)| Service {
            name: name.into(),
            tested,
            agent: name.starts_with("Agent").then(|| Agent {
                about: match name {
                    "Agent Three" => "It uses what you connected there.".into(),
                    _ => "It thinks for you.".into(),
                },
                on_a_plan: name != "Agent Three",
            }),
        };
        let services = [
            ("Agent One", true),
            ("Agent Two", true),
            ("Agent Three", true),
            ("Big AI", true),
            ("Router", false),
            ("Local", false),
        ];
        services.map(service).into()
    }

    fn find_services(&self, words: &str) -> Vec<String> {
        let others = ["Far AI", "Farther AI", "Quick AI Plus", "Quick AI"];
        let fits = |name: &&str| name.to_lowercase().contains(&words.to_lowercase());
        let found = others.into_iter().filter(fits);
        found
            .filter(|_| !words.is_empty())
            .map(Into::into)
            .collect()
    }

    fn more_services(&self) -> usize {
        3
    }

    fn connect(
        &self,
        to: ServiceAt,
        key: Option<String>,
    ) -> Box<dyn FnOnce() -> Connecting + Send> {
        let at = to.address.unwrap_or(to.name);
        let answer = self.answers.borrow().get(&at).cloned();
        let answer = answer.unwrap_or(Err(NotConnected::NoKey));
        self.tried.borrow_mut().push((at, key));
        Box::new(move || answer)
    }

    fn forget_key(&self, of: &ServiceAt) -> Result<(), String> {
        self.forgot.borrow_mut().push(of.name.clone());
        Ok(())
    }

    fn sign_in(&self, to: &ServiceAt) -> Box<dyn FnOnce() -> Result<(), String> + Send> {
        self.signed_in.borrow_mut().push(to.name.clone());
        let refuses = self.refuses.get();
        Box::new(move || match refuses {
            true => Err("There is no browser.".into()),
            false => Ok(()),
        })
    }

    fn spent_today(&self) -> f64 {
        0.416
    }

    fn costs(&self, _: &AiChoice) -> Costs {
        self.costs.get()
    }

    fn lets_choose_effort(&self, _: &AiChoice) -> bool {
        !self.fixed_effort.get()
    }

    fn decision_keys(&self) -> Arc<dyn DecisionKeys> {
        self.decision_keys.clone()
    }

    fn saved_tasks(&self) -> Vec<SavedTask> {
        self.saved.borrow().clone()
    }

    fn forget_task(&self, words: Option<&str>) -> Result<(), String> {
        if self.refuses.get() {
            return Err("The disk is full.".into());
        }
        let other = |task: &SavedTask| words.is_some_and(|words| task.words != words);
        self.saved.borrow_mut().retain(other);
        Ok(())
    }

    fn agents(&self) -> Vec<KnownAgent> {
        let agent = |name: &str| KnownAgent {
            name: name.into(),
            connects: Connects::Line(format!("{} add openctrl", name.to_lowercase())),
        };
        let other = KnownAgent {
            name: "Any other app".into(),
            connects: Connects::Setup("a setup with openctrl".into()),
        };
        vec![agent("Agent One"), agent("Agent Two"), other]
    }

    fn last_agent(&self) -> Option<String> {
        self.agent.borrow().clone()
    }

    fn speech(&self) -> Box<dyn FnOnce() -> SpeechNow + Send> {
        let now = self.speech.borrow().clone();
        Box::new(move || now)
    }

    fn load_speech(&self) {
        self.about_speech.borrow_mut().push("load");
        self.speech.borrow_mut().model = SpeechModel::Loading(0);
    }

    fn load_larger_speech(&self) {
        self.about_speech.borrow_mut().push("load the larger one");
        self.speech.borrow_mut().larger = Some(SpeechModel::Loading(0));
    }

    fn stop_loading_speech(&self) {
        self.about_speech.borrow_mut().push("stop");
        let size = 463_945_051;
        let here = size / 2;
        self.speech.borrow_mut().model = SpeechModel::Missing { size, here };
    }

    fn delete_speech(&self) {
        self.about_speech.borrow_mut().push("delete");
    }

    fn connect_speech(&self, key: String) -> Box<dyn FnOnce() -> Result<(), String> + Send> {
        self.speech_keys.borrow_mut().push(key);
        let refuses = self.refuses_speech_key.borrow().clone();
        self.speech.borrow_mut().service.has_key = refuses.is_none();
        Box::new(move || refuses.map_or(Ok(()), Err))
    }

    fn forget_speech_key(&self) -> Result<(), String> {
        self.speech.borrow_mut().service.has_key = false;
        Ok(())
    }

    fn ask_for_microphone(&self) {
        self.about_speech.borrow_mut().push("microphone");
    }

    fn ask_for_keys(&self) {
        self.about_speech.borrow_mut().push("keys");
    }
}

/// Another app uses these keys.
#[derive(Default)]
pub struct FakeShortcuts {
    pub taken: Option<Keys>,
    pub now: Rc<Cell<Option<Keys>>>,
}

impl Shortcuts for FakeShortcuts {
    fn choose(&mut self, keys: Keys) -> Result<(), ShortcutError> {
        if self.taken == Some(keys) {
            return Err(ShortcutError::Refused("in use".into()));
        }
        self.now.set(Some(keys));
        Ok(())
    }

    fn let_go(&mut self) {
        self.now.set(None);
    }
}

pub fn preferences(home: Rc<FakeHome>, cx: &mut gpui::App) -> Entity<Preferences> {
    cx.new(|_| Preferences::new(home, Box::new(FakeShortcuts::default())))
}
