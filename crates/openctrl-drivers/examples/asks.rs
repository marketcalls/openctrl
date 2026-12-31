//! What openctrl makes of many everyday requests, with the real safety rules and a pretend computer. Nothing on the screen moves.
//!
//! `cargo run -p openctrl-drivers --example asks -- COMPUTER REQUESTS [AGENT MODEL TURNS]`
//!
//! COMPUTER is a file with one JSON object: the system, its apps, and what they and some sites show. REQUESTS has one JSON object
//! in each line, with an `id` and `words`, and perhaps the `scene` in front and what they said `before`. Without an agent it says
//! only what openctrl does without any AI. With one, the agent gets the rest, and is asked at most TURNS times for each. One line of
//! JSON comes out for each request.
//!
//! In a scene, `{words}` stands for what was searched for. What the pretend computer cannot really do, it only says it did. So this
//! shows whether the steps are the right ones, not whether they work.

use openctrl_core::action::Action;
use openctrl_core::ai::{Ai, AiTrouble, Reply, Request, Step, Usage};
use openctrl_core::safety::{Approved, Question, Rules, Told, Verdict};
use openctrl_core::screen::{
    Control, ControlId, Desktop, Field, Look, Place, Role, Running, Settled, Signal, Target,
    Trouble, Window, WindowId,
};
use openctrl_core::task::{Budget, Computer, Consent, Earlier, End, Person, Rest, System, Worker};
use openctrl_core::touch::Touch;
use openctrl_core::{
    App, Meaning, Scene, Wish, about_itself, asks_for_the_browser, meant, short, touch,
};
use openctrl_drivers::{AgentKind, OwnAgent};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::ops::ControlFlow;
use std::path::Path;
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (computer, requests, agent) = match &words[..] {
        [computer, requests] => (computer, requests, None),
        [computer, requests, agent, model, turns] => {
            (computer, requests, Some((agent, model, turns.parse()?)))
        }
        _ => return Err("COMPUTER REQUESTS [AGENT MODEL TURNS]".into()),
    };
    let computer: Value = serde_json::from_str(&std::fs::read_to_string(computer)?)?;
    let folder = std::env::temp_dir().join("openctrl-asks");
    std::fs::create_dir_all(&folder)?;
    let agent = match agent {
        Some((name, model, turns)) => {
            let kind = AgentKind::named(name).ok_or("There is no such agent")?;
            let program = kind.find().ok_or("This agent is not on this computer")?;
            Some((kind, program, model.clone(), turns))
        }
        None => None,
    };
    for line in std::fs::read_to_string(requests)?.lines() {
        let request: Value = serde_json::from_str(line)?;
        let wish = Wish::from(text(&request["words"]));
        let scene = request["scene"].as_str();
        let shown = Pretend::new(&computer, scene);
        let mut found = json!({ "id": request["id"], "at_once": without_ai(&wish, &shown) });
        if found["at_once"].is_null()
            && let Some((kind, program, model, turns)) = &agent
        {
            let ai = OwnAgent::new(*kind, program, Path::new(&folder), model);
            let before = request["before"].as_str().map(|before| Earlier {
                wish: Wish::from(before),
                end: End::Done("That is done.".into()),
                ago: Duration::from_secs(20),
            });
            let before = before.into_iter().collect();
            found["ai"] = with_ai(&wish, before, &ai, *turns, shown);
        }
        println!("{found}");
    }
    Ok(())
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// Nothing if only an AI can do it.
fn without_ai(wish: &Wish, shown: &Pretend) -> Value {
    let list = shown.computer["apps"].as_array().into_iter().flatten();
    let apps: Vec<_> = list
        .map(|app| App {
            name: text(&app[0]).into(),
            path: text(&app[1]).into(),
        })
        .collect();
    let agents = [
        ("Claude", 0),
        ("Claude Code", 0),
        ("Codex", 1),
        ("ChatGPT", 1),
    ];
    if let Some(itself) = about_itself(wish, &agents) {
        return format!("{itself:?}").into();
    }
    if let Some(short) = short::short(&wish.words) {
        return format!("{short:?}").into();
    }
    if touch::takes_back(&wish.words) || touch::says_it_was_wrong(&wish.words) {
        return "Take back".into();
    }
    if asks_for_the_browser(wish, &apps) {
        return "Open the browser".into();
    }
    match meant(wish, &apps) {
        Meaning::Unknown => Value::Null,
        // If nothing on the screen has this name, the AI gets the words.
        Meaning::Touch(Touch::Named(name, _) | Touch::Chosen { name, .. }) if !shown.has(&name) => {
            Value::Null
        }
        Meaning::Open(app) => format!("Open {}", app.name).into(),
        Meaning::Visit(address) => format!("Visit {}", address.as_str()).into(),
        meaning => format!("{meaning:?}").into(),
    }
}

fn with_ai(
    wish: &Wish,
    before: Vec<Earlier>,
    ai: &dyn Ai,
    turns: u32,
    mut desktop: Pretend,
) -> Value {
    let told = Told {
        words: Some(wish.words.clone()),
        spoken: true,
        ..Told::default()
    };
    let steps = RefCell::new(Vec::new());
    let asks = Asks {
        ai,
        left: Cell::new(turns),
        steps: &steps,
    };
    let rules = Rules::default();
    let judged = RefCell::new(Vec::new());
    let judge = |action: &Action, target: &Target, told: &Told| {
        let verdict = rules.judge(action, target, told);
        let said = match &verdict {
            Verdict::Go(_) => "go".to_owned(),
            Verdict::Ask(question) => format!("ask: {}", question.title),
            Verdict::Never(why) => format!("never: {why}"),
        };
        let judge = format!("{} -> {said}", shown(action, target));
        judged.borrow_mut().push(judge);
        verdict
    };
    let mut person = Away(Vec::new());
    let signal = Signal::default();
    let system = desktop.system;
    let began = Instant::now();
    let mut worker = Worker {
        desktop: &mut desktop,
        ai: &asks,
        person: &mut person,
        judge: &judge,
        signal: &signal,
        budget: Budget::default(),
        computer: Computer {
            system: Some(system),
            today: "Thursday, 31 December 2026, 10:00 (UTC+05:30)".into(),
            itself: "You are the model of the agent that the person chose.".into(),
            thinks: None,
        },
        workshop: None,
        hears: None,
    };
    let report = worker.go_on(Rest::new(told).after(before));
    json!({
        "seconds": began.elapsed().as_secs_f32(),
        "turns": report.turns,
        "steps": steps.take(),
        "judged": judged.take(),
        "did": desktop.did,
        "asked": person.0,
        "outcome": format!("{:?}", report.outcome),
        "tokens": [report.usage.sent_tokens, report.usage.known_tokens, report.usage.received_tokens],
    })
}

/// With names instead of numbers.
fn shown(action: &Action, target: &Target) -> String {
    let mut text = match action {
        Action::OpenUrl(address) => format!("Visit {}", address.as_str()),
        action => format!("{action:?}"),
    };
    for control in [&target.control, &target.drop].into_iter().flatten() {
        let named = format!("{:?} \u{201c}{}\u{201d}", control.role, control.name);
        text = text.replace(&format!("{:?}", control.id), &named);
    }
    format!("{text} in {}", target.app.name)
}

/// Writes down what comes, and ends after so many replies.
struct Asks<'a> {
    ai: &'a dyn Ai,
    left: Cell<u32>,
    steps: &'a RefCell<Vec<String>>,
}

impl Ai for Asks<'_> {
    fn ask(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        let Some(left) = self.left.get().checked_sub(1) else {
            return Err(AiTrouble::Stopped);
        };
        self.left.set(left);
        self.steps.borrow_mut().push("---".into());
        self.ai.ask(request, signal, &mut |step| {
            self.steps.borrow_mut().push(match &step {
                Step::Do(Action::OpenUrl(address)) => format!("Visit {}", address.as_str()),
                step => format!("{step:?}"),
            });
            each(step)
        })
    }

    fn used(&self) -> Usage {
        self.ai.used()
    }

    fn sees(&self) -> bool {
        self.ai.sees()
    }
}

/// Wants no questions and answers none.
struct Away(Vec<String>);

impl Person for Away {
    fn show(&mut self, _scene: Scene) {}

    fn allows(&mut self, question: &Question, _again: bool, _signal: &Signal) -> Consent {
        self.0.push(format!("allow: {}", question.title));
        Consent::No
    }

    fn wants_no_questions(&self) -> bool {
        true
    }

    fn answers(
        &mut self,
        question: &str,
        _about: &str,
        choices: &[String],
        _signal: &Signal,
    ) -> Option<Wish> {
        self.0.push(format!("{question} {choices:?}"));
        None
    }

    fn wait_for_resume(&mut self, _signal: &Signal) {}

    fn added(&mut self) -> Vec<Wish> {
        Vec::new()
    }

    fn waits(&mut self, _time: Duration, _signal: &Signal) {}
}

/// Every app and site shows what the file says, or a window with nothing special in it.
struct Pretend {
    system: System,
    computer: Value,
    front: Window,
    controls: Vec<Control>,
    /// Where a click on a control leads.
    leads: Vec<Option<String>>,
    number: u64,
    did: Vec<String>,
}

impl Pretend {
    fn new(computer: &Value, scene: Option<&str>) -> Pretend {
        let mut pretend = Pretend {
            system: match text(&computer["system"]) {
                "windows" => System::Windows,
                _ => System::Mac,
            },
            computer: computer.clone(),
            front: Window::default(),
            controls: Vec::new(),
            leads: Vec::new(),
            number: 0,
            did: Vec::new(),
        };
        pretend.goes_to(scene.unwrap_or("start"));
        pretend
    }

    fn app(&self, name: &str) -> Option<Running> {
        let mut apps = self.computer["apps"].as_array()?.iter();
        let app = apps.find(|app| text(&app[0]).eq_ignore_ascii_case(name))?;
        Some(Running {
            name: text(&app[0]).into(),
            id: text(&app[1]).into(),
            pid: 400,
        })
    }

    /// `to` is the name of a scene, of an app, or an address. Of the scenes, the longest key that the address holds fits best.
    fn goes_to(&mut self, to: &str) {
        let scenes = self.computer["scenes"].as_object().cloned();
        let scenes = scenes.unwrap_or_default();
        let is_address = to.contains("://");
        let fits = |key: &&String| match is_address {
            true => key.contains('.') && to.contains(key.as_str()),
            false => key.eq_ignore_ascii_case(to),
        };
        let key = scenes.keys().filter(fits).max_by_key(|key| key.len());
        let empty = json!({ "controls": [["Text", "Loading is finished. This page has nothing else for this test."]] });
        let scene = key.map_or(&empty, |key| &scenes[key]);
        let words = to.split_once("search_query=").or(to.split_once("q="));
        let words = words.map(|(_, words)| words.split('&').next().unwrap_or_default());
        let words = words.unwrap_or("Popular songs").replace('+', " ");
        let words = percent_decoded(&words);
        let filled = |text: &str| text.replace("{words}", &words);
        let browser = text(&self.computer["browser"]).to_owned();
        let name = match (scene["app"].as_str(), is_address) {
            (Some(name), _) => name.to_owned(),
            (None, true) => browser.clone(),
            (None, false) => to.to_owned(),
        };
        let address = scene["address"].as_str().or(is_address.then_some(to));
        self.number += 1;
        let place = Place {
            x: 0.0,
            y: 40.0,
            width: 1440.0,
            height: 860.0,
        };
        self.front = Window {
            id: WindowId(self.number),
            app: self.app(&name).unwrap_or_default(),
            title: filled(scene["title"].as_str().unwrap_or(&name)),
            place,
            address: (name == browser).then(|| Ok(address.unwrap_or("about:blank").to_owned())),
            ..Window::default()
        };
        let controls = scene["controls"].as_array().into_iter().flatten();
        let (mut all, mut leads) = (Vec::new(), Vec::new());
        for (at, control) in controls.enumerate() {
            let line = at as f32;
            all.push(Control {
                id: ControlId(self.number as u32 * 1000 + at as u32),
                role: role(text(&control[0])),
                name: filled(text(&control[1])),
                value: control[2].as_str().map(filled),
                enabled: true,
                focused: control[4].as_bool().unwrap_or(false),
                place: Place {
                    x: 200.0,
                    y: 90.0 + line * 28.0,
                    width: 600.0,
                    height: 24.0,
                },
                ..Control::default()
            });
            leads.push(control[3].as_str().map(Into::into));
        }
        (self.controls, self.leads) = (all, leads);
    }

    fn at(&self, id: ControlId) -> Option<usize> {
        self.controls.iter().position(|control| control.id == id)
    }

    /// The windows behind the one in front, each with the name of its app.
    fn others(&self) -> Vec<Window> {
        let open = self.computer["open"].as_array().into_iter().flatten();
        let open = open.map(text).filter(|name| *name != self.front.app.name);
        let window = |(at, name)| Window {
            id: WindowId(900 + at as u64),
            app: self.app(name).unwrap_or_default(),
            title: text(&self.computer["scenes"][name]["title"]).into(),
            place: self.front.place,
            ..Window::default()
        };
        open.enumerate().map(window).collect()
    }

    fn has(&self, name: &str) -> bool {
        let mut controls = self.controls.iter();
        controls.any(|control| control.name.eq_ignore_ascii_case(name))
    }

    /// With what stands in the search field, or with an address in the one of a browser.
    fn leads_to(&self, at: usize) -> Option<String> {
        let searched = |it: &&Control| it.role == Role::TextField && it.value.is_some();
        let field = self.controls.iter().find(searched);
        let value = field.and_then(|it| it.value.clone()).unwrap_or_default();
        if self.controls[at].name.starts_with("Address") {
            let is_address = value.contains('.') && !value.contains(' ');
            return Some(match value.contains("://") {
                true => value,
                false if is_address => format!("https://{value}"),
                false => format!("https://www.google.com/search?q={value}"),
            });
        }
        Some(self.leads[at].clone()?.replace("{words}", &value))
    }

    /// For what this computer cannot really do.
    fn says(&mut self, what: String) {
        let id = self.number as u32 * 1000 + self.controls.len() as u32;
        self.controls.push(Control {
            id: ControlId(id),
            role: Role::Text,
            name: what,
            enabled: true,
            place: self.front.place,
            ..Control::default()
        });
        self.leads.push(None);
    }
}

fn percent_decoded(text: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = text.as_bytes();
    while let [first, after @ ..] = rest {
        let hex = after.get(..2).and_then(|hex| std::str::from_utf8(hex).ok());
        let byte = hex.and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (first, byte) {
            (b'%', Some(byte)) => {
                bytes.push(byte);
                rest = &after[2..];
            }
            _ => {
                bytes.push(*first);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn role(name: &str) -> Role {
    match name {
        "Button" => Role::Button,
        "Link" => Role::Link,
        "TextField" => Role::TextField,
        "TextArea" => Role::TextArea,
        "PasswordField" => Role::PasswordField,
        "CheckBox" => Role::CheckBox,
        "Switch" => Role::Switch,
        "Slider" => Role::Slider,
        "PopUpButton" => Role::PopUpButton,
        "Tab" => Role::Tab,
        "Row" => Role::Row,
        "Cell" => Role::Cell,
        "Heading" => Role::Heading,
        "Image" => Role::Image,
        "MenuItem" => Role::MenuItem,
        "Group" => Role::Group,
        _ => Role::Text,
    }
}

fn control_of(action: &Action) -> Option<ControlId> {
    match action {
        Action::Press(id)
        | Action::Also(id)
        | Action::DoubleClick(id)
        | Action::RightClick(id)
        | Action::Hover(id)
        | Action::SetValue(id, _)
        | Action::Type(id, _)
        | Action::Replace { control: id, .. }
        | Action::Select(id, _)
        | Action::Key(id, _)
        | Action::ReadText(id) => Some(*id),
        Action::Drag { from, .. } | Action::Draw(from, _) => Some(*from),
        Action::Scroll { control, .. } => *control,
        _ => None,
    }
}

impl Desktop for Pretend {
    fn look(&mut self, _picture: bool) -> Result<Look, Trouble> {
        self.number += 1;
        Ok(Look {
            number: self.number,
            front: self.front.app.clone(),
            window: Some(self.front.clone()),
            others: self.others(),
            controls: self.controls.clone(),
            ..Look::default()
        })
    }

    fn find(&mut self, action: &Action, _look: &Look) -> Result<Target, Trouble> {
        let no_app = |name: &str| Trouble::Failed(format!("There is no app called {name} here."));
        let mut target = Target {
            app: self.front.app.clone(),
            window: Some(self.front.clone()),
            complete: true,
            language: Some("en".into()),
            ..Target::default()
        };
        match action {
            Action::OpenApp(name) | Action::CloseApp(name) | Action::Photograph(name, _) => {
                target.app = self.app(name).ok_or_else(|| no_app(name))?;
                target.window = None;
            }
            Action::Adjust(_) => return Ok(Target::default()),
            Action::Menu(names) => {
                target.control = Some(Control {
                    role: Role::MenuItem,
                    name: names.last().cloned().unwrap_or_default(),
                    enabled: true,
                    ..Control::default()
                });
            }
            _ => {}
        }
        if let Some(id) = control_of(action) {
            let at = self.at(id).ok_or(Trouble::Gone)?;
            target.control = Some(self.controls[at].clone());
            target.around = self.controls.iter().map(|it| it.name.clone()).collect();
            let is_field = |it: &&Control| matches!(it.role, Role::TextField | Role::TextArea);
            let field = |it: &Control| Field {
                name: it.name.clone(),
                content: it.value.clone().unwrap_or_default(),
            };
            let fields = self.controls.iter().filter(is_field);
            target.fields = fields.map(field).collect();
        }
        Ok(target)
    }

    fn act(&mut self, approved: Approved, _signal: &Signal) -> Result<Option<String>, Trouble> {
        let action = approved.action();
        self.did.push(shown(action, approved.target()));
        let at = control_of(action).and_then(|id| self.at(id));
        match (action, at) {
            (Action::OpenApp(name), _) => self.goes_to(name),
            (Action::OpenUrl(address), _) => self.goes_to(address.as_str()),
            (Action::FocusWindow(id), _) => {
                let to = self.others().into_iter().find(|window| window.id == *id);
                if let Some(window) = to {
                    self.goes_to(&window.app.name);
                }
            }
            (Action::SetValue(_, text), Some(at)) => self.controls[at].value = Some(text.clone()),
            (Action::Type(_, text), Some(at)) => {
                let value = self.controls[at].value.get_or_insert_default();
                value.push_str(text);
            }
            (Action::ReadText(_), Some(at)) => {
                let control = &self.controls[at];
                return Ok(Some(control.value.clone().unwrap_or(control.name.clone())));
            }
            (Action::Press(_) | Action::DoubleClick(_), Some(at)) => {
                match self.leads_to(at).filter(|_| self.leads[at].is_some()) {
                    Some(to) => self.goes_to(&to),
                    None => self.says(format!("{}: done", self.controls[at].name)),
                }
            }
            (Action::Key(_, keys), Some(at)) if keys.key == "return" => {
                let value = self.controls[at].value.clone().unwrap_or_default();
                match self.leads_to(at) {
                    Some(to) => self.goes_to(&to),
                    None if self.front.app.name == "Terminal" => {
                        let after = "(This pretend computer does not show what the command says.)";
                        self.controls[at].value = Some(format!("{value}\n{after}\nsam@mac ~ % "));
                    }
                    None => self.says("Return: done".into()),
                }
            }
            (Action::Key(_, keys), _) => {
                let held = [
                    (keys.main, "Command "),
                    (keys.shift, "Shift "),
                    (keys.alt, "Option "),
                ];
                let held = held.into_iter().filter(|(is_held, _)| *is_held);
                let held: String = held.map(|(_, name)| name).collect();
                self.says(format!("{held}{}: done", keys.key));
            }
            (Action::Menu(names), _) => self.says(format!("{}: done", names.join(", "))),
            _ => {}
        }
        Ok(None)
    }

    fn settle(&mut self, _limit: Duration) -> Settled {
        Settled::Quiet
    }
}
