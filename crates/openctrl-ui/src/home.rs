//! What the windows for settings and first start need from the app behind them.

use crate::panel;
use crate::shortcut::{self, ShortcutError, Shortcuts};
use crate::theme::Theme;
use gpui::{Context, EventEmitter, Window, WindowAppearance};
use openctrl_core::hold::HoldKey;
use openctrl_core::settings::{AiChoice, Appearance, Keys, Settings};
use std::rc::Rc;

pub trait Home {
    /// As they were kept, and what is wrong with them in words for the person, if anything is.
    fn settings(&self) -> (Settings, Option<String>);

    /// As they are kept now, because a yes during a task can change them, too. Nothing if they cannot be read.
    fn newest(&self) -> Option<Settings>;

    /// Keeps them for the next start too. Otherwise says why not, in words for the person.
    fn keep(&self, settings: &Settings) -> Result<(), String>;

    /// Asks the system, because the person can also change it there.
    fn opens_at_login(&self) -> bool;
    fn open_at_login(&self, on: bool) -> Result<(), String>;

    /// Everything that the person has to allow in the system. Nothing on a system that needs no such thing.
    fn permissions(&self) -> Vec<Permission>;
    /// Leads the person to where they can allow it.
    fn ask_for(&self, permission: usize);

    /// All apps on this computer. Takes a moment, so it is not called on the main thread.
    fn apps(&self) -> Box<dyn FnOnce() -> Vec<KnownApp> + Send>;

    /// The AI services that most people look for.
    fn services(&self) -> Vec<Service>;
    /// The names of others that these words can mean. Each can be connected like the ones above.
    fn find_services(&self, words: &str) -> Vec<String>;
    /// How many others there are.
    fn more_services(&self) -> usize;
    /// Asks the service for its models, with this key or with the one that was kept. That costs nothing, and only a key that works
    /// is kept, in the key store of the system. Takes a moment, so it is not called on the main thread.
    fn connect(&self, to: ServiceAt, key: Option<String>)
    -> Box<dyn FnOnce() -> Connecting + Send>;
    fn forget_key(&self, of: &ServiceAt) -> Result<(), String>;
    /// Starts the sign-in of an agent, which goes on in the browser. Only after [`NotConnected::NotSignedIn`] with `starts`.
    /// Takes a moment, so it is not called on the main thread.
    fn sign_in(&self, to: &ServiceAt) -> Box<dyn FnOnce() -> Result<(), String> + Send>;
    /// In dollars, by all tasks.
    fn spent_today(&self) -> f64;
    /// What openctrl learns about the costs of this AI.
    fn costs(&self, ai: &AiChoice) -> Costs;
    /// Whether it makes a difference how long the person wants this AI to think.
    fn lets_choose_effort(&self, ai: &AiChoice) -> bool;

    /// What can be done again without the AI, last used first.
    fn saved_tasks(&self) -> Vec<SavedTask>;
    /// The one with these words, or all of them.
    fn forget_task(&self, words: Option<&str>) -> Result<(), String>;

    /// The coding agents that openctrl knows, each with what connects it.
    fn agents(&self) -> Vec<KnownAgent>;
    /// The one that used openctrl last since it started, by the name that it gives itself.
    fn last_agent(&self) -> Option<String>;

    /// Asks the system about microphones, so it is not called on the main thread.
    fn speech(&self) -> Box<dyn FnOnce() -> SpeechNow + Send>;
    /// Loads what the chosen language needs, and goes on where it stopped before.
    fn load_speech(&self);
    /// The same with [`SpeechNow::larger`], which is used from then on.
    fn load_larger_speech(&self);
    /// Whichever of them it is.
    fn stop_loading_speech(&self);
    /// Everything that was loaded for any language.
    fn delete_speech(&self);
    /// Asks the service for speech whether it takes this key, and keeps it only then. If not, it says why. Not for the main thread.
    fn connect_speech(&self, key: String) -> Box<dyn FnOnce() -> Result<(), String> + Send>;
    fn forget_speech_key(&self) -> Result<(), String>;
    /// Leads the person to where they can allow it.
    fn ask_for_microphone(&self);
    /// The same for noticing that a key is held.
    fn ask_for_keys(&self);
}

/// What the page about speech shows, besides what is set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeechNow {
    pub model: SpeechModel,
    /// A larger one that can be loaded instead of it. Only [`SpeechModel::Missing`], [`SpeechModel::Loading`],
    /// [`SpeechModel::Unpacking`] or [`SpeechModel::Failed`].
    pub larger: Option<SpeechModel>,
    /// Nothing if openctrl does not know the language.
    pub understands: Option<Understands>,
    /// Who made the models, and under which terms people may use them.
    pub license: String,
    pub microphone_allowed: bool,
    /// Without it nobody notices that a key is held, so speaking does nothing at all.
    pub keys_allowed: bool,
    /// Those that can be held to speak into a field, the best one first.
    pub keys: Vec<HoldKey>,
    pub microphones: Vec<Choice>,
    pub about_microphone: Option<AboutMicrophone>,
    pub languages: Vec<Choice>,
    /// The name of the language of the system, if openctrl understands it.
    pub system_language: Option<String>,
    pub service: SpeechService,
    /// Something on this computer can wait for the name of openctrl.
    pub can_wake: bool,
}

/// What the page shows if a service turns the speech into text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeechService {
    pub has_key: bool,
    pub languages: Vec<Choice>,
}

/// What the person would not expect of the microphone that openctrl uses now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AboutMicrophone {
    /// The system uses a headset, and openctrl this one, so that the music stays good.
    InsteadOfHeadset(String),
    /// The music of the headset gets worse meanwhile.
    OnlyHeadset,
}

/// What is on this computer, or can be loaded, understands these languages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Understands {
    /// The one that counts now, such as "Hindi".
    pub language: String,
    /// The others that the same one knows, such as "English".
    pub others: Vec<String>,
    pub commands: Commands,
}

/// What openctrl can do in a language without an AI. A service translates, so there it is always everything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Commands {
    All,
    /// Open and close something, and the few words for a task, such as "stop".
    Few,
    Nothing,
}

/// What turns speech into text, for the chosen language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpeechModel {
    /// This build was made without what the language needs.
    Never,
    /// The language of the system is not one of those that openctrl understands.
    NoLanguage,
    /// In bytes, and what is here already from the last time.
    Missing { size: u64, here: u64 },
    /// In percent.
    Loading(u8),
    /// All of it is here and gets checked and unpacked.
    Unpacking,
    /// It was loaded.
    Ready,
    /// It came with openctrl, so nobody had to load it.
    BuiltIn {
        /// Something else was loaded, too, such as for another language.
        more: bool,
    },
    /// In words for the person.
    Failed(String),
    /// It still works, and this is why it is still here.
    NotDeleted(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// For the settings file.
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Service {
    pub name: String,
    /// With the real service, before this version was released.
    pub tested: bool,
    /// The person's own agent on this computer. It has its own sign-in, so it needs no key.
    pub agent: Option<Agent>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    /// What a person should know before they choose it: who pays, and who keeps what it is sent.
    pub about: String,
    /// Otherwise it may use something that costs money for every use.
    pub on_a_plan: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Costs {
    #[default]
    Known,
    /// Then openctrl cannot hold any limit.
    Unknown,
    /// The AI tells them only when it has finished, so openctrl may ask too late.
    Late,
    /// The plan that the person has with it anyway.
    InPlan,
}

/// One of the known services by its name, or any other by its address.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceAt {
    pub name: String,
    pub address: Option<String>,
}

pub type Connecting = Result<Connected, NotConnected>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Connected {
    /// Nothing if the service does not tell.
    pub models: Vec<Model>,
    /// Some model servers need none.
    pub has_key: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotConnected {
    /// Nobody has entered one yet.
    NoKey,
    /// The agent is not on this computer.
    NotInstalled,
    /// The agent is here, but nobody is signed in there. `starts` says whether openctrl may start that.
    NotSignedIn { starts: bool },
    /// In words for the person.
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    pub id: String,
    pub name: String,
    /// One of the few to choose from first.
    pub first: bool,
    /// Whether it can see pictures. Nothing if the service does not say.
    pub sees: Option<bool>,
    pub uses_tools: Option<bool>,
    /// In dollars for a million tokens, sent and received.
    pub price: Option<(f64, f64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedTask {
    /// As the person typed it.
    pub words: String,
    /// How long it is and when it was used, in words for the person.
    pub about: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownAgent {
    pub name: String,
    pub connects: Connects,
}

/// What the person copies to add the MCP server of openctrl to an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Connects {
    /// To paste into a terminal once.
    Line(String),
    /// To paste into the MCP settings of the app.
    Setup(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permission {
    pub name: String,
    pub reason: String,
    pub granted: bool,
    /// Whatever the person allows, the system goes on saying no until openctrl was opened again.
    pub new_start: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownApp {
    pub id: String,
    pub name: String,
    /// For encrypted mail or messages, so openctrl stays out until the person allows it.
    pub messenger: bool,
}

/// The settings as every part of the UI sees them. It hears about every change.
pub struct Preferences {
    home: Rc<dyn Home>,
    shortcuts: Box<dyn Shortcuts>,
    settings: Settings,
    problem: Option<String>,
    /// The permissions that the person went to allow since this start.
    asked_for: Vec<usize>,
    not_again: Option<&'static str>,
}

pub struct Changed;

impl EventEmitter<Changed> for Preferences {}

fn taken(keys: Keys) -> String {
    let name = shortcut::name(keys);
    format!("Another app uses {name}. Choose different keys.")
}

/// The person wants openctrl to open again, because a permission counts only then.
pub struct OpenAgain;

impl EventEmitter<OpenAgain> for Preferences {}

impl Preferences {
    pub fn new(home: Rc<dyn Home>, shortcuts: Box<dyn Shortcuts>) -> Preferences {
        let (settings, problem) = home.settings();
        panel::hide_from_others(settings.hides_from_others);
        Preferences {
            home,
            shortcuts,
            settings,
            problem,
            asked_for: Vec::new(),
            not_again: None,
        }
    }

    pub fn home(&self) -> &Rc<dyn Home> {
        &self.home
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// What openctrl learns about the costs of the chosen AI. As long as there is none, nothing costs anything.
    pub fn costs(&self) -> Costs {
        let ai = self.settings.ai.as_ref();
        ai.map_or(Costs::Known, |ai| self.home.costs(ai))
    }

    /// As long as there is no AI, nobody knows.
    pub fn lets_choose_effort(&self) -> bool {
        let ai = self.settings.ai.as_ref();
        ai.is_none_or(|ai| self.home.lets_choose_effort(ai))
    }

    /// What went wrong last with keeping or reading them.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Takes in what a yes during a task, a command or the person in the file changed.
    pub fn catch_up(&mut self, cx: &mut Context<Self>) {
        if self.take_in() {
            cx.emit(Changed);
            cx.notify();
        }
    }

    /// Whether anything is new.
    fn take_in(&mut self) -> bool {
        let newest = self.home.newest();
        let Some(mut newest) = newest.filter(|newest| *newest != self.settings) else {
            return false;
        };
        let (before, keys) = (self.settings.shortcut, newest.shortcut);
        if keys != before
            && let Err(ShortcutError::Refused(_)) = self.shortcuts.choose(keys)
        {
            self.problem = Some(taken(keys));
            newest.shortcut = before;
        }
        self.settings = newest;
        panel::hide_from_others(self.settings.hides_from_others);
        true
    }

    /// Nothing changes if it cannot be kept. Otherwise a person would rely on something that is gone after the next start.
    pub fn change(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        self.problem = None;
        self.take_in();
        let mut settings = self.settings.clone();
        change(&mut settings);
        match self.home.keep(&settings) {
            Ok(()) => {
                self.settings = settings;
                panel::hide_from_others(self.settings.hides_from_others);
            }
            Err(problem) => self.problem = Some(problem),
        }
        cx.emit(Changed);
        cx.notify();
    }

    /// When the app starts.
    pub fn use_shortcut(&mut self) -> Result<(), ShortcutError> {
        self.shortcuts.choose(self.settings.shortcut)
    }

    /// The one that openctrl has at first, whatever the person chose. It is not saved.
    pub fn use_usual_shortcut(&mut self) -> Result<(), ShortcutError> {
        self.shortcuts.choose(Keys::default())
    }

    pub fn choose_shortcut(&mut self, keys: Keys, cx: &mut Context<Self>) {
        let before = self.settings.shortcut;
        match self.shortcuts.choose(keys) {
            Ok(()) => {
                self.change(|settings| settings.shortcut = keys, cx);
                if self.settings.shortcut != keys {
                    let _ = self.shortcuts.choose(before); // it could not be kept
                }
            }
            Err(ShortcutError::Refused(_)) => {
                self.problem = Some(taken(keys));
                cx.emit(Changed);
                cx.notify();
            }
        }
    }

    /// A new version of openctrl is about to start and needs the keys.
    pub fn let_go_of_shortcut(&mut self) {
        self.shortcuts.let_go();
    }

    /// Leads the person to where they can allow it.
    pub fn ask_for(&mut self, permission: usize, cx: &mut Context<Self>) {
        self.home.ask_for(permission);
        self.asked_for.push(permission);
        cx.emit(Changed);
        cx.notify();
    }

    /// Whether the person may have allowed it already, and only a new start can tell.
    pub fn waits_for_new_start(&self, index: usize, permission: &Permission) -> bool {
        permission.new_start && !permission.granted && self.asked_for.contains(&index)
    }

    /// Why openctrl did not open again when the person wanted it, in words for them.
    pub fn not_again(&self) -> Option<&'static str> {
        self.not_again
    }

    pub fn set_not_again(&mut self, why: Option<&'static str>, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.not_again, why) != why {
            cx.emit(Changed);
            cx.notify();
        }
    }

    pub fn theme(&self, window: &Window) -> Theme {
        let dark = match self.settings.appearance {
            Appearance::Light => false,
            Appearance::Dark => true,
            Appearance::LikeSystem => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        };
        Theme::new(dark, panel::chosen_accent())
    }

    /// Nothing means all of them.
    pub fn forget_task(&mut self, words: Option<&str>, cx: &mut Context<Self>) {
        self.problem = self.home.forget_task(words).err();
        cx.emit(Changed);
        cx.notify();
    }

    pub fn open_at_login(&mut self, on: bool, cx: &mut Context<Self>) {
        self.problem = self.home.open_at_login(on).err();
        cx.emit(Changed);
        cx.notify();
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use gpui::{AppContext, Entity, TestAppContext};
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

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
            self.changed.borrow_mut().take()
        }

        fn keep(&self, settings: &Settings) -> Result<(), String> {
            if self.refuses.get() {
                return Err("The disk is full.".into());
            }
            self.kept.borrow_mut().push(settings.clone());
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

    /// Otherwise the next click in the settings would take it back.
    #[gpui::test]
    fn what_changed_somewhere_else_is_not_lost(cx: &mut TestAppContext) {
        let home = Rc::new(FakeHome::default());
        let preferences = cx.update(|cx| preferences(home.clone(), cx));
        let allowed = |one: &str| Settings {
            messengers: vec![one.into()],
            ..Settings::default()
        };
        *home.changed.borrow_mut() = Some(allowed("com.example.letters"));
        preferences.update(cx, |preferences, cx| {
            preferences.change(|settings| settings.learn = false, cx);
            assert_eq!(preferences.settings().messengers, ["com.example.letters"]);
            assert!(!preferences.settings().learn);
        });
        *home.changed.borrow_mut() = Some(allowed("com.example.chat"));
        preferences.update(cx, |preferences, cx| {
            preferences.catch_up(cx);
            assert_eq!(preferences.settings().messengers, ["com.example.chat"]);
        });
    }

    #[gpui::test]
    fn keys_that_cannot_be_kept_do_not_stay_in_use(cx: &mut TestAppContext) {
        let home = Rc::new(FakeHome::default());
        home.refuses.set(true);
        let shortcuts = FakeShortcuts::default();
        let now = shortcuts.now.clone();
        let preferences = cx.new(|_| Preferences::new(home, Box::new(shortcuts)));
        preferences.update(cx, |preferences, cx| {
            preferences.choose_shortcut(Keys::ShiftAltSpace, cx);
            assert_eq!(preferences.settings().shortcut, Keys::AltSpace);
            assert_eq!(preferences.problem(), Some("The disk is full."));
        });
        assert_eq!(now.get(), Some(Keys::AltSpace));
    }

    /// Somebody wrote them into the file.
    #[gpui::test]
    fn keys_from_the_file_count_at_once_if_they_are_free(cx: &mut TestAppContext) {
        let home = Rc::new(FakeHome::default());
        let shortcuts = FakeShortcuts {
            taken: Some(Keys::MainShiftSpace),
            ..FakeShortcuts::default()
        };
        let now = shortcuts.now.clone();
        now.set(Some(Keys::AltSpace));
        let known: Rc<dyn Home> = home.clone();
        let preferences = cx.new(|_| Preferences::new(known, Box::new(shortcuts)));
        let writes = |keys| {
            *home.changed.borrow_mut() = Some(Settings {
                shortcut: keys,
                ..Settings::default()
            });
        };
        preferences.update(cx, |preferences, cx| {
            writes(Keys::ShiftAltSpace);
            preferences.catch_up(cx);
            assert_eq!(now.get(), Some(Keys::ShiftAltSpace));
            assert_eq!(preferences.settings().shortcut, Keys::ShiftAltSpace);
            // Another app has these, so the ones before go on, and that is what the window says.
            writes(Keys::MainShiftSpace);
            preferences.catch_up(cx);
            assert_eq!(now.get(), Some(Keys::ShiftAltSpace));
            assert_eq!(preferences.settings().shortcut, Keys::ShiftAltSpace);
            assert!(preferences.problem().unwrap().contains("Another app uses"));
            writes(Keys::AltSpace);
            preferences.change(|settings| settings.learn = false, cx);
            assert_eq!(now.get(), Some(Keys::AltSpace));
            assert_eq!(home.kept.borrow()[0].shortcut, Keys::AltSpace);
            assert_eq!(preferences.problem(), None);
        });
    }

    #[gpui::test]
    fn whoever_measures_gets_the_usual_keys_and_the_settings_stay(cx: &mut TestAppContext) {
        let shortcuts = FakeShortcuts::default();
        let now = shortcuts.now.clone();
        let home = Rc::new(FakeHome::default());
        let preferences = cx.new(|_| Preferences::new(home, Box::new(shortcuts)));
        preferences.update(cx, |preferences, cx| {
            preferences.choose_shortcut(Keys::ShiftAltSpace, cx);
            assert!(preferences.use_usual_shortcut().is_ok());
            assert_eq!(preferences.settings().shortcut, Keys::ShiftAltSpace);
        });
        assert_eq!(now.get(), Some(Keys::AltSpace));
    }
}
