//! The AI services and the coding agents that a person can connect.

use crate::decisions;
use crate::engine::Then;
use openctrl_core::ai::{AiTrouble, Thought};
use openctrl_core::settings::{AiChoice, Settings};
use openctrl_core::{AboutDeciding, Address, Itself, Wish, about_itself};
use openctrl_drivers::{AgentKind, KNOWN, Known, NotReady, Offer, OwnAgent, Provider};
use openctrl_ui::{
    Agent, Connected, Connecting, Connects, KnownAgent, Model, NotConnected, Service, ServiceAt,
};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

/// Where keys are kept.
pub trait Keys {
    fn keep(&self, whose: &str, key: &str) -> Result<(), String>;
    /// Whoever only wants to know whether there is a key asks this, because the system may ask the person before it gives one away.
    fn is_there(&self, whose: &str) -> Result<bool, String>;
    fn read(&self, whose: &str) -> Result<Option<String>, String>;
    fn forget(&self, whose: &str) -> Result<(), String>;
}

/// The key store of the system.
pub struct Store;

impl Keys for Store {
    fn keep(&self, whose: &str, key: &str) -> Result<(), String> {
        openctrl_desktop::keys::keep(whose, key)?;
        decisions::has_new_key(whose);
        Ok(())
    }

    fn is_there(&self, whose: &str) -> Result<bool, String> {
        openctrl_desktop::keys::is_there(whose)
    }

    fn read(&self, whose: &str) -> Result<Option<String>, String> {
        openctrl_desktop::keys::read(whose)
    }

    fn forget(&self, whose: &str) -> Result<(), String> {
        openctrl_desktop::keys::forget(whose)?;
        decisions::has_new_key(whose);
        Ok(())
    }
}

type Offers<'a> = &'a dyn Fn(&Provider, &str) -> Result<Vec<Offer>, AiTrouble>;

/// The agents come first, because they need no key, and of them those that are on this computer.
pub fn known(is_here: impl Fn(AgentKind) -> bool) -> Vec<Service> {
    let mut agents = AgentKind::ALL;
    agents.sort_by_key(|kind| !is_here(*kind));
    let agent = |kind: AgentKind| Service {
        name: kind.name().into(),
        tested: true,
        agent: Some(Agent {
            about: kind.about().into(),
            on_a_plan: kind.is_on_a_plan(),
        }),
    };
    let service = |known: &Known| Service {
        name: known.name.into(),
        tested: known.tested,
        agent: None,
    };
    let agents = agents.into_iter().map(agent);
    agents.chain(KNOWN.iter().map(service)).collect()
}

/// Which agents are on this computer. Whoever looks goes through folders that can be slow to answer, for example on another
/// computer, and no window waits for that.
#[derive(Clone, Default)]
pub struct Here(Arc<(Mutex<Option<Vec<AgentKind>>>, Condvar)>);

/// Usually it is known long before anybody asks.
const UNTIL_KNOWN: Duration = Duration::from_millis(150);

impl Here {
    pub fn look(&self, is_here: impl Fn(AgentKind) -> bool + Send + 'static) {
        let here = self.0.clone();
        // Without a thread, the order in the list is another one, and nothing else.
        let _ = std::thread::Builder::new().spawn(move || {
            let found = AgentKind::ALL.into_iter().filter(|kind| is_here(*kind));
            let found = found.collect();
            *here.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(found);
            here.1.notify_all();
        });
    }

    /// As it was found last.
    pub fn found(&self) -> Vec<AgentKind> {
        let (found, told) = &*self.0;
        let found = found.lock().unwrap_or_else(PoisonError::into_inner);
        let found = told.wait_timeout_while(found, UNTIL_KNOWN, |found| found.is_none());
        let (found, _) = found.unwrap_or_else(PoisonError::into_inner);
        found.clone().unwrap_or_default()
    }
}

/// Opens the page on which the person signs in to their agent. Blocks for a moment.
pub fn sign_in(
    program: Option<PathBuf>,
    start: impl FnOnce(&Path) -> Result<String, String>,
    visit: impl FnOnce(&Address, Then),
) -> Result<(), String> {
    let program = program.ok_or("It is not on this computer any more.")?;
    let page = start(&program)?;
    let page = Address::read(&page).and_then(Result::ok);
    let page = page.ok_or("Its page for this has an odd address.")?;
    let (tell, opened) = channel();
    let then = move |done| {
        let _ = tell.send(done);
    };
    visit(&page, Box::new(then));
    // A browser that is slow to start is no trouble.
    opened.recv_timeout(UNTIL_OPEN).unwrap_or(Ok(()))
}

const UNTIL_OPEN: Duration = Duration::from_secs(2);

/// The person's own agent, if they chose one. A service with an address is never one, whatever it is called.
pub fn agent(name: &str, address: Option<&str>) -> Option<AgentKind> {
    AgentKind::named(name).filter(|_| address.is_none())
}

/// What a person says about the AI that openctrl uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AboutAi {
    /// The name of a service or an agent.
    Use(String),
    Which,
    /// So long from now on. Nothing means that openctrl decides.
    Think(Option<Thought>),
    /// With the AI alone or also with a decision model.
    Decide(AboutDeciding),
}

/// What people call them besides, and the name in the list.
const ALSO: [(&str, &str); 3] = [
    ("Claude", "Claude Code"),
    ("ChatGPT", "Codex"),
    ("Gemini", "Google Gemini"),
];

/// Nothing if the words are about something else. Of the many services that openctrl knows by name, only those count that the
/// person has used: some are called like a site or a word of every day.
pub fn about_ai(wish: &Wish, used: &[String]) -> Option<AboutAi> {
    let all = AgentKind::ALL.into_iter().map(AgentKind::name);
    let mut all: Vec<_> = all.chain(KNOWN.iter().map(|known| known.name)).collect();
    for name in used {
        if !all.contains(&&**name) {
            all.push(name);
        }
    }
    let place = |name: &str| all.iter().position(|it| *it == name);
    let also = ALSO
        .iter()
        .filter_map(|(name, listed)| Some((*name, place(listed)?)));
    let names = all.iter().enumerate().map(|(place, name)| (*name, place));
    let names: Vec<_> = names.chain(also).collect();
    Some(match about_itself(wish, &names)? {
        Itself::ThinkWith(place) => AboutAi::Use(all[place].into()),
        Itself::WhichAi => AboutAi::Which,
        Itself::Think(effort) => AboutAi::Think(effort),
        Itself::Decide(about) => AboutAi::Decide(about),
    })
}

/// Those that need no address, because openctrl knows where they are.
pub fn used(settings: &Settings) -> Vec<String> {
    let all = settings.ai.iter().chain(&settings.ais_before);
    let named = all.filter(|ai| ai.address.is_none());
    named.map(|ai| ai.provider.clone()).collect()
}

/// The model that the person used there before, if it is still offered. Otherwise the first one.
pub fn choice(name: &str, settings: &Settings, offered: &Connected) -> Option<AiChoice> {
    let mut before = settings.ai.iter().chain(&settings.ais_before);
    let before = before.find(|it| it.provider == name && it.address.is_none());
    let models = &offered.models;
    let is_there =
        |it: &&AiChoice| models.is_empty() || models.iter().any(|model| model.id == it.model);
    if let Some(before) = before.filter(is_there) {
        return Some(before.clone());
    }
    let first = models.iter().find(|model| model.first);
    Some(AiChoice {
        provider: name.into(),
        address: None,
        model: first.or(models.first())?.id.clone(),
    })
}

/// Where the agents work. Nothing of the person is in there.
pub fn agents_folder(folder: &Path) -> PathBuf {
    folder.join("agents")
}

/// The program of this agent. Also if it was installed a moment ago.
pub fn program_of(kind: AgentKind) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    openctrl_desktop::windows::programs::look_again();
    kind.find()
}

/// Nothing if its program is not on this computer.
pub fn own_agent(kind: AgentKind, choice: &AiChoice, folder: &Path) -> Option<OwnAgent> {
    let program = program_of(kind)?;
    let folder = agents_folder(folder);
    Some(OwnAgent::new(kind, &program, &folder, &choice.model))
}

/// Asks the agent which models the plan has. That costs nothing.
pub fn connect_agent(
    kind: AgentKind,
    program: Option<PathBuf>,
    offers: impl Fn(&Path) -> Result<Vec<Offer>, NotReady>,
) -> Connecting {
    let program = program.ok_or(NotConnected::NotInstalled)?;
    let offers = offers(&program).map_err(|why| match why {
        NotReady::NotSignedIn => NotConnected::NotSignedIn {
            starts: kind.starts_sign_in(),
        },
        NotReady::Failed(why) => NotConnected::Failed(why),
    })?;
    // The names of their models say nothing about age, and older ones come later in the list.
    let first = offers.into_iter().enumerate().map(|(place, offer)| Model {
        first: place < FIRST_MODELS,
        ..listed(offer)
    });
    Ok(Connected {
        models: first.collect(),
        has_key: false,
    })
}

const FIRST_MODELS: usize = 4;

fn provider(at: &ServiceAt) -> Result<Provider, String> {
    match &at.address {
        Some(address) => Provider::at(address).map_err(|bad| bad.to_string()),
        None => Provider::known(&at.name)
            .ok_or_else(|| "This version of openctrl does not know this service.".into()),
    }
}

/// Asks the service with the new key, or with the kept one. A new key replaces the kept one only after it worked.
pub fn connect(to: &ServiceAt, new: Option<String>, keys: &dyn Keys, offers: Offers) -> Connecting {
    let failed = NotConnected::Failed;
    let provider = provider(to).map_err(failed)?;
    let whose = provider.whose_key();
    let new = new.map(|key| key.trim().to_string());
    let key = match &new {
        Some(key) => Some(key.clone()),
        None => keys.read(&whose).map_err(failed)?,
    };
    if key.is_none() && provider.needs_key() {
        return Err(NotConnected::NoKey);
    }
    let offers = offers(&provider, key.as_deref().unwrap_or_default()).map_err(|trouble| {
        let name = &to.name;
        failed(match trouble {
            AiTrouble::KeyMissing | AiTrouble::KeyRefused if key.is_none() => {
                return NotConnected::NoKey;
            }
            AiTrouble::KeyMissing | AiTrouble::KeyRefused if new.is_some() => {
                format!("{name} did not accept this key.")
            }
            AiTrouble::KeyMissing | AiTrouble::KeyRefused => {
                format!("{name} no longer accepts your key.")
            }
            AiTrouble::NoInternet => "There is no internet connection.".into(),
            AiTrouble::BrokenReply
            | AiTrouble::UselessReply(_)
            | AiTrouble::Endless
            | AiTrouble::Stopped => {
                format!("The answer of {name} broke off. Please try again.")
            }
            AiTrouble::Unreachable(words)
            | AiTrouble::Limit(words)
            | AiTrouble::Wait(_, words)
            | AiTrouble::WrongChoice(words)
            | AiTrouble::TooLong(words)
            | AiTrouble::Other(words) => words,
        })
    })?;
    if let Some(new) = &new {
        keys.keep(&whose, new).map_err(failed)?;
    }
    let known = KNOWN
        .iter()
        .find(|known| known.name == to.name && to.address.is_none());
    Ok(Connected {
        models: models(&provider, known, offers),
        has_key: key.is_some(),
    })
}

/// The ones that openctrl knows come first, so that nobody has to search a list of hundreds.
fn models(provider: &Provider, known: Option<&Known>, offers: Vec<Offer>) -> Vec<Model> {
    let nothing_listed = offers.is_empty();
    let own = known.map_or(&[][..], |known| known.models);
    let mut rest = newest_first(provider.newest(), offers, own.is_empty());
    let mut first = Vec::new();
    for model in own {
        let place = rest.iter().position(|listed| listed.id == model.id);
        if let Some(place) = place {
            rest.remove(place);
        }
        if place.is_some() || nothing_listed {
            first.push(known_model(model));
        }
    }
    if known.is_some_and(|known| known.name == ROUTER) {
        for model in KNOWN.iter().flat_map(|known| known.models) {
            let place = rest.iter().position(|listed| is_at_router(listed, model));
            if let Some(place) = place {
                let model = rest.remove(place);
                first.push(Model {
                    first: true,
                    ..model
                });
            }
        }
    }
    first.extend(rest);
    if !provider.gets_pictures() {
        for model in &mut first {
            model.sees = Some(false);
        }
    }
    first
}

/// What a service says about its models is often no more than their names, in any order. `newest` knows the rest. `alone` says
/// that openctrl has no choice of its own for this service.
fn newest_first(newest: Vec<Offer>, offers: Vec<Offer>, alone: bool) -> Vec<Model> {
    let offers = match offers.is_empty() && alone {
        true => newest.clone(),
        false => offers,
    };
    let known = |offer: Offer| {
        let place = newest.iter().position(|it| it.id == offer.id);
        let model = match place.map(|place| &newest[place]) {
            Some(known) => Model {
                name: known.name.clone(),
                sees: offer.sees.or(known.sees),
                uses_tools: offer.uses_tools.or(known.uses_tools),
                price: offer.price.or(known.price),
                ..listed(offer)
            },
            None => listed(offer),
        };
        (place, model)
    };
    let mut models: Vec<_> = offers.into_iter().map(known).collect();
    if newest.is_empty() {
        return models.into_iter().map(|(_, model)| model).collect();
    }
    models.sort_by_key(|(place, model)| {
        let blind = model.sees != Some(true);
        (
            model.uses_tools == Some(false),
            place.is_none(),
            blind,
            *place,
        )
    });
    let first = |(number, (place, model)): (usize, (Option<usize>, Model))| Model {
        first: alone && place.is_some() && number < FIRST_MODELS,
        ..model
    };
    models.into_iter().enumerate().map(first).collect()
}

const ROUTER: &str = "OpenRouter";

/// It puts the company in front and writes versions with a point, such as "anthropic/claude-haiku-5.5".
fn is_at_router(listed: &Model, known: &openctrl_drivers::Model) -> bool {
    let id = listed.id.split_once('/').map_or("", |(_, id)| id);
    id.replace('.', "-") == known.id.replace('.', "-")
}

fn listed(offer: Offer) -> Model {
    Model {
        id: offer.id,
        name: offer.name,
        first: false,
        sees: offer.sees,
        uses_tools: offer.uses_tools,
        price: offer.price,
    }
}

fn known_model(model: &openctrl_drivers::Model) -> Model {
    Model {
        id: model.id.into(),
        name: model.name.into(),
        first: true,
        sees: Some(true),
        uses_tools: Some(true),
        price: Some((model.prices.sent, model.prices.received)),
    }
}

/// The name in the key store of the key that this AI needs. Nothing for a coding agent, which has its own sign-in.
pub fn key_of(ai: &AiChoice) -> Option<String> {
    if agent(&ai.provider, ai.address.as_deref()).is_some() {
        return None;
    }
    let at = ServiceAt {
        name: ai.provider.clone(),
        address: ai.address.clone(),
    };
    Some(provider(&at).ok()?.whose_key())
}

pub fn forget_key(of: &ServiceAt, keys: &dyn Keys) -> Result<(), String> {
    keys.forget(&provider(of)?.whose_key())
}

/// What connects an agent with the helper next to this program, which is an MCP server.
pub fn agents(helper: &Path) -> Vec<KnownAgent> {
    let helper = helper.to_string_lossy();
    let setup = json!({"mcpServers": {"openctrl": {"command": helper, "args": []}}});
    let helper = match cfg!(windows) {
        true => format!("\"{helper}\""),
        false => format!("'{}'", helper.replace('\'', r"'\''")),
    };
    let agent = |name: &str, line: String| KnownAgent {
        name: name.into(),
        connects: Connects::Line(line),
    };
    vec![
        agent(
            "Claude Code",
            format!("claude mcp add --scope user openctrl -- {helper}"),
        ),
        agent("Codex", format!("codex mcp add openctrl -- {helper}")),
        KnownAgent {
            name: "Any other app with MCP".into(),
            connects: Connects::Setup(format!("{setup:#}")),
        },
    ]
}

/// Which coding agent used openctrl last. Clones belong together.
#[derive(Clone, Default)]
pub struct LastAgent(Arc<Mutex<Option<String>>>, Arc<AtomicU64>);

impl LastAgent {
    /// The person has just switched it off that agents may use openctrl.
    pub fn is_switched_off(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
    }

    /// How often they did. Between two calls, an agent would not notice that it was off.
    pub fn times_off(&self) -> u64 {
        self.1.load(Ordering::SeqCst)
    }

    pub fn is(&self, name: &str) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(name.into());
    }

    pub fn name(&self) -> Option<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use std::time::Duration;

    #[derive(Default)]
    pub struct FakeStore {
        keys: Mutex<HashMap<String, String>>,
        closed: AtomicBool,
        reads: AtomicUsize,
    }

    impl FakeStore {
        fn with(whose: &str, key: &str) -> FakeStore {
            let store = FakeStore::default();
            store.keep(whose, key).unwrap();
            store
        }

        /// From now on it gives nothing away.
        pub fn close(&self) {
            self.closed.store(true, Ordering::SeqCst);
        }

        pub fn open(&self) {
            self.closed.store(false, Ordering::SeqCst);
        }

        /// How often somebody read a key.
        pub fn reads(&self) -> usize {
            self.reads.load(Ordering::SeqCst)
        }

        fn is_open(&self) -> Result<(), String> {
            match self.closed.load(Ordering::SeqCst) {
                true => Err("It is locked.".into()),
                false => Ok(()),
            }
        }
    }

    impl Keys for FakeStore {
        fn keep(&self, whose: &str, key: &str) -> Result<(), String> {
            self.is_open()?;
            self.keys.lock().unwrap().insert(whose.into(), key.into());
            Ok(())
        }

        fn is_there(&self, whose: &str) -> Result<bool, String> {
            Ok(self.keys.lock().unwrap().contains_key(whose))
        }

        fn read(&self, whose: &str) -> Result<Option<String>, String> {
            self.is_open()?;
            self.reads.fetch_add(1, Ordering::SeqCst);
            Ok(self.keys.lock().unwrap().get(whose).cloned())
        }

        fn forget(&self, whose: &str) -> Result<(), String> {
            self.is_open()?;
            self.keys.lock().unwrap().remove(whose);
            Ok(())
        }
    }

    const ANTHROPIC: &str = "https://api.anthropic.com";

    fn at(name: &str, address: Option<&str>) -> ServiceAt {
        ServiceAt {
            name: name.into(),
            address: address.map(Into::into),
        }
    }

    fn offer(id: &str) -> Offer {
        Offer {
            id: id.into(),
            name: id.to_uppercase(),
            sees: Some(true),
            uses_tools: None,
            price: None,
        }
    }

    /// A service that accepts only this key.
    fn only(right: &'static str) -> impl Fn(&Provider, &str) -> Result<Vec<Offer>, AiTrouble> {
        move |_, key| match key {
            "" if !right.is_empty() => Err(AiTrouble::KeyRefused),
            key if key == right => Ok(vec![offer("odd-one"), offer("claude-haiku-5-5")]),
            _ => Err(AiTrouble::KeyRefused),
        }
    }

    #[test]
    fn a_key_that_works_is_kept_for_this_address_only() {
        let store = FakeStore::default();
        let new = Some(" right ".to_string());
        let connected = connect(&at("Anthropic", None), new, &store, &only("right")).unwrap();
        assert!(connected.has_key);
        let kept = store.keys.lock().unwrap().clone();
        assert_eq!(kept, HashMap::from([(ANTHROPIC.into(), "right".into())]));
        let names: Vec<_> = connected
            .models
            .iter()
            .map(|m| (&*m.name, m.first))
            .collect();
        assert_eq!(names, [("Claude Haiku 5.5", true), ("ODD-ONE", false)]);
        assert_eq!(connected.models[0].price, Some((0.1, 0.5)));
        assert_eq!(connected.models[0].sees, Some(true));
    }

    #[test]
    fn a_wrong_key_does_not_replace_the_right_one() {
        let store = FakeStore::with(ANTHROPIC, "right");
        let new = Some("wrong".to_string());
        let refused = connect(&at("Anthropic", None), new, &store, &only("right"));
        let Err(NotConnected::Failed(why)) = refused else {
            panic!("{refused:?}")
        };
        assert_eq!(why, "Anthropic did not accept this key.");
        assert_eq!(store.read(ANTHROPIC).unwrap().unwrap(), "right");
        let kept = connect(&at("Anthropic", None), None, &store, &only("right"));
        assert!(kept.unwrap().has_key);
        let deleted = connect(&at("Anthropic", None), None, &store, &only("newer"));
        let expected = "Anthropic no longer accepts your key.".to_string();
        assert_eq!(deleted, Err(NotConnected::Failed(expected)));
    }

    #[test]
    fn without_a_key_the_person_is_asked_for_one() {
        let store = FakeStore::default();
        let connect = |at: &ServiceAt, right| connect(at, None, &store, &only(right));
        let missing = Err(NotConnected::NoKey);
        assert_eq!(connect(&at("Anthropic", None), "right"), missing);
        let other = at("ai.example", Some("https://ai.example/v1"));
        assert_eq!(connect(&other, "right"), missing);
        assert!(!connect(&other, "").unwrap().has_key, "it needs none");
        assert!(!connect(&at("Ollama", None), "").unwrap().has_key);
    }

    #[test]
    fn what_went_wrong_is_said_in_plain_words() {
        let words = |at: &ServiceAt, trouble: AiTrouble| {
            let store = FakeStore::with("https://openrouter.ai", "right");
            match connect(at, None, &store, &|_, _| Err(trouble.clone())) {
                Err(NotConnected::Failed(why)) => why,
                other => panic!("{other:?}"),
            }
        };
        let router = at("OpenRouter", None);
        let offline = words(&router, AiTrouble::NoInternet);
        assert_eq!(offline, "There is no internet connection.");
        let why = || "I cannot reach ai.example.".to_string();
        for own in [
            AiTrouble::Other(why()),
            AiTrouble::Unreachable(why()),
            AiTrouble::WrongChoice(why()),
            AiTrouble::Wait(Duration::from_secs(8), why()),
        ] {
            assert_eq!(words(&router, own), why());
        }
        let plain = words(&at("x", Some("http://ai.example")), AiTrouble::NoInternet);
        assert!(plain.contains("https://"), "{plain}");
        let locked = FakeStore::default();
        locked.close();
        let locked = connect(&router, None, &locked, &only("right"));
        assert_eq!(locked, Err(NotConnected::Failed("It is locked.".into())));
    }

    /// A service without a list can still be used with the models that openctrl knows.
    #[test]
    fn known_models_are_offered_if_the_service_lists_none() {
        let store = FakeStore::with(ANTHROPIC, "right");
        let connected = connect(&at("Anthropic", None), None, &store, &|_, _| Ok(vec![]));
        let models = connected.unwrap().models;
        assert_eq!(models.len(), 4);
        assert!(models.iter().all(|model| model.first));
    }

    /// Nobody should have to search a list of hundreds before the first task.
    #[test]
    fn the_router_offers_the_models_first_that_openctrl_knows() {
        let store = FakeStore::with("https://openrouter.ai", "right");
        let ids = [
            "other/one",
            "openai/gpt-6-luna",
            "anthropic/claude-haiku-5.5",
        ];
        let listed = |_: &Provider, _: &str| Ok(ids.map(offer).into());
        let connected = connect(&at("OpenRouter", None), None, &store, &listed);
        let models = connected.unwrap().models;
        let shown: Vec<_> = models.iter().map(|m| (&*m.id, m.first)).collect();
        let expected = [(ids[2], true), (ids[1], true), (ids[0], false)];
        assert_eq!(shown, expected);
    }

    /// Of hundreds of services openctrl knows by name what their newest models can do and cost.
    #[test]
    fn the_newest_models_that_can_work_an_app_come_first() {
        let service = at("Cerebras", None);
        let newest = Provider::known("Cerebras").unwrap().newest();
        assert!(newest.len() > 1);
        let store = FakeStore::with("https://api.cerebras.ai", "right");
        let connect = |offers: Vec<Offer>| {
            let connected = connect(&service, None, &store, &|_, _| Ok(offers.clone()));
            connected.unwrap().models
        };
        // As such a service lists them: in any order, only the name, and with some that nobody can talk to.
        let bare = |id: &str| Offer {
            sees: None,
            ..offer(id)
        };
        let mut listed = vec![bare("only-for-sound")];
        listed.extend(newest.iter().rev().map(|model| bare(&model.id)));
        let models = connect(listed);
        assert_eq!(models.len(), newest.len() + 1);
        let last = models.last().unwrap();
        assert_eq!((&*last.id, last.first), ("only-for-sound", false));
        assert!(models[0].first && models[0].uses_tools == Some(true));
        let sees = newest.iter().find(|model| model.sees == Some(true));
        let best = sees.unwrap_or(&newest[0]);
        assert_eq!((&models[0].id, models[0].price), (&best.id, best.price));
        assert!(models.iter().filter(|model| model.first).count() <= FIRST_MODELS);
        // What the service says itself is newer than the list.
        let price = Some((90.0, 91.0));
        let models = connect(vec![Offer {
            price,
            sees: Some(false),
            ..offer(&newest[0].id)
        }]);
        assert_eq!((models[0].price, models[0].sees), (price, Some(false)));
        // One that was taken away there is not offered.
        let models = connect(vec![bare(&newest[1].id)]);
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, newest[1].id);
        // Some services have no list at all.
        let models = connect(vec![]);
        assert_eq!(models.len(), newest.len());
        assert!(models[0].first);
    }

    /// Whatever the server says about them, openctrl sends only text there.
    #[test]
    fn no_model_at_home_is_offered_as_one_that_gets_pictures() {
        let sees = |address: &str| {
            let service = at("There", Some(address));
            let connected = connect(&service, None, &FakeStore::default(), &|_, _| {
                Ok(vec![offer("able")])
            });
            connected.unwrap().models[0].sees
        };
        assert_eq!(offer("able").sees, Some(true));
        assert_eq!(sees("http://localhost:1234/v1"), Some(false));
        assert_eq!(sees("https://studio.local/v1"), Some(false));
        assert_eq!(sees("https://ai.example/v1"), Some(true));
    }

    #[test]
    fn a_service_from_the_long_list_is_known_by_voice_once_it_was_used() {
        let meant = |words: &str, before: &Settings| about_ai(&words.into(), &used(before));
        let mut settings = Settings::default();
        let words = "use cerebras";
        // Otherwise the name of an app or a site could change the AI.
        assert_eq!(meant(words, &settings), None);
        let ai = |provider: &str, address: Option<&str>| AiChoice {
            provider: provider.into(),
            address: address.map(Into::into),
            model: "any".into(),
        };
        settings.think_with(ai("Cerebras", None));
        let expected = Some(AboutAi::Use("Cerebras".into()));
        assert_eq!(meant(words, &settings), expected);
        settings.think_with(ai("Codex", None));
        settings.think_with(ai("somewhere", Some("https://ai.example/v1")));
        assert_eq!(meant(words, &settings), expected);
        // Only its address says where that is.
        assert_eq!(meant("use somewhere", &settings), None);
    }

    #[test]
    fn a_key_is_forgotten_where_it_was_kept() {
        let store = FakeStore::with(ANTHROPIC, "right");
        store.keep("https://ai.example", "other").unwrap();
        forget_key(&at("Anthropic", None), &store).unwrap();
        assert_eq!(store.read(ANTHROPIC), Ok(None));
        assert_eq!(store.read("https://ai.example"), Ok(Some("other".into())));
    }

    #[test]
    fn the_line_for_an_agent_survives_a_space_in_the_path() {
        let known = agents(Path::new(
            "/Applications/My Apps/openctrl.app/openctrl-agent",
        ));
        let lines: Vec<_> = known
            .iter()
            .filter_map(|agent| match &agent.connects {
                Connects::Line(line) => Some(line.as_str()),
                Connects::Setup(_) => None,
            })
            .collect();
        let quote = if cfg!(windows) { '"' } else { '\'' };
        let path = format!("{quote}/Applications/My Apps/openctrl.app/openctrl-agent{quote}");
        assert_eq!(
            lines,
            [
                format!("claude mcp add --scope user openctrl -- {path}"),
                format!("codex mcp add openctrl -- {path}"),
            ]
        );
    }

    /// Most apps read it in this form. On Windows there are backslashes in the path.
    #[test]
    fn any_other_app_gets_a_setup_that_it_can_read() {
        for path in [
            "/Applications/My Apps/openctrl-agent",
            r"C:\My Apps\\openctrl\openctrl-agent.exe",
        ] {
            let known = agents(Path::new(path));
            let [.., last] = known.as_slice() else {
                panic!("no agents")
            };
            let Connects::Setup(text) = &last.connects else {
                panic!("{last:?}")
            };
            let setup: serde_json::Value = serde_json::from_str(text).unwrap();
            let openctrl = serde_json::json!({"command": path, "args": []});
            let whole = serde_json::json!({"mcpServers": {"openctrl": openctrl}});
            assert_eq!(setup, whole);
        }
    }

    #[test]
    fn no_service_claims_a_test_that_nobody_made() {
        let known = known(|_| true);
        let (agents, services) = known.split_at(AgentKind::ALL.len());
        for (shown, kind) in agents.iter().zip(AgentKind::ALL) {
            let agent = shown.agent.as_ref().unwrap();
            assert_eq!((&*shown.name, &*agent.about), (kind.name(), kind.about()));
            assert_eq!(agent.on_a_plan, kind.is_on_a_plan());
        }
        assert_eq!(services.len(), KNOWN.len());
        for (shown, real) in services.iter().zip(&KNOWN) {
            assert_eq!((&*shown.name, shown.tested), (real.name, real.tested));
            assert_eq!(shown.agent, None);
        }
    }

    #[test]
    fn an_agent_that_is_here_comes_first() {
        for here in AgentKind::ALL {
            assert_eq!(known(|kind| kind == here)[0].name, here.name());
        }
        assert_eq!(known(|_| false)[0].name, "Claude Code");
        assert_eq!(agent("Codex", None), Some(AgentKind::Codex));
        // Otherwise a server could be asked with somebody's plan, or the other way round.
        assert_eq!(agent("Codex", Some("http://localhost:9000/v1")), None);
        assert_eq!(agent("Anthropic", None), None);
    }

    #[test]
    fn the_window_does_not_wait_for_a_slow_folder() {
        let here = Here::default();
        let (go_on, waits) = channel::<()>();
        let waits = Mutex::new(waits);
        here.look(move |kind| {
            let _ = waits.lock().unwrap().recv();
            kind == AgentKind::Codex
        });
        let begin = std::time::Instant::now();
        assert_eq!(here.found(), []);
        assert!(begin.elapsed() < Duration::from_secs(5));
        drop(go_on);
        let end = begin + Duration::from_secs(20);
        while here.found().is_empty() && std::time::Instant::now() < end {}
        assert_eq!(here.found(), [AgentKind::Codex]);
        // What was found last counts until somebody has looked again.
        here.look(|_| {
            std::thread::sleep(Duration::from_millis(400));
            true
        });
        assert_eq!(here.found(), [AgentKind::Codex]);
    }

    #[test]
    fn a_sign_in_opens_its_page_as_it_is() {
        let page = "https://auth.example.com/authorize?a=http%3A%2F%2F127.0.0.1%3A1455%2Fback&b=c+d%20e&state=x_-y";
        let program = || Some(PathBuf::from("codex"));
        let opened = std::cell::RefCell::new(vec![]);
        let with = |page: &str, done: Result<(), String>| {
            let start = |_: &Path| Ok(page.to_string());
            sign_in(program(), start, |page, then| {
                opened.borrow_mut().push(page.as_str().to_string());
                then(done);
            })
        };
        assert_eq!(with(page, Ok(())), Ok(()));
        assert_eq!(*opened.borrow(), [page]);
        let no_browser = with(page, Err("There is no browser.".into()));
        assert_eq!(no_browser, Err("There is no browser.".into()));
        assert!(with("tel:123", Ok(())).unwrap_err().contains("odd address"));
        assert_eq!(opened.borrow().len(), 2);
        let nothing = |_: &Address, _: Then| panic!("it opens something");
        let failed = sign_in(program(), |_| Err("No.".into()), nothing);
        assert_eq!(failed, Err("No.".into()));
        assert!(sign_in(None, |_| Ok(page.into()), nothing).is_err());
    }

    #[test]
    fn an_ai_is_chosen_by_voice() {
        let meant = |words: &str| about_ai(&Wish::spoken(words, None), &[]);
        for (words, name) in [
            ("Use Claude Code.", "Claude Code"),
            ("Use cloud code.", "Claude Code"),
            ("Use ChatGPT.", "Codex"),
            ("Think with Anthropic.", "Anthropic"),
            ("Use open router.", "OpenRouter"),
            ("Use Antigravity.", "Antigravity"),
            ("Use anti gravity.", "Antigravity"),
            ("Use OpenCode.", "OpenCode"),
            ("Use open code.", "OpenCode"),
            ("Use Gemini.", "Google Gemini"),
            ("inime Gemini use pannu", "Google Gemini"),
            ("inime Claude Code use pannu", "Claude Code"),
        ] {
            assert_eq!(meant(words), Some(AboutAi::Use(name.into())), "{words}");
        }
        assert_eq!(meant("Which AI are you using?"), Some(AboutAi::Which));
        let high = Some(AboutAi::Think(Some(Thought::Much)));
        assert_eq!(meant("Set the effort to high."), high);
        assert_eq!(meant("Use the calculator."), None);
        // No name is so close to another one that nobody knows which one is meant.
        for name in known(|_| true) {
            let words = format!("use {}", name.name);
            let meant = about_ai(&words.into(), &[]);
            assert_eq!(meant, Some(AboutAi::Use(name.name)));
        }
    }

    /// A key costs money, and another model can cost forty times as much.
    #[test]
    fn whoever_goes_back_gets_the_model_from_before() {
        let ai = |provider: &str, model: &str| AiChoice {
            provider: provider.into(),
            address: None,
            model: model.into(),
        };
        let offered = |ids: &[&str]| Connected {
            models: ids
                .iter()
                .map(|id| Model {
                    first: *id == "newest",
                    ..listed(offer(id))
                })
                .collect(),
            has_key: true,
        };
        let mut settings = Settings::default();
        let all = offered(&["old", "newest", "small"]);
        let first = choice("Anthropic", &settings, &all);
        assert_eq!(first, Some(ai("Anthropic", "newest")));
        settings.think_with(ai("Anthropic", "small"));
        settings.think_with(ai("Codex", "any"));
        let back = choice("Anthropic", &settings, &all);
        assert_eq!(back, Some(ai("Anthropic", "small")));
        let gone = choice("Anthropic", &settings, &offered(&["newest"]));
        assert_eq!(gone, Some(ai("Anthropic", "newest")));
        let silent = choice("Anthropic", &settings, &offered(&[]));
        assert_eq!(silent, Some(ai("Anthropic", "small")));
        assert_eq!(choice("OpenAI", &settings, &offered(&[])), None);
    }

    #[test]
    fn an_agent_says_what_is_missing_and_offers_its_models() {
        let here = || Some(PathBuf::from("/bin/agent"));
        let connect = |kind, program, offers: Result<Vec<Offer>, NotReady>| {
            connect_agent(kind, program, |_| offers.clone())
        };
        let (claude, codex) = (AgentKind::ClaudeCode, AgentKind::Codex);
        assert_eq!(
            connect(claude, None, Ok(vec![])),
            Err(NotConnected::NotInstalled)
        );
        // Its company allows nobody else to start that.
        for (kind, starts) in [(claude, false), (codex, true)] {
            let answer = connect(kind, here(), Err(NotReady::NotSignedIn));
            assert_eq!(answer, Err(NotConnected::NotSignedIn { starts }));
        }
        let failed = connect(codex, here(), Err(NotReady::Failed("It is odd.".into())));
        assert_eq!(failed, Err(NotConnected::Failed("It is odd.".into())));
        let offers = ["a", "b", "c", "d", "older"].map(offer).to_vec();
        let connected = connect(claude, here(), Ok(offers)).unwrap();
        assert!(!connected.has_key);
        let models = connected.models.iter();
        let shown: Vec<_> = models.map(|model| (&*model.id, model.first)).collect();
        assert_eq!(
            shown,
            [
                ("a", true),
                ("b", true),
                ("c", true),
                ("d", true),
                ("older", false)
            ]
        );
    }
}
