//! What openctrl makes of many everyday requests, with the real safety rules and a pretend computer. Nothing on the screen moves.
//!
//! `cargo run -p openctrl-drivers --example asks -- COMPUTER REQUESTS [AGENT MODEL TURNS]`
//!
//! COMPUTER is a file with one JSON object: the system, its apps, and what they and some sites show. REQUESTS has one JSON object
//! in each line, with an `id` and `words`, and perhaps the `scene` in front and what they said `before`. Without an agent it says
//! only what openctrl does without any AI. With one, the agent gets the rest, and is asked at most TURNS times for each. One line of
//! JSON comes out for each request.
//!
//! A scene has a title and controls. Each control is a list: role, name, value, where it leads, and whether it has the keyboard. It
//! leads to another scene or an address, or it begins with one of these:
//!
//! - `+Priya: {text}` adds a line with what was typed and empties the fields. `|` stands between several lines.
//! - `=Play (k)` gives the control another name.
//! - `choose:Small;Large` shows these two, and the one that is pressed becomes its value.
//! - `live:found?q={words}` goes there while somebody types into it, and `filter` leaves only the lines with these words.
//!
//! A role with `?` behind it shows only when the filter finds it. `{words}` stands for what was searched for, `{fields}` for all that
//! was filled in, and `{answer}` for the first of the `answers` whose words are in the search. `menus`, `keys` and `commands` say
//! what an item of a menu, a shortcut and a line in the terminal lead to. What the pretend computer cannot really do, it only says it
//! did. So this shows whether the steps are the right ones, not whether they work.

use openctrl_core::action::{Action, Dial, Keys};
use openctrl_core::ai::{Ai, AiTrouble, Reply, Request, Step, Usage};
use openctrl_core::folder::Folder;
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
        ("Google Gemini", 2),
        ("Gemini", 2),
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
        // As on a computer in India. Where nobody knows how to read a number, the AI gets the words.
        Meaning::Sum(sum) => sum.answer(Some("en-IN")).map_or(Value::Null, Value::from),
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
            ..Computer::default()
        },
        workshop: None,
        hears: None,
        presenter: None,
        decisions: None,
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

    /// Nobody can take a picture of a pretend window.
    fn sees(&self) -> bool {
        false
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
    /// Those that show only when somebody searches for them.
    hidden: Vec<(Control, Option<String>)>,
    /// Those that a filter has taken away.
    filtered: Vec<(Control, Option<String>)>,
    number: u64,
    /// Since the last step. Whoever watches a window looks at it many times.
    looks: u32,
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
            hidden: Vec::new(),
            filtered: Vec::new(),
            number: 0,
            looks: 0,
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
        let words = searched_for(to);
        let name = to.split('?').next().unwrap_or_default();
        // "chat Kim" if there is one, or else "chat".
        let own = format!("{name} {}", words.as_deref().unwrap_or_default());
        let fits = |key: &&String| match is_address {
            true => key.contains('.') && to.contains(key.as_str()),
            false => key.eq_ignore_ascii_case(name) || key.eq_ignore_ascii_case(&own),
        };
        let key = scenes.keys().filter(fits).max_by_key(|key| key.len());
        let empty = json!({ "controls": [["Text", "Loading is finished. This page has nothing else for this test."]] });
        let scene = key.map_or(&empty, |key| &scenes[key]);
        let words = words.unwrap_or_else(|| "Popular songs".into());
        let answer = self.answer_to(&words);
        let filled = |text: &str| text.replace("{words}", &words).replace("{answer}", &answer);
        let browser = text(&self.computer["browser"]).to_owned();
        let name = match (scene["app"].as_str(), is_address) {
            (Some(name), _) => name.to_owned(),
            (None, true) => browser.clone(),
            (None, false) => name.to_owned(),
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
        let (mut all, mut leads, mut hidden) = (Vec::new(), Vec::new(), Vec::new());
        for (at, control) in controls.enumerate() {
            let line = at as f32;
            let kind = text(&control[0]);
            let new = Control {
                id: ControlId(self.number as u32 * 1000 + at as u32),
                role: role(kind.trim_end_matches('?')),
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
            };
            let lead = control[3].as_str().map(filled_only_words(&words));
            match kind.ends_with('?') {
                true => hidden.push((new, lead)),
                false => {
                    all.push(new);
                    leads.push(lead);
                }
            }
        }
        (self.controls, self.leads, self.hidden) = (all, leads, hidden);
        self.filtered.clear();
    }

    /// What the web says about it.
    fn answer_to(&self, words: &str) -> String {
        let words = words.to_lowercase();
        let mut answers = self.computer["answers"].as_array().into_iter().flatten();
        let fits = |answer: &&Value| {
            let mut all = text(&answer[0]).split(' ');
            all.any(|word| words.contains(word))
        };
        let answer = answers.find(fits).map(|answer| text(&answer[1]));
        let nothing = "From the web: the answer stands here in two sentences.";
        answer.unwrap_or(nothing).to_owned()
    }

    /// Where an item of a menu or a shortcut leads, in this app or everywhere.
    fn known(&self, list: &str, name: &str) -> Option<String> {
        let here = &self.computer[list];
        let places = [&here[self.front.app.name.as_str()], &here["*"]];
        let all = places
            .into_iter()
            .filter_map(Value::as_object)
            .flat_map(|all| all.iter());
        let name = name.trim_end_matches(['\u{2026}', '.']).to_lowercase();
        let mut all = all.filter(|(known, _)| known.to_lowercase() == name);
        all.next().map(|(_, to)| text(to).to_owned())
    }

    /// Goes where a control, a menu or a key leads.
    fn follows(&mut self, to: &str, at: Option<usize>) {
        if let Some(lines) = to.strip_prefix('+') {
            let is_field = |it: &&mut Control| is_field(it);
            let value = |it: &Control| it.value.clone().unwrap_or_default();
            let typed: Vec<_> = self
                .controls
                .iter()
                .filter(|it| matches!(it.role, Role::TextField | Role::TextArea))
                .filter(|it| !value(it).is_empty() && !it.name.starts_with("Address"))
                .map(|it| (it.name.clone(), value(it)))
                .collect();
            let last = typed.last().map(|(_, text)| text.clone());
            let fields: Vec<_> = typed
                .iter()
                .map(|(name, it)| format!("{name}: {it}"))
                .collect();
            let lines = lines
                .replace("{text}", &last.unwrap_or_default())
                .replace("{fields}", &fields.join(", "));
            for field in self.controls.iter_mut().filter(is_field) {
                field.value = Some(String::new());
            }
            for line in lines.split('|') {
                self.says(line.into());
            }
        } else if let (Some(name), Some(at)) = (to.strip_prefix('='), at) {
            self.controls[at].name = name.into();
        } else if let (Some(choices), Some(at)) = (to.strip_prefix("choose:"), at) {
            self.shows_choices(at, choices);
        } else if let Some(chosen) = to.strip_prefix(CHOSEN) {
            self.chooses(chosen);
        } else {
            self.goes_to(to);
        }
    }

    /// The list of a pop-up button, open until one of them is pressed.
    fn shows_choices(&mut self, at: usize, choices: &str) {
        let id = self.controls[at].id.0;
        for choice in choices.split(';') {
            self.says(choice.into());
            if let (Some(control), Some(lead)) = (self.controls.last_mut(), self.leads.last_mut()) {
                control.role = Role::MenuItem;
                *lead = Some(format!("{CHOSEN}{id}:{choice}"));
            }
        }
    }

    fn chooses(&mut self, chosen: &str) {
        let (id, choice) = chosen.split_once(':').unwrap_or_default();
        let button = id.parse().ok().and_then(|id| self.at(ControlId(id)));
        if let Some(button) = button {
            self.controls[button].value = Some(choice.into());
        }
        let is_choice =
            |lead: &Option<String>| lead.as_ref().is_some_and(|lead| lead.starts_with(CHOSEN));
        let all = self.controls.drain(..).zip(self.leads.drain(..));
        let left: Vec<_> = all.filter(|(_, lead)| !is_choice(lead)).collect();
        (self.controls, self.leads) = left.into_iter().unzip();
    }

    /// While somebody types into a field that searches at once.
    fn typed_into(&mut self, at: usize) {
        let words = self.controls[at].value.clone().unwrap_or_default();
        let lead = self.leads[at].clone().unwrap_or_default();
        if let Some(to) = lead.strip_prefix("live:") {
            return self.goes_to(&to.replace("{words}", &words));
        }
        if lead != "filter" {
            return;
        }
        let field = self.controls[at].id;
        let sought = words.trim().to_lowercase();
        let has = |it: &Control| it.name.to_lowercase().contains(&sought);
        let shown: Vec<_> = self.controls.drain(..).zip(self.leads.drain(..)).collect();
        let hidden = std::mem::take(&mut self.hidden);
        let away = std::mem::take(&mut self.filtered);
        let is_line = |it: &Control| matches!(it.role, Role::Row | Role::Text) && it.id != field;
        let (mut lines, others): (Vec<_>, Vec<_>) = shown
            .into_iter()
            .filter(|(it, _)| it.name != NOTHING_FOUND)
            .partition(|(it, _)| is_line(it));
        lines.extend(away);
        let mut found = false;
        for (control, lead) in others {
            self.controls.push(control);
            self.leads.push(lead);
        }
        for (control, lead) in lines {
            match has(&control) {
                true => {
                    found = true;
                    self.controls.push(control);
                    self.leads.push(lead);
                }
                false => self.filtered.push((control, lead)),
            }
        }
        for (control, lead) in hidden {
            match !sought.is_empty() && has(&control) {
                true => {
                    found = true;
                    self.controls.push(control);
                    self.leads.push(lead);
                }
                false => self.hidden.push((control, lead)),
            }
        }
        if !found {
            self.says(NOTHING_FOUND.into());
        }
    }

    /// What a command answers, by how it begins.
    fn command_says(&self, line: &str) -> String {
        let nothing = "(This pretend computer does not show what the command says.)";
        let commands = self.computer["commands"].as_array().into_iter().flatten();
        let mut fits = commands.filter(|command| line.contains(text(&command[0])));
        let says = fits.next().map(|command| text(&command[1]));
        says.unwrap_or(nothing).to_owned()
    }

    /// The keys that open, rename and delete what is selected in the file manager. False if the key is another one.
    fn works_with_files(&mut self, keys: &Keys) -> bool {
        let is_selected = |it: &Control| it.value.as_deref() == Some("selected");
        let selected = self.controls.iter().position(is_selected);
        let Some(at) = selected.filter(|_| self.front.app.name == "Finder") else {
            return false;
        };
        let name = self.controls[at].name.split(',').next();
        let name = name.unwrap_or_default().to_owned();
        match (keys.main, keys.key.as_str()) {
            (true, "down" | "o") => self.presses(at),
            (true, "backspace" | "delete") => {
                self.controls.remove(at);
                self.leads.remove(at);
                self.says(format!("{name} is in the Trash now"));
            }
            (false, "return") => {
                self.controls[at].value = None;
                self.says(format!("New name for {name}"));
                self.leads.pop();
                self.leads.push(Some("+The name is now: {text}".into()));
                for control in &mut self.controls {
                    control.focused = false;
                }
                if let Some(field) = self.controls.last_mut() {
                    field.role = Role::TextField;
                    field.value = Some(name);
                    field.focused = true;
                }
            }
            _ => return false,
        }
        true
    }

    /// Whatever loads is finished then.
    fn time_passes(&mut self) {
        for control in &mut self.controls {
            if let Some((name, _)) = control.name.split_once(" percent,") {
                let name = name.trim_end_matches(|letter: char| letter.is_numeric());
                control.name = format!("{name}finished");
            }
        }
    }

    fn adjusts(&mut self, dial: Dial) {
        match dial {
            Dial::NextTrack => self.says("Now playing: the next song".into()),
            Dial::PreviousTrack => self.says("Now playing: the song before".into()),
            Dial::Volume(percent) => {
                let sliders = self.controls.iter_mut();
                for slider in sliders.filter(|it| it.name == "Output volume") {
                    slider.value = Some(percent.to_string());
                }
            }
            _ => {}
        }
    }

    /// A real file manager opens the places at its side with one press, and files and folders with two.
    fn only_selects(&self, at: usize) -> bool {
        const PLACES: [&str; 5] = [
            "Desktop",
            "Documents",
            "Downloads",
            "Applications",
            "Recents",
        ];
        let control = &self.controls[at];
        let is_file = matches!(control.role, Role::Row | Role::Image);
        let is_place = control.role == Role::Row && PLACES.contains(&control.name.as_str());
        self.front.app.name == "Finder" && is_file && !is_place
    }

    fn presses(&mut self, at: usize) {
        let lead = self.leads[at].clone();
        let control = &mut self.controls[at];
        let is_on = control.value.as_deref() == Some("on");
        match (control.role, lead) {
            (Role::Switch | Role::CheckBox, None) => {
                control.value = Some(if is_on { "off" } else { "on" }.into());
            }
            (Role::RadioButton, None) => {
                let is_radio = |it: &&mut Control| it.role == Role::RadioButton;
                for other in self.controls.iter_mut().filter(is_radio) {
                    other.value = Some("off".into());
                }
                self.controls[at].value = Some("on".into());
            }
            (Role::TextField | Role::TextArea, _) => {
                for (number, other) in self.controls.iter_mut().enumerate() {
                    other.focused = number == at;
                }
            }
            (_, Some(_)) => {
                if let Some(to) = self.leads_to(at) {
                    self.follows(&to, Some(at));
                }
            }
            (_, None) => {
                let name = self.controls[at].name.clone();
                self.says(format!("{name}: done"));
            }
        }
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
        let own = self.controls[at]
            .value
            .clone()
            .filter(|_| is_field(&self.controls[at]));
        Some(
            self.leads[at]
                .clone()?
                .replace("{words}", &own.unwrap_or(value)),
        )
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

const NOTHING_FOUND: &str = "No results found";
/// So many looks without a step between them mean that somebody waits.
const WATCHED: u32 = 10;
/// How the lead of a choice begins. Behind it stand the number of its button and the choice itself.
const CHOSEN: &str = "chosen:";

fn is_field(control: &Control) -> bool {
    matches!(control.role, Role::TextField | Role::TextArea)
        && control.value.is_some()
        && !control.name.starts_with("Address")
}

/// The address of a person's chat holds a name, and what was typed belongs to the time after that.
fn filled_only_words(words: &str) -> impl Fn(&str) -> String {
    move |lead| match lead.contains("://") || lead.starts_with("live:") {
        true => lead.to_owned(),
        false => lead.replace("{found}", words),
    }
}

/// The words of a search in an address, or in what a control leads to.
fn searched_for(address: &str) -> Option<String> {
    const NAMES: [&str; 8] = [
        "search_query",
        "q",
        "k",
        "query",
        "keyword",
        "ss",
        "text",
        "_nkw",
    ];
    let place = address
        .split_once("/maps/search/")
        .or_else(|| address.split_once("/search/"));
    let place = place.map(|(_, rest)| rest.split(['/', '?']).next().unwrap_or_default());
    let (_, query) = address.split_once('?').unwrap_or_default();
    let mut parts = query.split('&').filter_map(|part| part.split_once('='));
    let named = parts.find(|(name, _)| NAMES.contains(name));
    let words = named.map(|(_, words)| words).or(place)?;
    Some(percent_decoded(&words.replace('+', " "))).filter(|words| !words.is_empty())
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
        "RadioButton" => Role::RadioButton,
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
        self.looks += 1;
        if self.looks > WATCHED {
            self.time_passes();
        }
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
            Action::OpenFolder(_) => {
                target.app = self.app("Finder").ok_or_else(|| no_app("Finder"))?;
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
        self.looks = 0;
        self.did.push(shown(action, approved.target()));
        let at = control_of(action).and_then(|id| self.at(id));
        if let Action::Key(_, keys) = action
            && self.works_with_files(keys)
        {
            return Ok(None);
        }
        match (action, at) {
            (Action::OpenApp(name), _) => self.goes_to(name),
            (Action::OpenUrl(address), _) => self.goes_to(address.as_str()),
            (Action::Adjust(dial), _) => self.adjusts(*dial),
            (Action::OpenFolder(Folder::Downloads), _) => self.goes_to("Finder"),
            (Action::OpenFolder(Folder::Desktop), _) => self.goes_to("start"),
            (Action::OpenFolder(folder), _) => {
                self.goes_to(&format!("folder {}", folder.word()));
            }
            (Action::FocusWindow(id), _) => {
                let to = self.others().into_iter().find(|window| window.id == *id);
                if let Some(window) = to {
                    self.goes_to(&window.app.name);
                }
            }
            (Action::SetValue(_, text), Some(at)) => {
                self.controls[at].value = Some(text.clone());
                self.typed_into(at);
            }
            (Action::Type(_, text), Some(at)) => {
                let value = self.controls[at].value.get_or_insert_default();
                value.push_str(text);
                self.typed_into(at);
            }
            (Action::Replace { old, new, .. }, Some(at)) => {
                let value = self.controls[at].value.get_or_insert_default();
                *value = value.replacen(old.as_str(), new, 1);
            }
            (Action::ReadText(_), Some(at)) => {
                let control = &self.controls[at];
                return Ok(Some(control.value.clone().unwrap_or(control.name.clone())));
            }
            (Action::Press(_), Some(at)) if self.only_selects(at) => {
                let is_selected = |it: &&mut Control| it.value.as_deref() == Some("selected");
                for other in self.controls.iter_mut().filter(is_selected) {
                    other.value = None;
                }
                self.controls[at].value = Some("selected".into());
            }
            (Action::Also(_), Some(at)) => self.controls[at].value = Some("selected".into()),
            (Action::Press(_) | Action::DoubleClick(_), Some(at)) => self.presses(at),
            (Action::Key(_, keys), Some(at))
                if keys.key == "return" && self.front.app.name == "Terminal" =>
            {
                let value = self.controls[at].value.clone().unwrap_or_default();
                let line = value.lines().last().unwrap_or_default();
                let says = self.command_says(line);
                self.controls[at].value = Some(format!("{value}\n{says}\nsam@mac ~ % "));
            }
            (Action::Key(_, keys), Some(at))
                if keys.key == "return" && self.leads_to(at).is_some() =>
            {
                let to = self.leads_to(at).unwrap_or_default();
                if to != "filter" && !to.starts_with("live:") {
                    self.follows(&to, Some(at));
                }
            }
            (Action::Key(_, keys), at) => {
                let held = [
                    (keys.main, "Command+"),
                    (keys.shift, "Shift+"),
                    (keys.alt, "Option+"),
                    (keys.other, "Control+"),
                ];
                let held = held.into_iter().filter(|(is_held, _)| *is_held);
                let held: String = held.map(|(_, name)| name).collect();
                let name = format!("{held}{}", keys.key);
                // Players write the key behind the name of a button.
                let behind = format!("({})", name.to_lowercase());
                let has_it = |it: &Control| it.name.to_lowercase().ends_with(&behind);
                let typed_in = at.is_some_and(|at| is_field(&self.controls[at]));
                let button = self.controls.iter().position(has_it).filter(|_| !typed_in);
                match (self.known("keys", &name), button) {
                    (Some(to), _) => self.follows(&to, None),
                    (None, Some(button)) => self.presses(button),
                    (None, None) => self.says(format!("{name}: done")),
                }
            }
            (Action::Menu(names), _) => {
                match self.known("menus", names.last().map_or("", String::as_str)) {
                    Some(to) => self.follows(&to, None),
                    None => self.says(format!("{}: done", names.join(", "))),
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn settle(&mut self, _limit: Duration) -> Settled {
        Settled::Quiet
    }
}
