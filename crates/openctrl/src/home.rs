//! Keeps the settings in a file, and does what the settings window asks of the system.

use crate::decisions::{Health, InWindow};
use crate::learned::Learned;
use crate::purse::Purse;
use crate::services::{self, LastAgent, Store};
use crate::speech_page::{self, SpeechPage};
use crate::tools;
use openctrl_core::Mode;
use openctrl_core::ai::Thought;
use openctrl_core::decisions::{Deciding, DecisionsFrom};
use openctrl_core::preset::Presets;
use openctrl_core::settings::{AiChoice, Settings};
use openctrl_desktop::permissions;
use openctrl_drivers::{AgentKind, Provider};
use openctrl_ui::{
    Connecting, Costs, DecisionKeys, Films, Home, KnownAgent, KnownApp, Permission, SavedTask,
    Service, ServiceAt, SpeechNow,
};
use std::cell::Cell;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

/// What the settings window needs from the system.
pub trait Computer {
    fn opens_at_login(&self) -> bool;
    fn open_at_login(&self, on: bool) -> Result<(), String>;
    fn permissions(&self) -> Vec<Permission>;
    fn ask_for(&self, permission: usize);
    fn apps(&self) -> Box<dyn FnOnce() -> Vec<KnownApp> + Send>;
}

pub struct FileHome<C> {
    folder: PathBuf,
    /// There is a file with settings that nobody has read yet.
    unread: Cell<bool>,
    computer: C,
    last_agent: LastAgent,
    speech: SpeechPage,
    films: Arc<dyn Films>,
    agents: services::Here,
}

const FILE: &str = "settings.json";
/// What could not be read, in case the person wants to repair it.
const DAMAGED: &str = "settings-damaged.json";
const CHECK: &str = "Please check under Safety which apps and sites openctrl stays out of.";

impl<C: Computer> FileHome<C> {
    pub fn new(
        folder: PathBuf,
        computer: C,
        last_agent: LastAgent,
        speech: SpeechPage,
        films: Arc<dyn Films>,
    ) -> FileHome<C> {
        let agents = services::Here::default();
        agents.look(is_here);
        FileHome {
            folder,
            unread: Cell::new(false),
            computer,
            last_agent,
            speech,
            films,
            agents,
        }
    }
}

/// Also says what is wrong with them, in words for the person. That is said once, because the damaged file is moved away.
fn read(folder: &Path, unread: &Cell<bool>) -> (Settings, Option<String>) {
    let file = folder.join(FILE);
    let bytes = match read_patiently(&file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return (Settings::default(), None);
        }
        Err(error) => {
            unread.set(true);
            let problem = format!(
                "Your settings could not be read, so the first ones apply. {CHECK} ({error})"
            );
            return (Settings::default(), Some(problem));
        }
    };
    let (settings, lost) = Settings::read(&String::from_utf8_lossy(&bytes));
    if lost.is_empty() {
        return (settings, None);
    }
    let _ = write(folder, &settings);
    let mut problem =
        "Some of your settings were damaged and have their first value again.".to_string();
    if lost.iter().any(|name| protects(name)) {
        problem = format!("{problem} {CHECK}");
    }
    (settings, Some(problem))
}

/// On Windows, a program that looks for viruses can hold a file for a moment.
fn read_patiently(file: &Path) -> io::Result<Vec<u8>> {
    for _ in 0..3 {
        match fs::read(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                thread::sleep(Duration::from_millis(100));
            }
            read => return read,
        }
    }
    fs::read(file)
}

/// Only looks, for a task that is about to start. Nothing if it cannot tell what openctrl must stay out of.
pub fn look(folder: &Path) -> Option<Settings> {
    let text = match read_patiently(&folder.join(FILE)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Some(Settings::default()),
        read => read.ok()?,
    };
    let (settings, lost) = Settings::read(&String::from_utf8_lossy(&text));
    (!lost.iter().any(|name| protects(name))).then_some(settings)
}

fn protects(name: &str) -> bool {
    ["everything", "hidden"].contains(&name)
}

fn keep(
    folder: &Path,
    settings: &Settings,
    unread: &Cell<bool>,
    last_agent: &LastAgent,
    health: &Health,
) -> io::Result<()> {
    let before = look(folder);
    let had_agents = before.as_ref().is_some_and(|before| before.agents);
    if unread.take() {
        // Nobody knows what was in it, so it must not be lost. Moving it also works without the right to read it.
        let _ = fs::rename(folder.join(FILE), folder.join(DAMAGED));
    }
    write(folder, settings)?;
    if had_agents && !settings.agents {
        last_agent.is_switched_off();
    }
    // Whoever changes how openctrl decides wants to have it now, such as after adding credit. By voice it is the same.
    let chosen = |it: &Settings| (it.decides, it.decisions_from);
    if before.as_ref().map(chosen) != Some(chosen(settings)) {
        health.is_to_be_tried_again();
    }
    Ok(())
}

/// The person said that openctrl should use this AI from now on.
pub fn think_with(folder: &Path, ai: AiChoice) -> io::Result<()> {
    let mut settings = look_closely(folder)?;
    settings.think_with(ai);
    settings.ai_asked = true;
    write(folder, &settings)
}

/// How long the AI thinks from now on. Nothing means that openctrl decides.
pub fn think(folder: &Path, effort: Option<Thought>) -> io::Result<()> {
    let mut settings = look_closely(folder)?;
    settings.thinks = effort;
    write(folder, &settings)
}

/// Who decides from now on, and where a decision model is asked. No source means the first one with a key.
pub fn decide(folder: &Path, way: Deciding, from: Option<DecisionsFrom>) -> io::Result<()> {
    let mut settings = look_closely(folder)?;
    (settings.decides, settings.decisions_from) = (way, from);
    write(folder, &settings)
}

/// Whether openctrl asks from now on before it sends, pays, deletes or changes access.
pub fn set_mode(folder: &Path, mode: Mode) -> io::Result<()> {
    let mut settings = look_closely(folder)?;
    settings.set_mode(mode);
    write(folder, &settings)
}

/// The ways of taking a picture that have a name. These are all of them from now on.
pub fn keep_presets(folder: &Path, presets: Presets) -> io::Result<()> {
    let mut settings = look_closely(folder)?;
    settings.presets = presets;
    write(folder, &settings)
}

/// For a change by voice, where nobody sees the settings. A value that somebody wrote wrong must not be gone unnoticed.
fn look_closely(folder: &Path) -> io::Result<Settings> {
    let settings = look(folder).ok_or_else(|| io::Error::other("the settings cannot be read"))?;
    match lost(folder).first() {
        None => Ok(settings),
        Some(name) => Err(io::Error::other(format!(
            "“{name}” in the file is damaged. Start openctrl again, and it gets its first value"
        ))),
    }
}

/// The entries in the file that cannot be read.
fn lost(folder: &Path) -> Vec<String> {
    let text = fs::read(folder.join(FILE));
    text.map_or(vec![], |text| {
        Settings::read(&String::from_utf8_lossy(&text)).1
    })
}

/// A file with something damaged in it stays beside the new one.
fn write(folder: &Path, settings: &Settings) -> io::Result<()> {
    if !lost(folder).is_empty() {
        let _ = fs::copy(folder.join(FILE), folder.join(DAMAGED));
    }
    replace(&folder.join(FILE), &settings.write())
}

/// Writes a new file and puts it in place of the old one, so that there is always a complete one. Nobody else on this computer can
/// read it.
pub fn replace(file: &Path, text: &str) -> io::Result<()> {
    make_folder(file.parent().unwrap_or(Path::new("")))?;
    let new = file.with_extension("new");
    let mut next = only_for_the_person(&new)?;
    next.write_all(text.as_bytes())?;
    next.sync_all()?;
    drop(next);
    fs::rename(&new, file)
}

#[cfg(unix)]
fn make_folder(folder: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
}

#[cfg(unix)]
fn only_for_the_person(file: &Path) -> io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = fs::OpenOptions::new();
    options
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(file)
}

/// On Windows the folder of a person is closed to others anyway.
#[cfg(not(unix))]
fn make_folder(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)
}

#[cfg(not(unix))]
fn only_for_the_person(file: &Path) -> io::Result<fs::File> {
    fs::File::create(file)
}

impl<C: Computer> Home for FileHome<C> {
    fn settings(&self) -> (Settings, Option<String>) {
        read(&self.folder, &self.unread)
    }

    fn newest(&self) -> Option<Settings> {
        look(&self.folder)
    }

    fn keep(&self, settings: &Settings) -> Result<(), String> {
        let health = Health::shared();
        keep(
            &self.folder,
            settings,
            &self.unread,
            &self.last_agent,
            &health,
        )
        .map_err(|error| error.to_string())?;
        hides_in_recording(&*self.films, settings);
        self.speech.changed();
        Ok(())
    }

    fn opens_at_login(&self) -> bool {
        self.computer.opens_at_login()
    }

    fn open_at_login(&self, on: bool) -> Result<(), String> {
        self.computer.open_at_login(on)
    }

    fn permissions(&self) -> Vec<Permission> {
        self.computer.permissions()
    }

    fn ask_for(&self, permission: usize) {
        self.computer.ask_for(permission);
    }

    fn apps(&self) -> Box<dyn FnOnce() -> Vec<KnownApp> + Send> {
        self.computer.apps()
    }

    fn services(&self) -> Vec<Service> {
        let found = self.agents.found();
        // For the next time. Somebody may have installed one.
        self.agents.look(is_here);
        services::known(|kind| found.contains(&kind))
    }

    fn find_services(&self, words: &str) -> Vec<String> {
        let found = openctrl_drivers::find_services(words).into_iter();
        found.map(Into::into).collect()
    }

    fn more_services(&self) -> usize {
        openctrl_drivers::more_services()
    }

    fn connect(
        &self,
        to: ServiceAt,
        key: Option<String>,
    ) -> Box<dyn FnOnce() -> Connecting + Send> {
        if let Some(kind) = services::agent(&to.name, to.address.as_deref()) {
            let folder = services::agents_folder(&self.folder);
            let offers = move |program: &Path| kind.offers(program, &folder);
            return Box::new(move || {
                services::connect_agent(kind, services::program_of(kind), offers)
            });
        }
        Box::new(move || services::connect(&to, key, &Store, &Provider::offers))
    }

    fn sign_in(&self, to: &ServiceAt) -> Box<dyn FnOnce() -> Result<(), String> + Send> {
        let kind = services::agent(&to.name, to.address.as_deref());
        let folder = services::agents_folder(&self.folder);
        Box::new(move || {
            let kind = kind.ok_or("Nobody signs in to this with a page.")?;
            let start = |program: &Path| kind.sign_in(program, &folder);
            services::sign_in(
                services::program_of(kind),
                start,
                openctrl_desktop::apps::visit,
            )
        })
    }

    fn forget_key(&self, of: &ServiceAt) -> Result<(), String> {
        services::forget_key(of, &Store)
    }

    fn spent_today(&self) -> f64 {
        Purse::new(&self.folder).today()
    }

    fn costs(&self, ai: &AiChoice) -> Costs {
        costs(ai)
    }

    fn lets_choose_effort(&self, ai: &AiChoice) -> bool {
        lets_choose_effort(ai)
    }

    fn decision_keys(&self) -> Arc<dyn DecisionKeys> {
        Arc::new(InWindow)
    }

    fn saved_tasks(&self) -> Vec<SavedTask> {
        Learned::new(&self.folder).list()
    }

    fn forget_task(&self, words: Option<&str>) -> Result<(), String> {
        let forgotten = Learned::new(&self.folder).forget(words);
        forgotten.map_err(|error| error.to_string())
    }

    fn agents(&self) -> Vec<KnownAgent> {
        let helper = env::current_exe().map(|program| program.with_file_name(HELPER));
        helper
            .map(|helper| services::agents(&helper))
            .unwrap_or_default()
    }

    fn last_agent(&self) -> Option<String> {
        self.last_agent.name()
    }

    fn speech(&self) -> Box<dyn FnOnce() -> SpeechNow + Send> {
        let (page, folder) = (self.speech.clone(), self.folder.clone());
        Box::new(move || page.now(&look(&folder).unwrap_or_default().speech))
    }

    fn load_speech(&self) {
        let settings = look(&self.folder).unwrap_or_default();
        self.speech.load(&settings.speech);
    }

    fn load_larger_speech(&self) {
        let settings = look(&self.folder).unwrap_or_default();
        self.speech.load_larger(&settings.speech);
    }

    fn stop_loading_speech(&self) {
        self.speech.stop();
    }

    fn delete_speech(&self) {
        self.speech.delete();
    }

    fn connect_speech(&self, key: String) -> Box<dyn FnOnce() -> Result<(), String> + Send> {
        let page = self.speech.clone();
        Box::new(move || page.connect(&key))
    }

    fn forget_speech_key(&self) -> Result<(), String> {
        self.speech.forget_key()
    }

    fn ask_for_microphone(&self) {
        speech_page::ask_for_microphone();
    }

    fn ask_for_keys(&self) {
        if let Some(place) = place_of_keys() {
            self.computer.ask_for(place);
        }
    }
}

/// What the person hides from now on is not in the recording that runs either.
fn hides_in_recording(films: &dyn Films, settings: &Settings) {
    if let Some(film) = films.running() {
        film.set_rules(&tools::rules(settings.clone()));
    }
}

fn is_here(kind: AgentKind) -> bool {
    services::program_of(kind).is_some()
}

/// In the list of what a person has to allow.
fn place_of_keys() -> Option<usize> {
    let mut all = permissions::Permission::ALL.iter();
    all.position(|it| *it == permissions::Permission::WatchInput)
}

/// Of a service that openctrl does not know, nobody can say it either.
/// An agent may have models without this choice, but nobody knows that before it is started.
pub fn lets_choose_effort(ai: &AiChoice) -> bool {
    if services::agent(&ai.provider, ai.address.as_deref()).is_some() {
        return true;
    }
    provider(ai).is_some_and(|provider| provider.lets_choose_effort(&ai.model))
}

fn provider(ai: &AiChoice) -> Option<Provider> {
    match &ai.address {
        Some(address) => Provider::at(address).ok(),
        None => Provider::known(&ai.provider),
    }
}

fn costs(ai: &AiChoice) -> Costs {
    match services::agent(&ai.provider, ai.address.as_deref()) {
        Some(kind) if kind.is_on_a_plan() => return Costs::InPlan,
        Some(_) => return Costs::Late,
        None => {}
    }
    match provider(ai).is_some_and(|provider| provider.tells_cost(&ai.model)) {
        true => Costs::Known,
        false => Costs::Unknown,
    }
}

/// Next to this program in every package.
const HELPER: &str = if cfg!(windows) {
    "openctrl-agent.exe"
} else {
    "openctrl-agent"
};

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::films::tests::{Recorder, Running};
    use crate::job::Tools;
    use crate::tools::RealTools;
    use openctrl_core::ai::AiTrouble;
    use openctrl_core::film::{Record, What};
    use openctrl_core::preset::Way;
    use openctrl_core::settings::Appearance;

    /// Its own folder for every test, gone at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let folder = format!("openctrl-test-{}-{name}", std::process::id());
            Folder(std::env::temp_dir().join(folder).join("openctrl"))
        }

        fn file(&self, name: &str) -> String {
            fs::read_to_string(self.0.join(name)).unwrap_or_default()
        }

        fn put(&self, text: &str) {
            fs::create_dir_all(&self.0).unwrap();
            fs::write(self.0.join(FILE), text).unwrap();
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    /// As the settings window does it, in the same words.
    pub fn keeps(folder: &Path, settings: &Settings, health: &Health) {
        let (unread, last_agent) = (Cell::default(), LastAgent::default());
        keep(folder, settings, &unread, &last_agent, health).unwrap();
    }

    #[test]
    fn what_is_hidden_now_is_not_in_the_recording_that_runs() {
        let films = Recorder::default();
        let settings = Settings {
            hidden: vec!["com.example.diary".into()],
            ..Settings::default()
        };
        hides_in_recording(&films, &settings); // nothing records
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        *films.running.lock().unwrap() = Some(film.clone());
        hides_in_recording(&films, &settings);
        assert_eq!(film.told(), ["hide com.example.diary"]);
    }

    /// Without that, a source that ran out of credit would stay silent for an hour, whatever somebody clicks.
    #[test]
    fn a_source_that_rests_is_tried_again_when_somebody_chooses_in_the_window() {
        let chosen = |decides, decisions_from| Settings {
            decides,
            decisions_from,
            ..Settings::default()
        };
        let before = chosen(Deciding::DecisionsFirst, None);
        let other = Settings {
            daily_limit: Some(500),
            ..before.clone()
        };
        for (now, rests) in [
            (chosen(Deciding::Together, None), false),
            (
                chosen(Deciding::DecisionsFirst, Some(DecisionsFrom::Gemini)),
                false,
            ),
            (other, true),
        ] {
            let (folder, health) = (Folder::new("tried-again"), Health::default());
            keeps(&folder.0, &before, &health);
            health.failed(DecisionsFrom::Gemini, &AiTrouble::KeyRefused);
            keeps(&folder.0, &now, &health);
            assert_eq!(!health.at_rest().is_empty(), rests, "{now:?}");
        }
    }

    #[test]
    fn no_task_starts_without_knowing_what_is_hidden() {
        let folder = Folder::new("look");
        assert_eq!(
            look(&folder.0),
            Some(Settings::default()),
            "nothing set yet"
        );
        folder.put(&dark().write());
        assert_eq!(look(&folder.0), Some(dark()));
        folder.put(r#"{"hidden": ["example.org"], "appearance": 7}"#);
        assert_eq!(look(&folder.0).unwrap().hidden, ["example.org"]);
        let tools = RealTools::new(folder.0.clone());
        assert_eq!(tools.rules().ok().unwrap().hidden, ["example.org"]);
        for text in ["{", r#"{"hidden": 7}"#] {
            folder.put(text);
            assert_eq!(look(&folder.0), None);
            assert!(
                tools.rules().is_err(),
                "also for a command that needs no AI"
            );
            assert_eq!(folder.file(FILE), text, "it only looks");
        }
        fs::remove_file(folder.0.join(FILE)).unwrap();
        fs::create_dir(folder.0.join(FILE)).unwrap(); // there, but it cannot be read
        assert_eq!(look(&folder.0), None);
    }

    /// Whoever refused an agent can allow it again like that.
    #[test]
    fn switching_agents_off_is_noticed() {
        let folder = Folder::new("agents");
        let last = LastAgent::default();
        let set = |agents| {
            let settings = Settings { agents, ..dark() };
            keep(
                &folder.0,
                &settings,
                &Cell::default(),
                &last,
                &Health::default(),
            )
            .unwrap();
            last.times_off()
        };
        assert_eq!([false, true, true].map(set), [0, 0, 0]);
        assert_eq!([false, false, true, false].map(set), [1, 1, 1, 2]);
    }

    fn read(folder: &Path) -> (Settings, Option<String>) {
        super::read(folder, &Cell::default())
    }

    fn dark() -> Settings {
        Settings {
            appearance: Appearance::Dark,
            hidden: vec!["example.org".into()],
            ..Settings::default()
        }
    }

    #[test]
    fn settings_are_there_again_after_a_restart() {
        let folder = Folder::new("restart");
        assert_eq!(read(&folder.0), (Settings::default(), None));
        write(&folder.0, &dark()).unwrap();
        assert_eq!(read(&folder.0), (dark(), None));
        let files: Vec<_> = fs::read_dir(&folder.0).unwrap().collect();
        assert_eq!(files.len(), 1, "nothing else stays behind");
    }

    #[test]
    fn the_ai_that_was_chosen_by_voice_is_kept_with_everything_else() {
        let folder = Folder::new("by-voice");
        let ai = |provider: &str| AiChoice {
            provider: provider.into(),
            address: None,
            model: "small".into(),
        };
        let before = Settings {
            asks: false,
            ai: Some(ai("One")),
            ..Settings::default()
        };
        write(&folder.0, &before).unwrap();
        think_with(&folder.0, ai("Two")).unwrap();
        let after = look(&folder.0).unwrap();
        assert_eq!(
            (after.ai, after.ais_before),
            (Some(ai("Two")), vec![ai("One")])
        );
        assert!(after.ai_asked && !after.asks);
        // What cannot be read is not replaced.
        fs::write(folder.0.join(FILE), "{ broken").unwrap();
        assert!(think_with(&folder.0, ai("Two")).is_err());
    }

    #[test]
    fn the_mode_that_was_chosen_by_voice_is_kept_with_everything_else() {
        let folder = Folder::new("mode");
        // Nobody has chosen anything yet, so there is no file.
        set_mode(&folder.0, Mode::Safe).unwrap();
        assert!(look(&folder.0).unwrap().asks);
        write(&folder.0, &dark()).unwrap();
        for mode in [Mode::Safe, Mode::Yolo] {
            set_mode(&folder.0, mode).unwrap();
            let wanted = Settings {
                asks: mode == Mode::Safe,
                ..dark()
            };
            assert_eq!(look(&folder.0), Some(wanted));
        }
    }

    #[test]
    fn the_effort_that_was_chosen_by_voice_is_kept_with_everything_else() {
        let folder = Folder::new("effort");
        write(&folder.0, &dark()).unwrap();
        for effort in [Some(Thought::Most), None] {
            think(&folder.0, effort).unwrap();
            let wanted = Settings {
                thinks: effort,
                ..dark()
            };
            assert_eq!(read(&folder.0), (wanted, None));
        }
        fs::write(folder.0.join(FILE), "{ broken").unwrap();
        assert!(think(&folder.0, None).is_err());
    }

    #[test]
    fn the_presets_that_were_kept_by_voice_are_there_with_everything_else() {
        let folder = Folder::new("presets");
        let settings = Settings {
            learn: false,
            ..Settings::default()
        };
        write(&folder.0, &settings).unwrap();
        let mut presets = Presets::default();
        presets.keep("my report picture", Way::default()).unwrap();
        keep_presets(&folder.0, presets.clone()).unwrap();
        let now = look(&folder.0).unwrap();
        assert_eq!((now.presets, now.learn), (presets, false));
    }

    #[test]
    fn it_is_known_which_ais_take_an_effort() {
        for (provider, model, takes) in [
            ("Claude Code", "sonnet", true),
            ("Codex", "small", true),
            ("Anthropic", "claude-haiku-5-5", true),
            ("OpenRouter", "maker/model", false),
            ("Nobody", "small", false),
        ] {
            let ai = AiChoice {
                provider: provider.into(),
                address: None,
                model: model.into(),
            };
            assert_eq!(lets_choose_effort(&ai), takes, "{provider}");
        }
    }

    #[test]
    fn a_damaged_file_is_kept_and_the_person_hears_about_it() {
        let folder = Folder::new("damaged");
        folder.put("{ half a fi");
        let (settings, problem) = read(&folder.0);
        assert_eq!(settings, Settings::default());
        let problem = problem.unwrap();
        assert!(problem.contains("stays out of"), "{problem}");
        assert_eq!(folder.file(DAMAGED), "{ half a fi");
        assert_eq!(read(&folder.0), (Settings::default(), None), "said once");
    }

    #[test]
    fn one_damaged_entry_is_named_only_if_it_protects_something() {
        let folder = Folder::new("entry");
        folder.put(r#"{"appearance": "purple", "learn": false}"#);
        let (settings, problem) = read(&folder.0);
        assert!(!settings.learn);
        assert!(!problem.unwrap().contains("stays out of"));
    }

    /// Whoever writes into the file by hand can make a mistake while openctrl runs.
    #[test]
    fn what_is_damaged_later_is_not_replaced_without_a_word() {
        let folder = Folder::new("later");
        let wrong = r#"{"daily_limit": "ten dollars", "asks": false}"#;
        folder.put(wrong);
        let ai = AiChoice {
            provider: "One".into(),
            address: None,
            model: "small".into(),
        };
        for said in [
            think_with(&folder.0, ai),
            think(&folder.0, None),
            set_mode(&folder.0, Mode::Yolo),
        ] {
            let why = said.unwrap_err().to_string();
            assert!(why.contains("daily_limit"), "{why}");
            assert_eq!(folder.file(FILE), wrong);
        }
        // A click in the window counts, and the old file stays beside the new one.
        let now = look(&folder.0).unwrap();
        assert!(!now.asks);
        keeps(&folder.0, &now, &Health::default());
        assert_eq!(folder.file(DAMAGED), wrong);
        // What is in order leaves the last copy alone.
        keeps(&folder.0, &now, &Health::default());
        assert_eq!(folder.file(DAMAGED), wrong);
    }

    #[test]
    fn a_file_that_could_not_be_read_is_kept_when_the_settings_change() {
        let folder = Folder::new("unread");
        fs::create_dir_all(folder.0.join(FILE).join("inside")).unwrap();
        let unread = Cell::new(false);
        let (settings, problem) = super::read(&folder.0, &unread);
        assert_eq!(settings, Settings::default());
        let problem = problem.unwrap();
        assert!(problem.contains("stays out of"), "{problem}");
        keep(
            &folder.0,
            &dark(),
            &unread,
            &LastAgent::default(),
            &Health::default(),
        )
        .unwrap();
        assert!(folder.0.join(DAMAGED).join("inside").exists());
        assert_eq!(read(&folder.0), (dark(), None));
        // From now on it is a file like any other.
        keep(
            &folder.0,
            &Settings::default(),
            &unread,
            &LastAgent::default(),
            &Health::default(),
        )
        .unwrap();
        assert!(folder.0.join(DAMAGED).join("inside").exists());
    }

    #[test]
    fn a_service_whose_prices_nobody_knows_is_not_called_cheap() {
        let costs = |provider: &str, address: Option<&str>| {
            costs(&AiChoice {
                provider: provider.into(),
                address: address.map(Into::into),
                model: "small".into(),
            })
        };
        let tells = |provider, address| costs(provider, address) == Costs::Known;
        assert!(tells("OpenRouter", None));
        assert!(tells("localhost:9000", Some("http://localhost:9000/v1")));
        assert!(!tells("Groq", None));
        // The address counts, whatever the name says.
        assert!(!tells("OpenRouter", Some("https://ai.example/v1")));
        for in_plan in ["Claude Code", "Codex", "Antigravity"] {
            assert_eq!(costs(in_plan, None), Costs::InPlan);
        }
        assert_eq!(costs("OpenCode", None), Costs::Late);
        let named_so = costs("Codex", Some("https://ai.example/v1"));
        assert_eq!(named_so, Costs::Unknown);
        assert!(!tells("Somebody else", None));
        assert!(!tells("", Some("no address")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_button_for_the_key_leads_to_the_right_permission() {
        let permission = crate::permissions::all().swap_remove(place_of_keys().unwrap());
        assert_eq!(permission.name, "Notice Esc and the mouse");
        assert!(permission.reason.contains("speak"), "{}", permission.reason);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_person_can_read_the_file() {
        use std::os::unix::fs::PermissionsExt;
        let folder = Folder::new("mode");
        write(&folder.0, &dark()).unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&folder.0.join(FILE)), 0o600);
        assert_eq!(mode(&folder.0), 0o700);
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_an_error_and_not_a_loss() {
        let folder = Folder::new("blocked");
        fs::create_dir_all(folder.0.parent().unwrap()).unwrap();
        fs::write(&folder.0, "a file where the folder should be").unwrap();
        assert!(write(&folder.0, &dark()).is_err());
    }
}
