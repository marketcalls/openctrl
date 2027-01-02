//! Connects openctrl with an AI: the service, the key and the model. Settings and first start both show it.

use crate::controls::{Pick, Picked, field, row, rows, small, with};
use crate::home::{
    Agent, Changed, Connected, Connecting, Costs, Model, NotConnected, Preferences, Service,
    ServiceAt,
};
use crate::parts::{Button, Kind};
use crate::text_input::{TextEvent, TextInput};
use crate::theme::Theme;
use gpui::{
    App, AppContext, Context, Div, Entity, EventEmitter, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Task, Window, div, px,
};
use openctrl_core::settings::AiChoice;
use std::time::Duration;

const ANOTHER_SERVICE: &str = "Another service";
const ANOTHER_MODEL: &str = "Another model";
/// In the place of a promise to say so before it gets expensive.
const UNKNOWN_COSTS: &str = "openctrl does not know what this AI costs, so it can’t tell you before a day gets expensive. \
                                 Please look at your account with the service.";
const LATE_COSTS: &str = "This AI tells what it costs only when it has finished. openctrl counts that and tells you before the \
                          next request, but a day can get more expensive than you allowed.";
const PLAN_PAYS: &str = "The plan that you have with this AI pays, so there is no price here and no limit to hold. When the plan \
                         has reached its own limit, openctrl says so.";
/// Many use their agent in the Linux inside Windows, where openctrl cannot start it.
const NOT_IN_LINUX: &str = if cfg!(target_os = "windows") {
    " One that is only in the Linux inside Windows (WSL) does not count."
} else {
    ""
};
/// Somebody who installs an agent or signs in there does that somewhere else, and nobody should have to come back and click.
const LOOK_AGAIN: Duration = Duration::from_secs(4);
/// A quarter of an hour. Then it looks less often, but never stops: that openctrl notices it by itself has to stay true.
const LOOKS: u32 = 225;
const LATER: Duration = Duration::from_secs(60);
/// More would not fit below the field, and one more letter finds the right one.
const MOST_FOUND: usize = 4;
/// Such a server leaves out what it has no room for, and says nothing.
const ROOM: &str = "Set its “context length” to 32,000 or more. With less it forgets a part of what you asked for.";

pub struct AiForm {
    preferences: Entity<Preferences>,
    services: Vec<Service>,
    service: Entity<Pick>,
    address: Entity<TextInput>,
    key: Entity<TextInput>,
    model: Entity<Pick>,
    /// What stands in the menu of models, without the last entry.
    offered: Vec<Model>,
    search: Entity<TextInput>,
    searching: bool,
    /// What everything below is about. Nothing until a service was chosen or its address was entered.
    at: Option<ServiceAt>,
    state: State,
    /// The choice that this page knows of. Another one was made elsewhere, for example by voice.
    kept: Option<AiChoice>,
    is_shown: bool,
    /// The person has just typed the key that the service is asked with.
    tries_key: bool,
    theme: Theme,
    _asking: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

#[derive(Clone, Debug, PartialEq)]
enum State {
    Nothing,
    Asking,
    /// A key is needed, and what was wrong with the last one, if anything was.
    WantsKey(Option<SharedString>),
    /// An agent that cannot be used yet, and what the person can do. openctrl looks again by itself.
    Waits(Waits),
    Works(Connected),
}

#[derive(Clone, Debug, PartialEq)]
struct Waits {
    words: SharedString,
    /// Whether openctrl may start its sign-in.
    signs_in: bool,
}

/// What stands beside the limit for a day, if openctrl cannot promise to hold one.
pub fn instead_of_a_limit(costs: Costs) -> Option<&'static str> {
    match costs {
        Costs::Known => None,
        Costs::Unknown => Some(UNKNOWN_COSTS),
        Costs::Late => Some(LATE_COSTS),
        Costs::InPlan => Some(PLAN_PAYS),
    }
}

/// The service answered, and a model is chosen.
pub struct Works;

impl EventEmitter<Works> for AiForm {}

impl AiForm {
    pub fn new(
        preferences: Entity<Preferences>,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AiForm {
        let mut services = preferences.read(cx).home().services();
        let at = preferences.read(cx).settings().ai.as_ref().map(place);
        if let Some(at) = at.as_ref().filter(|at| at.address.is_none()) {
            add(&at.name, &mut services);
        }
        let names = names(&services);
        let chosen = at.as_ref().map(|at| {
            let known = |service: &Service| service.name == at.name && at.address.is_none();
            services.iter().position(known).unwrap_or(services.len())
        });
        let service = Pick::new("Service", names, chosen, theme, cx);
        let model = Pick::new("Model", vec![], None, theme, cx);
        let address = cx.new(|cx| {
            let mut address = TextInput::new("Name or address", theme, cx).in_window();
            if let Some(known) = at.as_ref().and_then(|at| at.address.as_deref()) {
                address.set_text(known, cx);
            }
            address
        });
        let search = cx.new(|cx| TextInput::new("Name of the model", theme, cx).in_window());
        let key = cx.new(|cx| TextInput::new("API key", theme, cx).in_window().secret());
        let subscriptions = vec![
            cx.subscribe_in(&service, window, |this, _, picked: &Picked, window, cx| {
                this.choose_service(picked.0, window, cx);
            }),
            cx.subscribe_in(&address, window, |this, address, event, window, cx| {
                if let TextEvent::Submitted(text) = event {
                    let text = text.trim().to_string();
                    let found = this.found_services(&text, cx);
                    let exact = found.iter().find(|name| name.eq_ignore_ascii_case(&text));
                    if let Some(name) = exact.or(found.first()) {
                        return this.choose_found(&name.clone(), window, cx);
                    }
                    address.update(cx, |address, cx| address.set_text(&text, cx));
                    this.at = Some(ServiceAt {
                        name: host(&text).into(),
                        address: Some(text),
                    });
                    this.connect(None, window, cx);
                }
                cx.notify();
            }),
            cx.subscribe_in(&key, window, |this, _, event, window, cx| {
                if let TextEvent::Submitted(key) = event {
                    this.connect(Some(key.clone()), window, cx);
                }
            }),
            cx.subscribe_in(
                &model,
                window,
                |this, _, picked: &Picked, window, cx| match this.offered.get(picked.0) {
                    Some(model) => this.choose_model(model.clone(), cx),
                    None => this.look_for_model(window, cx),
                },
            ),
            cx.subscribe(&search, |this, _, event, cx| match event {
                TextEvent::Changed => cx.notify(),
                TextEvent::Submitted(text) => this.submitted_model(text, cx),
            }),
            cx.subscribe_in(&preferences, window, |this, _, _: &Changed, window, cx| {
                this.follow(window, cx);
                cx.notify();
            }),
        ];
        let kept = preferences.read(cx).settings().ai.clone();
        AiForm {
            preferences,
            services,
            service,
            address,
            key,
            model,
            offered: vec![],
            search,
            searching: false,
            at,
            state: State::Nothing,
            kept,
            is_shown: false,
            tries_key: false,
            theme: *theme,
            _asking: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn set_theme(&mut self, theme: &Theme, cx: &mut Context<Self>) {
        self.theme = *theme;
        for pick in [&self.service, &self.model] {
            pick.update(cx, |pick, cx| pick.set_theme(theme, cx));
        }
        for input in [&self.address, &self.key, &self.search] {
            input.update(cx, |input, cx| input.set_theme(theme, cx));
        }
        cx.notify();
    }

    /// The form is in front of the person now. Before that, no service needs to hear anything.
    pub fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_shown = true;
        if self.state == State::Nothing && self.at.is_some() {
            self.connect(None, window, cx);
        }
    }

    /// Whether openctrl can ask this AI now.
    pub fn works(&self, cx: &App) -> bool {
        let ai = self.preferences.read(cx).settings().ai.as_ref();
        matches!(self.state, State::Works(_)) && ai.map(place) == self.at
    }

    /// The agent if there is one to choose, or any service with a key. What was chosen before stays if it is of that kind.
    pub fn begin_with(&mut self, agent: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.at.is_some() && self.is_agent() == agent {
            return self.show(window, cx);
        }
        let place = self
            .services
            .iter()
            .position(|service| service.agent.is_some());
        let place = place.filter(|_| agent);
        self.service.update(cx, |pick, cx| pick.set(place, cx));
        match place {
            Some(place) => self.choose_service(place, window, cx),
            None => {
                (self.at, self.state, self._asking) = (None, State::Nothing, None);
                cx.notify();
            }
        }
    }

    fn is_agent(&self) -> bool {
        self.agent().is_some()
    }

    fn agent(&self) -> Option<&Agent> {
        let at = self.at.as_ref().filter(|at| at.address.is_none())?;
        let service = self
            .services
            .iter()
            .find(|service| service.name == at.name)?;
        service.agent.as_ref()
    }

    /// Whether something was typed that is not kept yet.
    pub fn has_words(&self, cx: &App) -> bool {
        self.state == State::Asking && !self.is_agent() || self.is_being_typed(cx)
    }

    fn is_being_typed(&self, cx: &App) -> bool {
        let address = self.kept.as_ref().and_then(|ai| ai.address.as_deref());
        // While the service is asked, the key is in no field any more.
        self.state == State::Asking && self.tries_key
            || !self.key.read(cx).text().is_empty()
            || self.is_another(cx) && self.address.read(cx).text() != address.unwrap_or_default()
            || self.searching && !self.search.read(cx).text().is_empty()
    }

    /// Shows the AI that was chosen elsewhere. What the person is typing here goes first.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.preferences.read(cx).settings().ai.clone();
        if now == self.kept || self.is_being_typed(cx) {
            return;
        }
        let at = now.as_ref().map(place);
        self.kept = now;
        if at == self.at && matches!(self.state, State::Works(_)) {
            return self.show_models(cx);
        }
        let address = at.as_ref().and_then(|at| at.address.clone());
        let chosen = at.as_ref().map(|at| match at.address {
            None => add(&at.name, &mut self.services),
            Some(_) => self.services.len(),
        });
        let names = names(&self.services);
        self.service
            .update(cx, |pick, cx| pick.set_options(names, chosen, cx));
        self.address.update(cx, |field, cx| match &address {
            Some(address) => field.set_text(address, cx),
            None => field.clear(cx),
        });
        self.searching = false;
        self.offered.clear();
        (self.at, self.state, self._asking) = (at, State::Nothing, None);
        if self.is_shown {
            self.connect(None, window, cx);
        }
    }

    fn choose_service(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.searching = false;
        self.offered.clear();
        self._asking = None;
        self.key.update(cx, |key, cx| key.clear(cx));
        match self.services.get(index) {
            Some(service) => {
                self.at = Some(ServiceAt {
                    name: service.name.clone(),
                    address: None,
                });
                self.connect(None, window, cx);
            }
            None => {
                self.at = None;
                self.state = State::Nothing;
                window.focus(&self.address.read(cx).focus().clone(), cx);
            }
        }
        cx.notify();
    }

    /// One from the long list. From now on it stands in the menu.
    fn choose_found(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let place = add(name, &mut self.services);
        let names = names(&self.services);
        self.service
            .update(cx, |pick, cx| pick.set_options(names, Some(place), cx));
        self.address.update(cx, |address, cx| address.clear(cx));
        self.choose_service(place, window, cx);
    }

    /// Nothing for an address, because no name has one in it.
    fn found_services(&self, words: &str, cx: &App) -> Vec<String> {
        self.preferences.read(cx).home().find_services(words)
    }

    /// With the key that was kept, if there is no new one.
    fn connect(&mut self, key: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.at.clone() else { return };
        self.tries_key = key.is_some();
        let ask = self.preferences.read(cx).home().connect(at, key);
        self.state = State::Asking;
        self._asking = Some(cx.spawn_in(window, async move |this, cx| {
            let answer = cx.background_spawn(async move { ask() }).await;
            let _ = this.update_in(cx, |this, window, cx| this.answered(answer, window, cx));
        }));
        cx.notify();
    }

    /// Until the person has done it, or chooses another one. What stands there changes only when something changed.
    fn look_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._asking = Some(cx.spawn_in(window, async move |this, cx| {
            for look in 0.. {
                let wait = if look < LOOKS { LOOK_AGAIN } else { LATER };
                cx.background_executor().timer(wait).await;
                let ask = this.update(cx, |this, cx| {
                    let at = this.at.clone()?;
                    Some(this.preferences.read(cx).home().connect(at, None))
                });
                let Ok(Some(ask)) = ask else { return };
                let answer = cx.background_spawn(async move { ask() }).await;
                let ends = this.update_in(cx, |this, window, cx| {
                    if answer.is_ok() {
                        this.answered(answer, window, cx);
                        return true;
                    }
                    let waits = this.waits(&answer);
                    if waits != this.state {
                        this.state = waits;
                        cx.notify();
                    }
                    false
                });
                if ends.unwrap_or(true) {
                    return;
                }
            }
        }));
    }

    fn waits(&self, answer: &Connecting) -> State {
        let name = self.at.as_ref().map_or("", |at| &at.name);
        let (words, signs_in) = match answer {
            Err(NotConnected::NotInstalled) => (
                format!(
                    "{name} is not on this computer. Install it and sign in there. I notice it by myself.{NOT_IN_LINUX}"
                ),
                false,
            ),
            Err(NotConnected::NotSignedIn { starts: true }) => (
                format!(
                    "Nobody is signed in to {name} yet. Its own page opens in your browser, and I notice it by myself."
                ),
                true,
            ),
            Err(NotConnected::Failed(why)) => (why.clone(), false),
            _ => (
                format!(
                    "Nobody is signed in to {name} yet. Open it once and sign in there. I notice it by myself."
                ),
                false,
            ),
        };
        State::Waits(Waits {
            words: words.into(),
            signs_in,
        })
    }

    fn sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.at.clone() else { return };
        let start = self.preferences.read(cx).home().sign_in(&at);
        self._asking = Some(cx.spawn_in(window, async move |this, cx| {
            let started = cx.background_spawn(async move { start() }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if let Err(why) = started {
                    this.state = State::Waits(Waits {
                        words: why.into(),
                        signs_in: true,
                    });
                }
                this.look_again(window, cx);
                cx.notify();
            });
        }));
    }

    fn answered(&mut self, answer: Connecting, window: &mut Window, cx: &mut Context<Self>) {
        let wrong = match answer {
            Ok(connected) => {
                self.state = State::Works(connected);
                return self.offer_models(window, cx);
            }
            answer if self.is_agent() => {
                self.state = self.waits(&answer);
                self.look_again(window, cx);
                return cx.notify();
            }
            Err(NotConnected::Failed(why)) => Some(why.into()),
            Err(_) => None,
        };
        self.state = State::WantsKey(wrong);
        window.focus(&self.key.read(cx).focus().clone(), cx);
        cx.notify();
    }

    fn change_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state = State::WantsKey(None);
        window.focus(&self.key.read(cx).focus().clone(), cx);
        cx.notify();
    }

    fn remove_key(&mut self, cx: &mut Context<Self>) {
        let Some(at) = &self.at else { return };
        let forgotten = self.preferences.read(cx).home().forget_key(at);
        self.state = State::WantsKey(forgotten.err().map(Into::into));
        if self.state == State::WantsKey(None) {
            self.preferences.update(cx, |preferences, cx| {
                preferences.change(|it| it.ai = None, cx)
            });
            self.kept = self.preferences.read(cx).settings().ai.clone();
        }
        cx.notify();
    }

    // The model

    fn models(&self) -> &[Model] {
        match &self.state {
            State::Works(connected) => &connected.models,
            _ => &[],
        }
    }

    /// The model that openctrl uses, if it belongs to this service.
    fn chosen(&self, cx: &App) -> Option<Model> {
        let ai = self.preferences.read(cx).settings().ai.as_ref()?;
        if Some(place(ai)) != self.at {
            return None;
        }
        let known = self.models().iter().find(|model| model.id == ai.model);
        Some(known.cloned().unwrap_or_else(|| only_named(&ai.model)))
    }

    /// The model that the person used with this service before, if it is still offered.
    fn used_before(&self, cx: &App) -> Option<Model> {
        let before = &self.preferences.read(cx).settings().ais_before;
        let before = before.iter().find(|ai| Some(place(ai)) == self.at)?;
        let models = self.models();
        match models.iter().find(|model| model.id == before.model) {
            None if models.is_empty() => Some(only_named(&before.model)),
            found => found.cloned(),
        }
    }

    fn offer_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let models = self.models();
        let only = models.first().filter(|_| models.len() == 1);
        let first = models.iter().find(|model| model.first).or(only).cloned();
        let first = self.used_before(cx).or(first);
        match (self.chosen(cx), first) {
            (Some(_), _) => {
                self.show_models(cx);
                cx.emit(Works);
            }
            (None, Some(first)) => self.choose_model(first, cx),
            (None, None) => self.look_for_model(window, cx),
        }
    }

    fn show_models(&mut self, cx: &mut Context<Self>) {
        self.searching = false;
        let first = self.models().iter().filter(|model| model.first);
        self.offered = first.cloned().collect();
        let chosen = self.chosen(cx);
        if let Some(chosen) = &chosen
            && !self.offered.iter().any(|model| model.id == chosen.id)
        {
            self.offered.insert(0, chosen.clone());
        }
        let names = self.offered.iter().map(|model| model.name.clone().into());
        let names = names.chain([ANOTHER_MODEL.into()]).collect();
        let place = chosen.and_then(|chosen| {
            let same = |model: &Model| model.id == chosen.id;
            self.offered.iter().position(same)
        });
        self.model
            .update(cx, |pick, cx| pick.set_options(names, place, cx));
        cx.notify();
    }

    fn look_for_model(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.searching = true;
        self.search.update(cx, |search, cx| search.clear(cx));
        window.focus(&self.search.read(cx).focus().clone(), cx);
        cx.notify();
    }

    /// Before a word is typed, those that can work an app come first.
    fn found(&self, cx: &App) -> Vec<Model> {
        let words = self.search.read(cx).text().trim().to_lowercase();
        let fits = |model: &&Model| {
            model.id.to_lowercase().contains(&words) || model.name.to_lowercase().contains(&words)
        };
        let mut found: Vec<Model> = self.models().iter().filter(fits).cloned().collect();
        if words.is_empty() {
            found.sort_by_key(|model| match model.uses_tools {
                Some(true) => 0,
                None => 1,
                Some(false) => 2,
            });
        }
        found.truncate(MOST_FOUND);
        found
    }

    /// Whether the models run on this computer. A service that openctrl knows needs a key everywhere else.
    fn is_here(&self) -> bool {
        match (&self.at, &self.state) {
            (Some(at), State::Works(connected)) => match &at.address {
                Some(address) => is_here(address),
                None => !connected.has_key && !self.is_agent(),
            },
            _ => false,
        }
    }

    fn about_models(&self) -> String {
        match self.models().len() {
            0 if self.is_here() => {
                "There is no model yet. Get one in that program and choose the service again, or enter a name.".into()
            }
            0 => "This service does not list its models, so enter the name of one.".into(),
            1 => "There is only this one, but you can enter another name.".into(),
            count => format!("There are {count}. Choose one, or type a part of the name."),
        }
    }

    /// Return was pressed in the field. A service that lists nothing may know this name all the same.
    fn submitted_model(&mut self, text: &str, cx: &mut Context<Self>) {
        let text = text.trim();
        let words = text.to_lowercase();
        let models = self.models();
        let exact = models.iter().find(|model| model.id == text);
        let near = models.iter().find(|model| {
            model.id.to_lowercase().contains(&words) || model.name.to_lowercase().contains(&words)
        });
        let model = exact.or(near).cloned();
        self.choose_model(model.unwrap_or_else(|| only_named(text)), cx);
    }

    fn choose_model(&mut self, model: Model, cx: &mut Context<Self>) {
        let Some(at) = self.at.clone() else { return };
        let choice = AiChoice {
            provider: at.name,
            address: at.address,
            model: model.id,
        };
        self.preferences.update(cx, |preferences, cx| {
            preferences.change(|settings| settings.think_with(choice), cx)
        });
        self.kept = self.preferences.read(cx).settings().ai.clone();
        self.show_models(cx);
        cx.emit(Works);
    }

    // What it looks like

    fn button(
        &self,
        label: impl Into<SharedString>,
        name: impl Into<SharedString>,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        let press = cx.listener(move |this, _, window, cx| press(this, window, cx));
        Button::new(label, Kind::Quiet, &self.theme, press)
            .named(name)
            .in_window()
    }

    /// Whether the last one in the list is chosen.
    fn is_another(&self, cx: &App) -> bool {
        self.service.read(cx).chosen() == Some(self.services.len())
    }

    fn about_service(&self, cx: &App) -> SharedString {
        let named = |name: &str| self.services.iter().find(|service| service.name == name);
        match &self.at {
            _ if self.is_another(cx) => format!(
                "openctrl knows {} more by name, so type a part of it. Any other works by its address, if it understands the \
                 common format of OpenAI.",
                self.preferences.read(cx).home().more_services()
            )
            .into(),
            None => "The company or the program whose AI you want to use.".into(),
            Some(at) => match named(&at.name) {
                Some(Service {
                    agent: Some(agent), ..
                }) => agent.about.clone().into(),
                Some(service) if service.tested => "Tested with this version of openctrl.".into(),
                _ => "It should work, but nobody tested it with this version yet.".into(),
            },
        }
    }

    fn service_row(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let another = self.is_another(cx);
        let text = self.about_service(cx);
        let menu = row("Service", text, theme, self.service.clone());
        let address = || {
            let words = self.address.read(cx).text().trim().to_string();
            let found = self.found_services(&words, cx).into_iter().take(MOST_FOUND);
            let found = found.map(|name| {
                let label = format!("Use {name}");
                let choose = self.button("Use", label, cx, {
                    let name = name.clone();
                    move |this, window, cx| this.choose_found(&name, window, cx)
                });
                row(name, "", theme, choose)
            });
            let found: Vec<_> = found.collect();
            let list = (!found.is_empty()).then(|| rows(found, theme));
            let field = field(self.address.clone(), theme).debug_selector(|| "address".into());
            div().flex().flex_col().child(field).children(list)
        };
        let room = || small(ROOM, theme).debug_selector(|| "room".into());
        let below = (another || self.is_here()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .children(another.then(address))
                .children(self.is_here().then(room))
        });
        with(menu, below)
    }

    fn sign_in_row(&self, at: &ServiceAt, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let name = &at.name;
        const SIGN_IN: &str = "Sign-in";
        match &self.state {
            State::Works(_) => {
                let text = format!(
                    "You are signed in to {name}. That stays there, and openctrl never sees it."
                );
                row(SIGN_IN, text, theme, div())
            }
            State::Waits(waits) => {
                let sign_in = waits
                    .signs_in
                    .then(|| self.button("Sign in", "Sign in", cx, Self::sign_in).main());
                let text = waits.words.clone();
                row(SIGN_IN, text, theme, div().children(sign_in)).debug_selector(|| "waits".into())
            }
            _ => row(SIGN_IN, format!("Asking {name}."), theme, div()),
        }
    }

    fn key_row(&self, at: &ServiceAt, cx: &mut Context<Self>) -> Div {
        if self.is_agent() {
            return self.sign_in_row(at, cx);
        }
        let theme = &self.theme;
        let name = &at.name;
        let store = if cfg!(target_os = "macos") {
            "Works. It is kept in the key store of your Mac, and nowhere else."
        } else {
            "Works. It is kept in the key store of Windows, and nowhere else."
        };
        match &self.state {
            State::Nothing | State::Asking | State::Waits(_) => {
                row("API key", format!("Asking {name}."), theme, div())
            }
            State::Works(connected) if !connected.has_key => {
                row("API key", format!("{name} needs none."), theme, div())
            }
            State::Works(_) => {
                let change = self.button("Change", "Change the key", cx, Self::change_key);
                let remove = self.button("Remove", "Remove the key", cx, |this, _, cx| {
                    this.remove_key(cx);
                });
                let both = div().flex().gap(px(8.0)).child(change).child(remove);
                row("API key", store, theme, both)
            }
            State::WantsKey(wrong) => {
                let connect = self.button("Connect", "Connect", cx, |this, window, cx| {
                    let key = this.key.update(cx, |key, cx| {
                        let text = key.text().to_string();
                        key.clear(cx);
                        text
                    });
                    this.connect((!key.is_empty()).then_some(key), window, cx);
                });
                let text = format!("You get one on the website of {name}.");
                let row = row("API key", text, theme, connect.main());
                let wrong = wrong.clone().map(|wrong| {
                    small(wrong, theme)
                        .debug_selector(|| "wrong".into())
                        .text_color(theme.danger)
                });
                let below = div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(field(self.key.clone(), theme))
                    .children(wrong);
                with(row, Some(below))
            }
        }
    }

    fn about(&self, model: &Model) -> String {
        match self.agent().is_some_and(|agent| agent.on_a_plan) {
            // Its tools are off anyway, and there is no price.
            true if model.sees != Some(false) => "Part of your plan.".into(),
            _ => about(model),
        }
    }

    fn model_row(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        if !self.searching {
            let text = self.chosen(cx).map(|model| self.about(&model));
            return row("Model", text.unwrap_or_default(), theme, self.model.clone());
        }
        let found = self.found(cx).into_iter().map(|model| {
            let choose = self.button("Use", format!("Use {}", model.name), cx, {
                let model = model.clone();
                move |this, _, cx| this.choose_model(model.clone(), cx)
            });
            row(model.name.clone(), self.about(&model), theme, choose)
        });
        let below = div()
            .flex()
            .flex_col()
            .child(field(self.search.clone(), theme))
            .child(rows(found.collect(), theme));
        with(row("Model", self.about_models(), theme, div()), Some(below))
    }
}

fn names(services: &[Service]) -> Vec<SharedString> {
    let names = services.iter().map(|service| service.name.clone().into());
    names.chain([ANOTHER_SERVICE.into()]).collect()
}

/// Says where it stands. One from the long list was not there before.
fn add(name: &str, services: &mut Vec<Service>) -> usize {
    let place = services.iter().position(|service| service.name == name);
    place.unwrap_or_else(|| {
        services.push(Service {
            name: name.into(),
            tested: false,
            agent: None,
        });
        services.len() - 1
    })
}

fn place(ai: &AiChoice) -> ServiceAt {
    ServiceAt {
        name: ai.provider.clone(),
        address: ai.address.clone(),
    }
}

/// The part of an address that a person knows a service by.
fn host(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split('/').next().unwrap_or(rest)
}

fn is_here(address: &str) -> bool {
    let host = host(address);
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(rest),
        None => host.split(':').next().unwrap_or(host),
    };
    let number = name.parse::<std::net::IpAddr>();
    name == "localhost" || number.is_ok_and(|number| number.is_loopback())
}

/// Nothing is known about it.
fn only_named(id: &str) -> Model {
    Model {
        id: id.into(),
        name: id.into(),
        ..Model::default()
    }
}

fn about(model: &Model) -> String {
    let can = match (model.uses_tools, model.sees) {
        (Some(false), _) => "Can’t use tools, so it will often fail.",
        (_, Some(false)) => {
            "Gets no pictures, so it often gets lost in apps that describe themselves badly."
        }
        (Some(true), Some(true)) => "Can see pictures and use tools.",
        _ => "The service does not say whether it can see pictures and use tools.",
    };
    let price = match model.price {
        None => String::new(),
        Some((0.0, 0.0)) => " Costs nothing.".into(),
        Some((sent, received)) => {
            format!(" A million tokens cost ${sent:.2} sent and ${received:.2} received.")
        }
    };
    format!("{can}{price}")
}

impl Render for AiForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = vec![self.service_row(cx)];
        if let Some(at) = self.at.clone() {
            list.push(self.key_row(&at, cx));
        }
        if matches!(self.state, State::Works(_)) {
            list.push(self.model_row(cx));
        }
        rows(list, &self.theme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::home::tests::{FakeHome, preferences};
    use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle, size};
    use openctrl_core::settings::Settings;
    use std::rc::Rc;

    struct Desk {
        home: Rc<FakeHome>,
        preferences: Entity<Preferences>,
        window: WindowHandle<AiForm>,
    }

    fn model(id: &str, first: bool) -> Model {
        Model {
            id: id.into(),
            name: format!("The {id}"),
            first,
            sees: Some(true),
            uses_tools: Some(true),
            price: Some((0.1, 0.5)),
        }
    }

    fn works(models: Vec<Model>, has_key: bool) -> Connecting {
        Ok(Connected { models, has_key })
    }

    impl Desk {
        fn new(ai: Option<AiChoice>, cx: &mut TestAppContext) -> Desk {
            let home = Rc::new(FakeHome {
                first: Settings {
                    ai,
                    ..Settings::default()
                },
                ..FakeHome::default()
            });
            let preferences = cx.update(|cx| preferences(home.clone(), cx));
            let shown = preferences.clone();
            let window = cx.add_window(|window, cx| {
                let mut form = AiForm::new(shown, &Theme::new(false, None), window, cx);
                form.show(window, cx);
                form
            });
            cx.run_until_parked();
            Desk {
                home,
                preferences,
                window,
            }
        }

        fn about_service(&self, cx: &mut TestAppContext) -> SharedString {
            let form = self.window.read_with(cx, |form, cx| form.about_service(cx));
            form.unwrap()
        }

        fn answers(&self, at: &str, answer: Connecting) {
            self.home.answers.borrow_mut().insert(at.into(), answer);
        }

        fn view<'a>(&self, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
            let view = VisualTestContext::from_window(self.window.into(), cx).into_mut();
            view.simulate_resize(size(px(560.0), px(700.0)));
            view
        }

        fn click(&self, name: &'static str, cx: &mut TestAppContext) {
            let view = self.view(cx);
            let place = view.debug_bounds(name).expect(name).center();
            view.simulate_click(place, Modifiers::none());
            view.run_until_parked();
        }

        fn shows(&self, name: &'static str, cx: &mut TestAppContext) -> bool {
            self.view(cx).debug_bounds(name).is_some()
        }

        fn choose(&self, menu: &'static str, option: &'static str, cx: &mut TestAppContext) {
            self.click(menu, cx);
            self.click(option, cx);
        }

        fn write(&self, text: &str, cx: &mut TestAppContext) {
            cx.simulate_input(self.window.into(), text);
            cx.run_until_parked();
        }

        fn keys(&self, keys: &str, cx: &mut TestAppContext) {
            cx.simulate_keystrokes(self.window.into(), keys);
            cx.run_until_parked();
        }

        fn ai(&self, cx: &TestAppContext) -> Option<AiChoice> {
            self.preferences
                .read_with(cx, |preferences, _| preferences.settings().ai.clone())
        }

        fn state(&self, cx: &mut TestAppContext) -> State {
            self.window
                .read_with(cx, |form, _| form.state.clone())
                .unwrap()
        }

        fn about_models(&self, cx: &mut TestAppContext) -> String {
            self.window
                .read_with(cx, |form, _| form.about_models())
                .unwrap()
        }

        /// By voice, so not in this window.
        fn says(&self, ai: AiChoice, cx: &mut TestAppContext) {
            let mut settings = self
                .preferences
                .read_with(cx, |it, _| it.settings().clone());
            settings.think_with(ai);
            *self.home.changed.borrow_mut() = Some(settings);
            self.preferences.update(cx, |it, cx| it.catch_up(cx));
            cx.run_until_parked();
        }

        /// What stands in both menus.
        fn shown(&self, cx: &mut TestAppContext) -> Vec<SharedString> {
            let read = |form: &AiForm, cx: &App| {
                let menus = [&form.service, &form.model].map(|pick| pick.read(cx).chosen_name());
                menus.into_iter().flatten().collect()
            };
            self.window.read_with(cx, read).unwrap()
        }

        fn has_words(&self, cx: &mut TestAppContext) -> bool {
            let read = |form: &AiForm, cx: &App| form.has_words(cx);
            self.window.read_with(cx, read).unwrap()
        }

        fn tried(&self) -> Vec<(String, Option<String>)> {
            self.home.tried.borrow().clone()
        }
    }

    fn choice(provider: &str, address: Option<&str>, model: &str) -> AiChoice {
        AiChoice {
            provider: provider.into(),
            address: address.map(Into::into),
            model: model.into(),
        }
    }

    #[cfg(target_os = "macos")] // only there, pictures are drawn
    impl AiForm {
        pub fn search_for_test(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
            self.look_for_model(window, cx);
            self.search
                .update(cx, |search, cx| search.set_text(text, cx));
        }
    }

    #[gpui::test]
    fn a_service_a_key_and_the_first_model_is_chosen(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        assert_eq!(desk.state(cx), State::Nothing);
        assert!(desk.tried().is_empty(), "nobody chose a service yet");
        desk.choose("Service", "Big AI", cx);
        assert_eq!(desk.state(cx), State::WantsKey(None));
        assert_eq!(desk.ai(cx), None);
        let models = vec![
            model("small", true),
            model("large", true),
            model("odd", false),
        ];
        desk.answers("Big AI", works(models, true));
        desk.write("my-key", cx); // the field has the keyboard by itself
        desk.keys("enter", cx);
        assert_eq!(desk.tried()[1], ("Big AI".into(), Some("my-key".into())));
        assert_eq!(desk.ai(cx), Some(choice("Big AI", None, "small")));
        desk.choose("Model", "The large", cx);
        assert_eq!(desk.ai(cx), Some(choice("Big AI", None, "large")));
    }

    #[gpui::test]
    fn going_back_to_a_service_takes_the_model_that_was_used_there(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        let models = || vec![model("small", true), model("large", true)];
        desk.answers("Big AI", works(models(), true));
        desk.answers("Router", works(models(), true));
        desk.choose("Service", "Big AI", cx);
        desk.choose("Model", "The large", cx);
        desk.choose("Service", "Router", cx);
        assert_eq!(desk.ai(cx), Some(choice("Router", None, "small")));
        desk.choose("Service", "Big AI", cx);
        assert_eq!(desk.ai(cx), Some(choice("Big AI", None, "large")));
        // The service has given it up since then.
        desk.choose("Service", "Router", cx);
        desk.answers("Big AI", works(vec![model("small", true)], true));
        desk.choose("Service", "Big AI", cx);
        assert_eq!(desk.ai(cx), Some(choice("Big AI", None, "small")));
    }

    #[gpui::test]
    fn an_ai_that_was_chosen_by_voice_shows_at_once(cx: &mut TestAppContext) {
        let desk = Desk::new(Some(choice("Router", None, "small")), cx);
        let models = || vec![model("small", true), model("large", true)];
        desk.answers("Big AI", works(models(), true));
        desk.says(choice("Big AI", None, "large"), cx);
        assert_eq!(desk.shown(cx), ["Big AI", "The large"]);
        // Another model of the same service, and one with an address.
        desk.says(choice("Big AI", None, "small"), cx);
        assert_eq!(desk.shown(cx), ["Big AI", "The small"]);
        let here = "http://localhost:1234/v1";
        desk.answers(here, works(models(), false));
        desk.says(choice("localhost:1234", Some(here), "large"), cx);
        assert_eq!(desk.shown(cx), [ANOTHER_SERVICE, "The large"]);
        assert!(!desk.has_words(cx), "nobody has typed anything");
        // One from the long list was not in the menu before.
        desk.answers("Far AI", works(models(), true));
        desk.says(choice("Far AI", None, "small"), cx);
        assert_eq!(desk.shown(cx), ["Far AI", "The small"]);
    }

    #[gpui::test]
    fn a_key_that_is_being_typed_stays_whatever_is_said(cx: &mut TestAppContext) {
        let desk = Desk::new(Some(choice("Router", None, "small")), cx);
        desk.choose("Service", "Big AI", cx);
        desk.write("half-a-k", cx);
        let tried = desk.tried().len();
        desk.says(choice("Far AI", None, "small"), cx);
        assert_eq!(desk.tried().len(), tried);
        assert_eq!(desk.state(cx), State::WantsKey(None));
        assert!(desk.has_words(cx));
    }

    #[gpui::test]
    fn a_wrong_key_changes_nothing_and_says_why(cx: &mut TestAppContext) {
        let before = choice("Router", None, "a/b");
        let desk = Desk::new(Some(before.clone()), cx);
        desk.choose("Service", "Big AI", cx);
        let wrong = "Big AI refused this key.";
        desk.answers("Big AI", Err(NotConnected::Failed(wrong.into())));
        desk.write("my-key", cx);
        desk.click("Connect", cx);
        assert_eq!(desk.state(cx), State::WantsKey(Some(wrong.into())));
        assert!(desk.shows("wrong", cx));
        assert_eq!(desk.ai(cx), Some(before), "the old one still works");
    }

    #[gpui::test]
    fn a_long_list_is_searched(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        let models = ["a/one", "a/two", "b/two"].map(|id| model(id, false));
        desk.answers("Router", works(models.into(), true));
        desk.choose("Service", "Router", cx);
        assert_eq!(
            desk.ai(cx),
            None,
            "openctrl does not choose one of hundreds"
        );
        desk.write("TWO", cx);
        assert!(desk.shows("Use The a/two", cx) && desk.shows("Use The b/two", cx));
        assert!(!desk.shows("Use The a/one", cx));
        desk.click("Use The b/two", cx);
        assert_eq!(desk.ai(cx), Some(choice("Router", None, "b/two")));
        assert!(!desk.shows("Use The a/two", cx));
        // It can be changed later.
        desk.choose("Model", ANOTHER_MODEL, cx);
        desk.write("one", cx);
        desk.keys("enter", cx);
        assert_eq!(desk.ai(cx), Some(choice("Router", None, "a/one")));
    }

    #[gpui::test]
    fn some_models_are_shown_before_a_word_is_typed(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        let able = |id, uses_tools| Model {
            uses_tools,
            ..model(id, false)
        };
        let models = vec![
            able("clumsy", Some(false)),
            able("unknown", None),
            able("one", Some(true)),
            able("two", Some(true)),
            able("three", Some(true)),
        ];
        desk.answers("Router", works(models, true));
        desk.choose("Service", "Router", cx);
        assert_eq!(desk.ai(cx), None);
        for name in [
            "Use The one",
            "Use The two",
            "Use The three",
            "Use The unknown",
        ] {
            assert!(desk.shows(name, cx), "{name}");
        }
        assert!(!desk.shows("Use The clumsy", cx), "it would often fail");
        desk.click("Use The two", cx);
        assert_eq!(desk.ai(cx), Some(choice("Router", None, "two")));
    }

    #[gpui::test]
    fn the_only_model_is_taken_by_itself(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        desk.answers("Router", works(vec![model("small:4b", false)], false));
        desk.choose("Service", "Router", cx);
        assert_eq!(desk.ai(cx), Some(choice("Router", None, "small:4b")));
        // Whoever looks for another one still finds the field.
        desk.choose("Model", ANOTHER_MODEL, cx);
        assert_eq!(
            desk.about_models(cx),
            "There is only this one, but you can enter another name."
        );
        desk.write("large:9b", cx);
        desk.keys("enter", cx);
        assert_eq!(desk.ai(cx), Some(choice("Router", None, "large:9b")));
    }

    #[gpui::test]
    fn a_server_on_this_computer_says_what_it_needs(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        desk.answers("Router", works(vec![], false));
        desk.choose("Service", "Router", cx);
        assert!(desk.about_models(cx).contains("no model yet"));
        assert!(desk.shows("room", cx));
        // A service on the web is another matter.
        desk.answers("Big AI", works(vec![], true));
        desk.choose("Service", "Big AI", cx);
        assert!(desk.about_models(cx).contains("does not list"));
        assert!(!desk.shows("room", cx));
    }

    #[test]
    fn this_computer_is_known_by_its_address() {
        for here in [
            "http://localhost:9000/v1",
            "http://127.0.0.1",
            "http://[::1]:8080/v1",
        ] {
            assert!(is_here(here), "{here}");
        }
        for away in [
            "https://localhost.example.com/v1",
            "http://192.0.2.7:9000",
            "https://example.com",
        ] {
            assert!(!is_here(away), "{away}");
        }
    }

    #[gpui::test]
    fn another_service_needs_its_address_and_the_name_of_a_model(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        let at = "http://localhost:9000/v1";
        desk.answers(at, works(vec![], false));
        assert!(!desk.shows("address", cx), "nothing is chosen yet");
        desk.choose("Service", ANOTHER_SERVICE, cx);
        assert!(desk.shows("address", cx));
        assert!(desk.tried().is_empty());
        desk.write(at, cx);
        desk.keys("enter", cx);
        assert_eq!(desk.tried(), [(at.into(), None)]);
        desk.write("my-model:4b", cx);
        desk.keys("enter", cx);
        let expected = choice("localhost:9000", Some(at), "my-model:4b");
        assert_eq!(desk.ai(cx), Some(expected));
    }

    #[gpui::test]
    fn many_other_services_are_found_by_name(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        desk.answers("Far AI", works(vec![model("newest", true)], true));
        desk.choose("Service", ANOTHER_SERVICE, cx);
        assert!(!desk.shows("Use Far AI", cx), "nothing was typed yet");
        desk.write("far", cx);
        assert!(desk.shows("Use Far AI", cx) && desk.shows("Use Farther AI", cx));
        assert!(!desk.shows("Use Quick AI", cx));
        desk.click("Use Far AI", cx);
        assert_eq!(desk.tried(), [("Far AI".into(), None)]);
        assert_eq!(desk.ai(cx), Some(choice("Far AI", None, "newest")));
        // Its name stands in the menu now, and the field is gone.
        assert!(!desk.shows("address", cx));
        desk.choose("Service", "Big AI", cx);
        desk.choose("Service", "Far AI", cx);
        assert_eq!(desk.tried().last(), Some(&("Far AI".into(), None)));
        desk.choose("Service", ANOTHER_SERVICE, cx);
        assert!(!desk.shows("Use Far AI", cx), "the words from before");
    }

    #[gpui::test]
    fn return_takes_the_service_with_this_name(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        // Of two, the one that is called exactly like that.
        for (words, name) in [("quick ai", "Quick AI"), ("qui", "Quick AI Plus")] {
            desk.choose("Service", ANOTHER_SERVICE, cx);
            desk.write(words, cx);
            desk.keys("enter", cx);
            assert_eq!(desk.tried().last(), Some(&(name.into(), None)));
        }
        // What is no name can only be an address, and whoever is asked says what is wrong with it.
        desk.choose("Service", ANOTHER_SERVICE, cx);
        desk.write("nobody", cx);
        desk.keys("enter", cx);
        assert_eq!(desk.tried().last(), Some(&("nobody".into(), None)));
    }

    #[gpui::test]
    fn a_service_from_the_long_list_is_shown_when_the_settings_open_again(cx: &mut TestAppContext) {
        let before = choice("Quick AI", None, "large");
        let desk = Desk::new(Some(before.clone()), cx);
        assert_eq!(desk.tried(), [("Quick AI".into(), None)]);
        assert!(!desk.shows("address", cx));
        let chosen = |form: &AiForm, cx: &App| form.service.read(cx).chosen_name();
        let chosen = desk.window.read_with(cx, chosen).unwrap();
        assert_eq!(chosen.as_deref(), Some("Quick AI"));
        assert_eq!(desk.ai(cx), Some(before));
        // One with an address is no name for the menu.
        let desk = Desk::new(
            Some(choice("Mine", Some("https://ai.example/v1"), "large")),
            cx,
        );
        assert!(desk.shows("address", cx));
        let names =
            |form: &AiForm, _: &App| form.services.iter().any(|service| service.name == "Mine");
        assert!(!desk.window.read_with(cx, names).unwrap());
    }

    #[gpui::test]
    fn what_was_chosen_before_is_shown_and_checked(cx: &mut TestAppContext) {
        let before = choice("Big AI", None, "large");
        let desk = Desk::new(Some(before.clone()), cx);
        assert_eq!(desk.tried(), [("Big AI".into(), None)]);
        assert_eq!(desk.state(cx), State::WantsKey(None));
        let models = vec![model("small", true), model("large", true)];
        desk.answers("Big AI", works(models, true));
        desk.click("Connect", cx); // the key is in the key store after all
        assert_eq!(desk.ai(cx), Some(before), "and not the first model");
        assert!(desk.shows("Change the key", cx));
    }

    #[gpui::test]
    fn a_key_can_be_changed_and_removed(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        desk.answers("Big AI", works(vec![model("small", true)], true));
        desk.choose("Service", "Big AI", cx);
        assert!(desk.ai(cx).is_some());
        desk.click("Change the key", cx);
        desk.write("new-key", cx);
        desk.keys("enter", cx);
        let last = desk.tried().last().cloned();
        assert_eq!(last, Some(("Big AI".into(), Some("new-key".into()))));
        desk.click("Remove the key", cx);
        assert_eq!(*desk.home.forgot.borrow(), ["Big AI"]);
        assert_eq!(desk.ai(cx), None);
        assert_eq!(desk.state(cx), State::WantsKey(None));
    }

    /// Or a new start of openctrl would lose it.
    #[gpui::test]
    fn it_is_known_what_was_typed_and_is_not_kept_yet(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        let has_words = |cx: &TestAppContext| {
            let read = |form: &AiForm, cx: &App| form.has_words(cx);
            desk.window.read_with(cx, read).unwrap()
        };
        desk.choose("Service", "Big AI", cx);
        assert!(!has_words(cx));
        desk.write("my-key", cx);
        assert!(has_words(cx));
        desk.answers("Big AI", works(vec![model("small", true)], true));
        cx.simulate_keystrokes(desk.window.into(), "enter");
        let ask = |form: &mut AiForm, window: &mut Window, cx: &mut Context<AiForm>| {
            form.connect(Some("my-key".into()), window, cx);
            assert!(form.has_words(cx), "the service has not answered yet");
        };
        desk.window.update(cx, ask).unwrap();
        cx.run_until_parked();
        assert!(!has_words(cx), "now it is in the key store");
        desk.choose("Model", ANOTHER_MODEL, cx);
        assert!(!has_words(cx));
        desk.write("lar", cx);
        assert!(has_words(cx));
        let at = "http://localhost:9000/v1";
        desk.choose("Service", ANOTHER_SERVICE, cx);
        assert!(!has_words(cx));
        desk.write(at, cx);
        assert!(has_words(cx));
        desk.keys("enter", cx);
        assert!(has_words(cx), "nobody answers there, so it is not kept");
        desk.answers(at, works(vec![model("one", true)], false));
        desk.click("Connect", cx);
        assert!(desk.ai(cx).is_some_and(|ai| ai.address.is_some()));
        assert!(!has_words(cx));
    }

    /// Whoever changes their mind must not get the first service because it was slower.
    /// What the person has to do is said, and openctrl notices by itself when it is done.
    #[gpui::test]
    fn an_agent_that_is_not_ready_is_looked_at_until_it_is(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        let waits = |cx: &mut TestAppContext| match desk.state(cx) {
            State::Waits(waits) => (waits.words.to_string(), waits.signs_in),
            other => panic!("{other:?}"),
        };
        let later = |cx: &mut TestAppContext| {
            cx.executor().advance_clock(LOOK_AGAIN);
            cx.run_until_parked();
        };
        desk.answers("Agent Two", Err(NotConnected::NotInstalled));
        desk.choose("Service", "Agent Two", cx);
        let (words, signs_in) = waits(cx);
        assert!(words.contains("Agent Two is not on this computer") && !signs_in);
        assert_eq!(words.contains("WSL"), cfg!(target_os = "windows"));
        assert!(!desk.shows("Sign in", cx));
        // Now it is there, and openctrl may not start its sign-in.
        desk.answers(
            "Agent Two",
            Err(NotConnected::NotSignedIn { starts: false }),
        );
        later(cx);
        let (words, signs_in) = waits(cx);
        assert!(words.contains("Open it once and sign in there") && !signs_in);
        desk.answers("Agent Two", Err(NotConnected::NotSignedIn { starts: true }));
        later(cx);
        assert!(waits(cx).1);
        desk.click("Sign in", cx);
        assert_eq!(*desk.home.signed_in.borrow(), ["Agent Two"]);
        desk.answers(
            "Agent Two",
            Err(NotConnected::Failed("It is too old.".into())),
        );
        later(cx);
        assert_eq!(waits(cx), ("It is too old.".into(), false));
        assert_eq!(desk.ai(cx), None);
        desk.answers("Agent Two", works(vec![model("small", true)], false));
        later(cx);
        assert_eq!(desk.ai(cx), Some(choice("Agent Two", None, "small")));
        let about = desk.window.read_with(cx, |form, cx| {
            let model = form.chosen(cx).unwrap();
            form.about(&model)
        });
        assert_eq!(about.unwrap(), "Part of your plan.");
        assert_eq!(desk.about_service(cx), "It thinks for you.");
        let looks = desk.tried().len();
        later(cx);
        assert_eq!(desk.tried().len(), looks, "it looks no more");
        // It is no server for models, which would have to be told how much to remember.
        assert!(!desk.shows("room", cx));
        assert!(desk.tried().iter().all(|(_, key)| key.is_none()));
    }

    /// Some agents use services that the person pays by use. Then the model says what is known about it.
    #[gpui::test]
    fn an_agent_without_a_plan_promises_none(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        desk.answers("Agent Three", works(vec![model("small", true)], false));
        desk.choose("Service", "Agent Three", cx);
        assert_eq!(desk.ai(cx), Some(choice("Agent Three", None, "small")));
        let about = desk.window.read_with(cx, |form, cx| {
            let model = form.chosen(cx).unwrap();
            form.about(&model)
        });
        assert!(!about.unwrap().contains("plan"));
        assert_eq!(desk.about_service(cx), "It uses what you connected there.");
    }

    /// To install something can take longer than anybody thinks, and the words still promise that openctrl notices it.
    #[gpui::test]
    fn it_never_stops_to_look_for_an_agent(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        desk.answers("Agent One", Err(NotConnected::NotInstalled));
        desk.choose("Service", "Agent One", cx);
        for _ in 0..LOOKS + 5 {
            cx.executor().advance_clock(LOOK_AGAIN);
            cx.run_until_parked();
        }
        let looks = desk.tried().len();
        assert_eq!(looks, LOOKS as usize + 1, "now it looks less often");
        desk.answers("Agent One", works(vec![model("small", true)], false));
        cx.executor().advance_clock(LATER);
        cx.run_until_parked();
        assert_eq!(desk.tried().len(), looks + 1);
        assert_eq!(desk.ai(cx), Some(choice("Agent One", None, "small")));
    }

    #[gpui::test]
    fn nobody_looks_for_an_agent_after_another_ai_was_chosen(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        desk.home.refuses.set(true);
        desk.answers("Agent One", Err(NotConnected::NotSignedIn { starts: true }));
        desk.choose("Service", "Agent One", cx);
        desk.click("Sign in", cx);
        cx.run_until_parked();
        let State::Waits(waits) = desk.state(cx) else {
            panic!("it does not wait")
        };
        assert_eq!(waits.words, "There is no browser.");
        desk.choose("Service", "Router", cx);
        let looks = desk.tried().len();
        cx.executor().advance_clock(LOOK_AGAIN * 3);
        cx.run_until_parked();
        assert_eq!(desk.tried().len(), looks);
        assert_eq!(desk.state(cx), State::WantsKey(None));
    }

    #[gpui::test]
    fn an_answer_that_comes_too_late_does_not_count(cx: &mut TestAppContext) {
        let desk = Desk::new(None, cx);
        desk.answers("Big AI", works(vec![model("small", true)], true));
        let chosen = desk.window.update(cx, |form, window, cx| {
            let place = |name| {
                form.services
                    .iter()
                    .position(|service| service.name == name)
            };
            let (first, second) = (place("Big AI").unwrap(), place("Router").unwrap());
            form.choose_service(first, window, cx);
            form.choose_service(second, window, cx);
        });
        chosen.unwrap();
        cx.run_until_parked();
        assert_eq!(desk.ai(cx), None);
        assert_eq!(desk.state(cx), State::WantsKey(None));
    }

    #[test]
    fn what_a_model_can_do_is_said_in_plain_words() {
        let text = about(&model("small", true));
        assert_eq!(
            text,
            "Can see pictures and use tools. A million tokens cost $0.10 sent and $0.50 received."
        );
        let blind = Model {
            sees: Some(false),
            price: Some((0.0, 0.0)),
            ..model("small", true)
        };
        assert_eq!(
            about(&blind),
            "Gets no pictures, so it often gets lost in apps that describe themselves badly. Costs nothing."
        );
        let clumsy = Model {
            uses_tools: Some(false),
            price: None,
            ..model("small", true)
        };
        assert!(about(&clumsy).starts_with("Can’t use tools, so it will often fail."));
        let unknown = Model {
            sees: None,
            uses_tools: None,
            price: None,
            ..model("small", true)
        };
        assert_eq!(
            about(&unknown),
            "The service does not say whether it can see pictures and use tools."
        );
    }
}
