//! What a task needs, from this computer and from the person's settings.

use crate::clip;
use crate::decisions::{self, ByVoice, Health, OfTheSystem};
use crate::ending::{Problem, ai_failed, problem};
use crate::films::Films;
use crate::home;
use crate::job::{Service, Tools};
use crate::learned::Learned;
use crate::models::Models;
use crate::pictures::Store;
use crate::purse::Purse;
use crate::services;
use crate::slides::Slides;
use openctrl_core::ai::{AiTrouble, DecisionModel, Thought};
use openctrl_core::decisions::Deciding;
use openctrl_core::hearing::Hears;
use openctrl_core::insert::Loan;
use openctrl_core::learned::Task;
use openctrl_core::preset::Presets;
use openctrl_core::projects::Workshop;
use openctrl_core::safety::{Rules, Told};
use openctrl_core::screen::{Desktop, Running, Signal};
use openctrl_core::settings::{AiChoice, Settings, SpeechBy};
use openctrl_core::taking::{NotTaken, Take, Taken};
use openctrl_core::task::{Budget, Hands, Outcome, Report};
use openctrl_core::{AboutDeciding, AboutMode, Mode, Part, Way};
use openctrl_desktop::projects::Here;
use openctrl_desktop::stop::{StopProof, StopWatch};
use openctrl_desktop::{Press, apps, keep, keys, last_press, microphone, on_screenshot, taking};
use openctrl_drivers::{AgentKind, Connection, OwnAgent, Provider};
use openctrl_ui::{NotConnected, Pictures, ServiceAt};
use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub struct RealTools {
    folder: PathBuf,
    purse: Purse,
    learned: Learned,
    /// What understands speech on this computer. Without it, openctrl listens to no app.
    models: Option<Models>,
    pictures: Arc<Store>,
    films: Arc<Films>,
    slides: Arc<Slides>,
    /// Whether the services for decisions work.
    health: Arc<Health>,
    undo: decisions::Undo,
}

/// Both share the library and the trash, which lie in `folder`. `settings` is the folder with the settings.
fn kept_in(folder: &Path, settings: &Path) -> (Arc<Store>, Arc<Films>) {
    let pictures = Arc::new(Store::new(folder));
    let films = Arc::new(Films::new(settings, pictures.clone()));
    (pictures, films)
}

/// The newest of these pictures can stand on a slide.
fn slides_with(folder: &Path, pictures: &Arc<Store>) -> Arc<Slides> {
    Arc::new(Slides::new(folder, pictures.clone()))
}

impl RealTools {
    /// For the ears, which have to know when a recording begins.
    pub fn recorder(&self) -> Arc<Films> {
        self.films.clone()
    }

    pub fn new(folder: PathBuf) -> RealTools {
        let (pictures, films) = kept_in(&folder, &folder);
        RealTools {
            purse: Purse::new(&folder),
            learned: Learned::new(&folder),
            slides: slides_with(&folder, &pictures),
            pictures,
            films,
            folder,
            models: None,
            health: Health::shared(),
            undo: decisions::Undo::default(),
        }
    }

    /// The pictures and the videos of the person lie in this folder. Nothing may have asked for them before.
    pub fn with_pictures(self, folder: &Path) -> RealTools {
        let (pictures, films) = kept_in(folder, &self.folder);
        RealTools {
            slides: slides_with(&self.folder, &pictures),
            pictures,
            films,
            ..self
        }
    }

    /// From now on, every screenshot is in the library, too. It is saved already, so nobody waits for that.
    pub fn with_screenshots(self) -> RealTools {
        let pictures = self.pictures.clone();
        on_screenshot(move |file, time| {
            let (pictures, file, time) = (pictures.clone(), file.to_owned(), *time);
            let keeps = move || {
                // The person has their file, and heard that it is saved. That holds without the library, too.
                let _ = pictures.keep_saved(&file, time);
            };
            let _ = thread::Builder::new().spawn(keeps);
        });
        self
    }

    /// From now on, what openctrl keeps of a presentation goes soon after its file, also if nobody asks for one any more.
    pub fn with_tidy_slides(self) -> RealTools {
        self.slides.keeps_tidy();
        self
    }

    pub fn with_speech(self, models: Models) -> RealTools {
        RealTools {
            models: Some(models),
            ..self
        }
    }

    fn learns(&self) -> bool {
        self.settings().is_some_and(|settings| settings.learn)
    }

    /// Read again every time, so that a change counts from the next task on.
    fn settings(&self) -> Option<Settings> {
        let settings = home::look(&self.folder)?;
        #[cfg(feature = "benchmark")]
        let settings = crate::benchmark::as_wanted(settings);
        Some(settings)
    }
}

impl Tools for RealTools {
    fn watch(&self, signal: &Signal) -> Result<Box<dyn Any + Send>, Problem> {
        let watch = StopWatch::for_task(signal.clone()).map_err(|_| no_stop(None, None))?;
        match watch.prove(PROOF) {
            StopProof::Works => Ok(Box::new(watch)),
            proof => {
                let holder = who_hides_keys().filter(|_| proof == StopProof::SecureInput);
                Err(no_stop(Some(proof), holder.as_deref()))
            }
        }
    }

    fn last_press(&self) -> Press {
        last_press()
    }

    fn ai(&self) -> Result<Option<Service>, Problem> {
        let settings = self.settings().ok_or_else(unreadable)?;
        if let Some((kind, choice)) = own_agent(settings.ai.as_ref()) {
            let agent = services::own_agent(kind, choice, &self.folder);
            return Ok(Some(Arc::new(is_here(kind, agent)?)));
        }
        let connection = settings.ai.map(|choice| connection(&choice, keys::read));
        Ok(connection.transpose()?.map(|ai| Arc::new(ai) as Service))
    }

    fn warm_up(&self) {
        let settings = self.settings();
        if let Some(settings) = &settings {
            decisions::warm_up(settings, &services::Store, &self.health);
        }
        let choice = settings.and_then(|settings| settings.ai);
        if let Some((kind, choice)) = own_agent(choice.as_ref()) {
            if let Some(agent) = services::own_agent(kind, choice, &self.folder) {
                agent.warm_up();
            }
            return;
        }
        if let Some(provider) = choice.and_then(|it| to_warm_up(&it, keys::is_there)) {
            provider.warm_up();
        }
    }

    fn desktop(&self) -> Result<Box<dyn Desktop>, Problem> {
        Ok(desktop(&self.folder.join("asked-apps"), self.rules()?))
    }

    fn rules(&self) -> Result<Rules, Problem> {
        self.settings().map(rules).ok_or_else(unreadable)
    }

    fn workshop(&self) -> Option<Box<dyn Workshop>> {
        Here::new().map(|here| Box::new(here) as Box<dyn Workshop>)
    }

    fn slides(&self) -> Option<Arc<Slides>> {
        Some(self.slides.clone())
    }

    fn hears(&self) -> Option<Box<dyn Hears>> {
        clip::here(&self.settings()?, self.models.as_ref()?)
    }

    fn asks(&self) -> bool {
        self.settings().is_none_or(|settings| settings.asks)
    }

    fn agents(&self) -> bool {
        self.settings().is_some_and(|settings| settings.agents)
    }

    fn agents_may_use(&self) -> Vec<String> {
        self.settings()
            .map_or(vec![], |settings| settings.messengers)
    }

    fn app_of(&self, process: u32) -> Option<Running> {
        apps::of_process(process)
    }

    fn call(&self) -> Option<Vec<String>> {
        let programs = microphone::who_records();
        let ids = programs
            .iter()
            .filter_map(|pid| Some(apps::of_process(*pid)?.id));
        (!programs.is_empty()).then(|| ids.collect())
    }

    fn budget(&self) -> Budget {
        budget(&self.settings().unwrap_or_default(), self.purse.today())
    }

    fn about_itself(&self) -> String {
        about_itself(&self.settings().unwrap_or_default(), self.purse.today())
    }

    fn which_ai(&self) -> String {
        which_ai(&self.settings().unwrap_or_default())
    }

    fn thinks(&self) -> Option<Thought> {
        self.settings()?.thinks
    }

    fn decides(&self) -> Deciding {
        self.settings().unwrap_or_default().decides
    }

    fn decisions(&self) -> Option<Arc<dyn DecisionModel>> {
        let (settings, spent) = (self.settings()?, self.purse.today());
        decisions::model(
            &settings,
            spent,
            &services::Store,
            &self.health,
            &decisions::service,
        )
    }

    fn news_of_decisions(&self, has_room: bool) -> Option<String> {
        decisions::news(&self.settings()?, &services::Store, &self.health, has_room)
    }

    fn may_mean(&self, about: AboutDeciding) -> bool {
        let set = self.settings().unwrap_or_default();
        decisions::may_mean(about, &set, &services::Store)
    }

    fn decide(&self, about: AboutDeciding, signal: &Signal) -> Result<Outcome, Problem> {
        let set = self.settings().ok_or_else(unreadable)?;
        let by_voice = ByVoice {
            folder: &self.folder,
            which_ai: which_ai(&set),
            set,
            spent_today: self.purse.today(),
            keys: &services::Store,
            health: &self.health,
            tries: &decisions::tries,
            undo: &self.undo,
        };
        let outcome = by_voice.does(about, &mut OfTheSystem::new(signal))?;
        self.warm_up();
        Ok(outcome)
    }

    fn think(&self, effort: Option<Thought>) -> Result<String, Problem> {
        let settings = self.settings().ok_or_else(unreadable)?;
        home::think(&self.folder, effort).map_err(|error| {
            let why = format!("Your settings could not be saved: {error}.");
            problem("I can’t change the effort", &why, None)
        })?;
        Ok(thinks_so_long(effort, settings.ai.as_ref()))
    }

    fn mode(&self, about: AboutMode) -> Result<Mode, Problem> {
        let settings = self.settings().ok_or_else(unreadable)?;
        let AboutMode::Set(mode) = about else {
            return Ok(settings.mode());
        };
        home::set_mode(&self.folder, mode).map_err(|error| {
            let why = format!("Your settings could not be saved: {error}.");
            problem("I can’t change the mode", &why, None)
        })?;
        Ok(mode)
    }

    fn think_with(&self, name: &str) -> Result<String, Problem> {
        let settings = self.settings().ok_or_else(unreadable)?;
        let folder = services::agents_folder(&self.folder);
        let kind = services::agent(name, None);
        let connected = match kind {
            Some(kind) => {
                let offers = |program: &Path| kind.offers(program, &folder);
                services::connect_agent(kind, services::program_of(kind), offers)
            }
            None => {
                let at = ServiceAt {
                    name: name.into(),
                    address: None,
                };
                services::connect(&at, None, &services::Store, &Provider::offers)
            }
        };
        let sign_in = || {
            let kind = kind.ok_or("Nobody signs in to this with a page.")?;
            let start = |program: &Path| kind.sign_in(program, &folder);
            services::sign_in(
                services::program_of(kind),
                start,
                openctrl_desktop::apps::visit,
            )
        };
        let connected = connected.map_err(|why| cannot_think_with(name, why, sign_in))?;
        let choice = services::choice(name, &settings, &connected).ok_or_else(|| {
            let why = "It does not say which models it has. Enter the name of one in the settings.";
            cannot_think_with(name, NotConnected::Failed(why.into()), || Ok(()))
        })?;
        home::think_with(&self.folder, choice).map_err(|error| {
            let why = format!("Your settings could not be saved: {error}.");
            cannot_think_with(name, NotConnected::Failed(why), || Ok(()))
        })?;
        self.warm_up();
        Ok(format!("I think with {name} now"))
    }

    fn spent(&self, dollars: f64) {
        self.purse.add(dollars);
    }

    fn learned(&self, words: &str) -> Option<Task> {
        self.learns().then(|| self.learned.find(words))?
    }

    fn learn(&self, report: &Report) {
        if self.learns() {
            self.learned.learn(report);
        }
    }

    fn pictures(&self) -> Arc<dyn Pictures> {
        self.pictures.clone()
    }

    fn films(&self) -> Arc<dyn openctrl_ui::Films> {
        self.films.clone()
    }

    fn take(
        &self,
        take: &Take,
        told: &Told,
        rules: &Rules,
        hands: &mut Hands,
    ) -> Result<Taken, NotTaken> {
        taking::take(take, told, rules, hands)
    }

    fn presets(&self) -> Presets {
        self.settings()
            .map_or_else(Presets::default, |settings| settings.presets)
    }

    fn keep_presets(&self, presets: Presets) -> Result<(), Problem> {
        home::keep_presets(&self.folder, presets).map_err(|error| {
            let why = format!("Your settings could not be saved: {error}.");
            problem("I can’t change your presets", &why, None)
        })
    }

    fn lend(&self, png: &[u8]) -> Result<Box<dyn Loan>, String> {
        keep::lend_picture(png)
    }

    fn lend_file(&self, file: &Path) -> Result<Box<dyn Loan>, String> {
        keep::lend_file(file)
    }

    fn forget(&self, words: &str) {
        // If the disk is full, it stays, and they can still delete it in the settings.
        let _ = self.learned.forget(Some(words));
    }
}

/// How long the test event for the stop keys may take.
pub const PROOF: Duration = Duration::from_millis(500);

/// The app for which the system hides all keys, if it tells.
pub fn who_hides_keys() -> Option<String> {
    #[cfg(target_os = "macos")]
    return openctrl_desktop::stop::who_hides_keys();
    #[cfg(not(target_os = "macos"))]
    None
}

/// Without the stop keys, nobody could end a task that goes wrong while its window is in the way.
fn no_stop(proof: Option<StopProof>, holder: Option<&str>) -> Problem {
    const UNSEEN: &str = "I could not notice when you press Esc";
    match (proof, cfg!(windows)) {
        (Some(StopProof::SecureInput), false) => {
            let place = holder.map_or("somewhere".into(), |app| format!("in {app}"));
            // Opening an app needs no stop keys, and it takes the keyboard away from the password.
            let text = "Until that is over, your Mac keeps all keys to itself, so pressing Esc twice could not stop me. Short \
                        commands still work: say or type \u{201c}open Notes\u{201d} to leave the password field, and ask me \
                        again.";
            problem(&format!("A password is being typed {place}"), text, None)
        }
        (Some(StopProof::SecureInput), true) => problem(
            "Windows waits for you",
            "While it asks for a permission or a password, it keeps all keys to itself, so pressing Esc twice could not stop me. \
             Answer it and ask me again.",
            None,
        ),
        (_, false) => problem(
            UNSEEN,
            "Pressing it twice has to stop me at any moment, so I do not start without that. Allow openctrl to notice the \
             keyboard, or start it again if that is on already.",
            Some(("Open the settings", Way::Settings(Part::Permissions))),
        ),
        (_, true) => problem(
            UNSEEN,
            "Pressing it twice has to stop me at any moment, so I do not start without that. An app that runs as administrator \
             may be in front. Short commands still work: say or type \u{201c}open Calculator\u{201d} to leave it, and ask me \
             again.",
            None,
        ),
    }
}

fn unreadable() -> Problem {
    problem(
        "I can’t read your settings",
        "They say which apps and sites I must stay out of. Please start openctrl again.",
        None,
    )
}

/// `notes` lists the apps that were asked to show their controls, so that this can be taken back after a crash. What `rules` hide is in
/// no picture of the whole screen.
pub fn desktop(notes: &Path, rules: Rules) -> Box<dyn Desktop> {
    #[cfg(target_os = "macos")]
    use openctrl_desktop::mac::Mac as ThisDesktop;
    #[cfg(target_os = "windows")]
    use openctrl_desktop::windows::Windows as ThisDesktop;
    Box::new(ThisDesktop::new(notes).with_rules(rules))
}

pub fn rules(settings: Settings) -> Rules {
    Rules {
        hidden: settings.hidden,
        agent: None,
    }
}

fn budget(settings: &Settings, spent_today: f64) -> Budget {
    let limit = match plan_pays(settings.ai.as_ref()) {
        true => None,
        false => settings.daily_limit,
    };
    Budget {
        per_day: limit.map_or(f64::INFINITY, |cents| f64::from(cents) / 100.0),
        spent_today,
    }
}

fn about_itself(settings: &Settings, spent_today: f64) -> String {
    let mut about = Vec::new();
    if let Some(ai) = &settings.ai {
        let whose = match &ai.address {
            Some(_) => "at an address that the person gave".into(),
            None => format!("of {}", ai.provider),
        };
        about.push(format!("You are the model {} {whose}.", ai.model));
        let tells = provider(ai).is_ok_and(|provider| provider.tells_cost(&ai.model));
        about.push(match settings.daily_limit {
            _ if plan_pays(Some(ai)) => {
                "The plan that the person has with it pays, so there is no price and no limit in openctrl.".into()
            }
            _ if !tells => "Nobody knows what it costs, except the service itself.".into(),
            Some(cents) => format!(
                "Until now openctrl used about ${spent_today:.2} of ${:.2} today. Before it goes over that, it tells the person.",
                f64::from(cents) / 100.0
            ),
            None => format!("Until now openctrl used about ${spent_today:.2} today, and there is no limit."),
        });
    }
    about.push(match settings.mode() {
        Mode::Yolo => {
            "openctrl is in YOLO mode, so it asks the person nothing before it acts. Only they can change that: they say “safe mode”, \
             or choose it in the settings."
                .into()
        }
        Mode::Safe => {
            "openctrl is in safe mode, so it asks the person once before it sends, pays, deletes or changes access. Only they can \
             change that: they say “YOLO mode”, or choose it in the settings."
                .into()
        }
    });
    about.push(match settings.speech.by {
        SpeechBy::ThisComputer => {
            "What the person says aloud is turned into text on this computer.".into()
        }
        SpeechBy::Sarvam => {
            "What the person says aloud goes to the speech service on the internet that they chose, and comes back as text."
                .into()
        }
    });
    // That one hears what it heard in version 0.3.
    if settings.decides != Deciding::AiOnlyAsBefore {
        about.push(HOW_IT_DECIDES.into());
    }
    about.join(" ")
}

/// Somebody can want another way in words that openctrl does not know. Then the AI can only tell them which ones it knows.
const HOW_IT_DECIDES: &str = "You cannot change how openctrl decides. The person does it with these words: \u{201c}use AI only\u{201d}, \
                              \u{201c}use AI only as before\u{201d}, \u{201c}use decisions first\u{201d}, \u{201c}use AI and decisions \
                              together\u{201d}, \u{201c}use sort first\u{201d} and \u{201c}take the decisions from Gemini\u{201d}.";

fn no_way(why: &str) -> Problem {
    let fix = Some(("Open the settings", Way::Settings(Part::Ai)));
    problem("I can’t reach your AI", why, fix)
}

fn thinks_so_long(effort: Option<Thought>, choice: Option<&AiChoice>) -> String {
    match (effort, choice) {
        (None, _) => "I decide the effort myself now".into(),
        (Some(_), Some(ai)) if !home::lets_choose_effort(ai) => {
            format!(
                "Kept, but {} doesn\u{2019}t let me choose the effort",
                ai.provider
            )
        }
        (Some(effort), _) => format!("The effort is {} now", effort.name().to_lowercase()),
    }
}

fn which_ai(settings: &Settings) -> String {
    let Some(choice) = &settings.ai else {
        return "I have no AI yet. If you have Claude Code, Codex, Antigravity or OpenCode, say for example \u{201c}use Claude \
                Code\u{201d}. For any other AI, enter its key in the settings."
            .into();
    };
    let (provider, model) = (&choice.provider, &choice.model);
    let which = match own_agent(Some(choice)) {
        Some((kind, _)) if kind.is_on_a_plan() => {
            format!("I think with {provider}, on the plan that you have. The model is {model}.")
        }
        Some(_) => format!(
            "I think with {provider}, and with the services that you connected there. The model is {model}."
        ),
        None => format!("I think with {provider}. The model is {model}."),
    };
    match settings.thinks {
        _ if !home::lets_choose_effort(choice) => which,
        Some(effort) => format!("{which} The effort is {}.", effort.name().to_lowercase()),
        None => format!("{which} I decide the effort myself."),
    }
}

/// Says what the person can do. If they can do it only in the browser, that opens at once, because they asked for this AI.
fn cannot_think_with(
    name: &str,
    why: NotConnected,
    sign_in: impl FnOnce() -> Result<(), String>,
) -> Problem {
    let settings = Some(("Open the settings", Way::Settings(Part::Ai)));
    let nobody = format!("Nobody is signed in to {name} yet");
    match why {
        NotConnected::NotInstalled => problem(
            &format!("{name} is not on this computer"),
            "Install it and sign in there. Then ask me again.",
            settings,
        ),
        NotConnected::NotSignedIn { starts: true } => match sign_in() {
            Ok(()) => problem(
                &nobody,
                "Its page opens in your browser. Sign in there, and then ask me again.",
                None,
            ),
            Err(why) => problem(&nobody, &why, settings),
        },
        NotConnected::NotSignedIn { starts: false } => problem(
            &nobody,
            &format!("Open {name} once and sign in there. Then ask me again."),
            None,
        ),
        NotConnected::NoKey => problem(
            &format!("There is no key for {name} yet"),
            "Enter it once in the settings.",
            settings,
        ),
        NotConnected::Failed(why) => {
            problem(&format!("I can\u{2019}t use {name} now"), &why, settings)
        }
    }
}

/// Whether the person's own agent thinks, and which one.
fn own_agent(choice: Option<&AiChoice>) -> Option<(AgentKind, &AiChoice)> {
    let choice = choice?;
    let kind = services::agent(&choice.provider, choice.address.as_deref())?;
    Some((kind, choice))
}

/// Then it costs nothing on top, whatever is used.
fn plan_pays(choice: Option<&AiChoice>) -> bool {
    own_agent(choice).is_some_and(|(kind, _)| kind.is_on_a_plan())
}

fn is_here(kind: AgentKind, agent: Option<OwnAgent>) -> Result<OwnAgent, Problem> {
    let name = kind.name();
    agent.ok_or_else(|| {
        no_way(&format!(
            "{name} is not on this computer any more. Install it again, or choose another AI."
        ))
    })
}

fn provider(choice: &AiChoice) -> Result<Provider, Problem> {
    match &choice.address {
        Some(address) => Provider::at(address).map_err(|bad| no_way(&bad.to_string())),
        None => Provider::known(&choice.provider).ok_or_else(|| {
            no_way("This version of openctrl does not know the service that you chose.")
        }),
    }
}

/// The service, if somebody could ask it now. The key itself is not needed yet.
fn to_warm_up(
    choice: &AiChoice,
    is_there: impl Fn(&str) -> Result<bool, String>,
) -> Option<Provider> {
    let provider = provider(choice).ok()?;
    let can_ask = !provider.needs_key() || is_there(&provider.whose_key()) == Ok(true);
    can_ask.then_some(provider)
}

/// `key` looks in the key store under a name.
fn connection(
    choice: &AiChoice,
    key: impl Fn(&str) -> Result<Option<String>, String>,
) -> Result<Connection, Problem> {
    let provider = provider(choice)?;
    let key = key(&provider.whose_key()).map_err(|why| no_way(&why))?;
    if key.is_none() && provider.needs_key() {
        return Err(ai_failed(AiTrouble::KeyMissing));
    }
    Ok(Connection::new(
        provider,
        &key.unwrap_or_default(),
        &choice.model,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::slides::Presenter;
    #[cfg(target_os = "macos")]
    use openctrl_core::{App, Meaning, understand};
    use openctrl_core::{Wish, can_only_be_about_deciding};
    use std::cell::{Cell, RefCell};

    /// Opens nothing and writes nothing.
    #[test]
    fn software_can_be_written_on_this_computer() {
        let tools = RealTools::new(std::env::temp_dir().join("openctrl-no-settings"));
        assert!(tools.workshop().is_some());
    }

    #[test]
    fn the_effort_is_kept_for_the_next_task() {
        let own = format!("openctrl-test-{}-tools-effort", std::process::id());
        let folder = std::env::temp_dir().join(own);
        let tools = RealTools::new(folder.join("openctrl"));
        assert_eq!(tools.thinks(), None);
        assert!(tools.think(Some(Thought::Most)).is_ok());
        let kept = tools.thinks();
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(kept, Some(Thought::Most));
    }

    /// Nobody has to switch it on. Until the first one, there is nothing on the disk.
    #[test]
    fn every_task_can_make_presentations() {
        let own = format!("openctrl-test-{}-tools-slides", std::process::id());
        let folder = std::env::temp_dir().join(own);
        let tools = RealTools::new(folder.clone());
        let (one, other) = (tools.slides().unwrap(), tools.slides().unwrap());
        assert!(Arc::ptr_eq(&one, &other), "it knows what was written last");
        assert!(one.begins(None).kept().is_empty() && !folder.exists());
    }

    /// The same tools, so nobody has to start openctrl again.
    #[test]
    fn the_way_to_decide_that_was_chosen_counts_from_the_next_task_on() {
        let own = format!("openctrl-test-{}-tools-decides", std::process::id());
        let folder = std::env::temp_dir().join(own);
        let tools = RealTools::new(folder.clone());
        let first = crate::job::computer(&tools).decides;
        std::fs::create_dir_all(&folder).unwrap();
        let chosen = r#"{"decides": "ai_only_as_before"}"#;
        std::fs::write(folder.join("settings.json"), chosen).unwrap();
        let then = crate::job::computer(&tools).decides;
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!((first, then), (Deciding::AiOnly, Deciding::AiOnlyAsBefore));
    }

    /// Only looks at what is there.
    #[test]
    fn nobody_listens_without_something_that_understands_speech() {
        let folder = std::env::temp_dir().join("openctrl-no-settings");
        assert!(RealTools::new(folder.clone()).hears().is_none());
        let store = openctrl_speech::Store::new(folder.join("no-models"));
        let tools = RealTools::new(folder).with_speech(Models::new(store));
        assert!(tools.hears().is_none());
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn whoever_cannot_start_a_task_hears_which_app_is_in_the_way_and_what_still_works() {
        let shown = |holder| {
            let problem = no_stop(Some(StopProof::SecureInput), holder);
            format!("{problem:?}")
        };
        let named = shown(Some("Page Reader"));
        assert!(named.contains("Page Reader"), "{named}");
        let nameless = shown(None);
        for text in [named, nameless] {
            assert!(text.contains("password"), "{text}");
            // The one it proposes has to work without the stop keys, so without AI.
            let command = text.split('\u{201c}').nth(1).unwrap();
            let command = command.split('\u{201d}').next().unwrap();
            let notes = App {
                name: "Notes".into(),
                path: "/System/Applications/Notes.app".into(),
            };
            let meant = understand(command, std::slice::from_ref(&notes));
            assert_eq!(meant, Meaning::Open(notes), "{command}");
        }
    }

    /// "How much have I spent today?" "Does my voice leave this computer?"
    #[test]
    fn an_ai_can_answer_questions_about_openctrl_itself() {
        let mut settings = Settings {
            ai: Some(AiChoice {
                model: "claude-haiku-5-5".into(),
                ..choice("Anthropic", None)
            }),
            daily_limit: Some(1000),
            ..Settings::default()
        };
        assert_eq!(
            about_itself(&settings, 0.416),
            format!(
                "You are the model claude-haiku-5-5 of Anthropic. Until now openctrl used about $0.42 of $10.00 today. Before it goes \
                 over that, it tells the person. openctrl is in YOLO mode, so it asks the person nothing before it acts. Only they can \
                 change that: they say “safe mode”, or choose it in the settings. What the person says aloud is turned into text on this \
                 computer. {HOW_IT_DECIDES}"
            )
        );
        for words in HOW_IT_DECIDES
            .split('\u{201c}')
            .skip(1)
            .filter_map(|it| it.split_once('\u{201d}'))
        {
            let wish = Wish::spoken(words.0, None);
            assert!(can_only_be_about_deciding(&wish), "{}", words.0);
        }
        settings.decides = Deciding::AiOnlyAsBefore;
        let text = about_itself(&settings, 0.416);
        assert!(text.ends_with("into text on this computer."), "{text}");
        settings.decides = Deciding::AiOnly;
        settings.daily_limit = None;
        settings.set_mode(Mode::Safe);
        let text = about_itself(&settings, 0.416);
        assert!(
            text.contains("asks the person once before it sends, pays, deletes or changes access"),
            "{text}"
        );
        assert!(
            text.contains("about $0.42 today, and there is no limit."),
            "{text}"
        );
        settings.ai = Some(choice("Mistral", None));
        settings.speech.by = SpeechBy::Sarvam;
        let text = about_itself(&settings, 0.0);
        assert!(text.contains("the model small of Mistral."), "{text}");
        assert!(
            text.contains("Nobody knows what it costs") && !text.contains('$'),
            "{text}"
        );
        assert!(
            text.contains("to the speech service on the internet"),
            "{text}"
        );
        assert!(!text.contains("on this computer"), "{text}");
        settings.ai = Some(choice("Claude Code", None));
        let text = about_itself(&settings, 0.0);
        assert!(
            text.contains("the model small of Claude Code. The plan"),
            "{text}"
        );
        assert!(
            !text.contains("Nobody knows") && !text.contains('$'),
            "{text}"
        );
        settings.ai = Some(choice("mine", Some("http://localhost:9000/v1")));
        let text = about_itself(&settings, 0.0);
        assert!(
            text.contains("the model small at an address that the person gave."),
            "{text}"
        );
        assert!(text.contains("$0.00 today"), "nobody pays for it: {text}");
    }

    fn choice(provider: &str, address: Option<&str>) -> AiChoice {
        AiChoice {
            provider: provider.into(),
            address: address.map(Into::into),
            model: "small".into(),
        }
    }

    /// Whether there is a connection, and under which names it looked for a key.
    fn try_with(choice: &AiChoice, key: Option<&str>) -> (Option<String>, Vec<String>) {
        let asked = RefCell::new(Vec::new());
        let found = connection(choice, |whose| {
            asked.borrow_mut().push(whose.to_string());
            Ok(key.map(Into::into))
        });
        let problem = found.err().map(|problem| format!("{problem:?}"));
        (problem, asked.into_inner())
    }

    /// The key of one service must never reach another one, whatever that one is called.
    #[test]
    fn a_key_belongs_to_the_address_that_it_was_entered_for() {
        let known = try_with(&choice("OpenRouter", None), Some("made-up"));
        assert_eq!(known, (None, vec!["https://openrouter.ai".into()]));
        let other = choice("OpenRouter", Some("https://ai.example/v1"));
        let other = try_with(&other, Some("made-up"));
        assert_eq!(other, (None, vec!["https://ai.example".into()]));
        let here = choice("", Some("http://localhost:8080/v1"));
        let here = try_with(&here, None);
        assert_eq!(here, (None, vec!["http://localhost:8080".into()]));
    }

    /// Most commands need no AI, and the system may ask the person before it gives a key away.
    #[test]
    fn the_line_opens_without_a_key_but_only_if_there_is_one() {
        let opens = |choice: &AiChoice, is_there: Result<bool, String>| {
            let provider = to_warm_up(choice, |whose| {
                assert_eq!(whose, "https://openrouter.ai");
                is_there.clone()
            });
            provider.is_some()
        };
        let service = choice("OpenRouter", None);
        assert!(opens(&service, Ok(true)));
        assert!(!opens(&service, Ok(false)));
        assert!(!opens(&service, Err("It is locked.".into())));
        assert!(!opens(&choice("Nobody", None), Ok(true)));
        let here = choice("", Some("http://localhost:8080/v1"));
        assert!(to_warm_up(&here, |_| Ok(false)).is_some());
    }

    #[test]
    fn what_is_missing_is_said_before_the_task_starts() {
        let missing = |choice, words: &str| {
            let (problem, _) = try_with(&choice, None);
            let problem = problem.expect("a problem");
            assert!(problem.contains(words), "{problem}");
            assert!(problem.contains("Settings(Ai)"), "{problem}");
        };
        missing(choice("OpenRouter", None), "key for your AI is missing");
        missing(choice("Nobody", None), "does not know");
        missing(choice("", Some("http://ai.example/v1")), "https://");
    }

    #[test]
    fn it_says_which_ai_it_uses() {
        let says = |ai, thinks| {
            which_ai(&Settings {
                ai,
                thinks,
                ..Settings::default()
            })
        };
        let own = says(Some(choice("Claude Code", None)), None);
        assert_eq!(
            own,
            "I think with Claude Code, on the plan that you have. The model is small. I decide the effort myself."
        );
        // Whether a plan pays there, only the person knows.
        let connected = says(Some(choice("OpenCode", None)), Some(Thought::Most));
        assert_eq!(
            connected,
            "I think with OpenCode, and with the services that you connected there. The model is small. The effort is max."
        );
        let paid = says(Some(choice("Anthropic", None)), Some(Thought::VeryMuch));
        assert_eq!(
            paid,
            "I think with Anthropic. The model is small. The effort is extra high."
        );
        let fixed = says(Some(choice("OpenRouter", None)), Some(Thought::Most));
        assert_eq!(fixed, "I think with OpenRouter. The model is small.");
        assert!(says(None, None).contains("say for example \u{201c}use Claude Code\u{201d}"));
    }

    #[test]
    fn it_says_how_long_it_thinks_from_now_on() {
        let (own, fixed) = (choice("Claude Code", None), choice("OpenRouter", None));
        for (effort, ai, says) in [
            (Some(Thought::Much), Some(&own), "The effort is high now"),
            (Some(Thought::Little), None, "The effort is low now"),
            (None, Some(&fixed), "I decide the effort myself now"),
            (
                Some(Thought::Much),
                Some(&fixed),
                "Kept, but OpenRouter doesn\u{2019}t let me choose the effort",
            ),
        ] {
            assert_eq!(thinks_so_long(effort, ai), says);
        }
    }

    #[test]
    fn what_is_missing_for_an_ai_is_said_and_a_sign_in_begins_at_once() {
        let started = Cell::new(0);
        let say = |why, can: Result<(), String>| {
            let sign_in = || {
                started.set(started.get() + 1);
                can
            };
            cannot_think_with("Codex", why, sign_in).words()
        };
        let starts = |starts| NotConnected::NotSignedIn { starts };
        assert!(
            say(NotConnected::NotInstalled, Ok(())).contains("is not on this computer. Install it")
        );
        assert!(say(NotConnected::NoKey, Ok(())).contains("There is no key for Codex yet"));
        assert!(say(starts(false), Ok(())).contains("Open Codex once"));
        assert!(say(NotConnected::Failed("It is odd.".into()), Ok(())).contains("It is odd."));
        assert_eq!(started.get(), 0);
        assert!(say(starts(true), Ok(())).contains("opens in your browser"));
        assert!(
            say(starts(true), Err("There is no browser.".into())).contains("There is no browser.")
        );
        assert_eq!(started.get(), 2);
    }

    #[test]
    fn an_agent_that_is_gone_is_a_problem_with_a_way_out() {
        let choice = choice("Codex", None);
        let (kind, chosen) = own_agent(Some(&choice)).unwrap();
        assert_eq!((kind, chosen), (AgentKind::Codex, &choice));
        let problem = format!("{:?}", is_here(kind, None).err().unwrap());
        assert!(
            problem.contains("Codex is not on this computer"),
            "{problem}"
        );
        assert!(problem.contains("Settings(Ai)"), "{problem}");
    }

    #[test]
    fn a_closed_key_store_is_no_missing_key() {
        let closed = connection(&choice("OpenRouter", None), |_| Err("It is locked.".into()));
        let problem = format!("{:?}", closed.err().unwrap());
        assert!(problem.contains("It is locked."), "{problem}");
    }

    #[test]
    fn rules_and_limits_are_the_ones_from_the_settings() {
        let settings = Settings {
            hidden: vec!["com.example.diary".into()],
            messengers: vec!["com.example.chat".into()],
            daily_limit: Some(250),
            ..Settings::default()
        };
        let limits = budget(&settings, 0.75);
        assert_eq!((limits.per_day, limits.spent_today), (2.5, 0.75));
        let rules = rules(settings);
        assert_eq!(rules.hidden, ["com.example.diary"]);
        assert!(rules.agent.is_none(), "chat apps are closed to a person");
        let unlimited = Settings {
            daily_limit: None,
            ..Settings::default()
        };
        let unlimited = budget(&unlimited, 100.0);
        assert!(unlimited.per_day > 1e9);
        // The plan pays for an agent. What a key has cost before on that day is no reason to ask.
        let in_plan = Settings {
            ai: Some(choice("Codex", None)),
            daily_limit: Some(250),
            ..Settings::default()
        };
        assert!(budget(&in_plan, 100.0).per_day > 1e9);
        assert!(about_itself(&in_plan, 0.0).contains("The plan that the person has with it pays"));
        // It may use a key of the person, and that costs money.
        let by_key = Settings {
            ai: Some(choice("OpenCode", None)),
            ..in_plan
        };
        assert_eq!(budget(&by_key, 0.75).per_day, 2.5);
        assert!(about_itself(&by_key, 0.0).contains("Nobody knows what it costs"));
    }
}
