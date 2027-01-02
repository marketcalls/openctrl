//! Apps, windows and controls that really change when something is pressed or typed. They check what must always hold by
//! themselves, and they can misbehave.

use super::decisions::FakeDecisions;
use super::rules::judge;
use crate::action::{Action, Direction, Keys};
use crate::drawing::Spot;
use crate::hands::PersonDid;
use crate::passage::replaced;
use crate::safety::{
    Agreed, Approved, Canvas, Question, Rules, Told, Unasked, Verdict, Written, fake, is_painted,
    pastes, place_of,
};
use crate::screen::*;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Where something can happen behind the back of the task loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Look,
    Find,
    Judge,
    /// Before the first input.
    Act,
    /// In the middle of a text.
    Typing,
    Settle,
    /// While the AI thinks, before every step that it sends.
    Think,
    /// While the person reads a safety question.
    Question,
    /// While the person reads a question of the AI.
    Answer,
    /// While openctrl waits for Resume.
    Pause,
    /// While openctrl waits for the AI service.
    Wait,
    /// Right after the file of a presentation was written.
    Written,
}

pub const MOMENTS: [Moment; 10] = [
    Moment::Look,
    Moment::Find,
    Moment::Judge,
    Moment::Act,
    Moment::Typing,
    Moment::Settle,
    Moment::Think,
    Moment::Question,
    Moment::Answer,
    Moment::Pause,
];

type Happening = Box<dyn FnOnce(&mut World)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Nothing,
    /// The text of the field with this name goes out, and the field is empty again.
    Send(&'static str),
    Open(Box<Pane>),
    Close,
    /// The value goes from "off" to "on" and back.
    Switch,
    /// The control with this name goes away.
    Remove(&'static str),
    /// This text is there from now on.
    Add(&'static str),
    /// Everything in the row with this text goes away.
    RemoveRow(&'static str),
    /// The dialog closes, and the control with this name gets what is in the field "New name".
    Rename(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub control: Control,
    pub effect: Effect,
}

pub fn thing(role: Role, name: &str, effect: Effect) -> Thing {
    let control = Control {
        role,
        name: name.into(),
        enabled: true,
        ..Control::default()
    };
    Thing { control, effect }
}

pub fn button(name: &str, effect: Effect) -> Thing {
    thing(Role::Button, name, effect)
}

pub fn field(name: &str, value: &str) -> Thing {
    let mut field = thing(Role::TextField, name, Effect::Nothing);
    field.control.value = Some(value.into());
    field
}

pub fn text(words: &str) -> Thing {
    thing(Role::Text, words, Effect::Nothing)
}

impl Thing {
    pub fn in_row(mut self, row: &str) -> Thing {
        self.control.row = Some(row.into());
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pane {
    pub window: Window,
    pub things: Vec<Thing>,
}

pub fn pane(number: u64, app: &str, title: &str, things: Vec<Thing>) -> Pane {
    let app = Running {
        name: app.into(),
        id: format!("example.{}", app.to_lowercase()),
        pid: 7,
    };
    let window = Window {
        id: WindowId(number),
        app,
        title: title.into(),
        ..Window::default()
    };
    Pane { window, things }
}

pub fn dialog(number: u64, app: &str, title: &str, things: Vec<Thing>) -> Pane {
    let mut dialog = pane(number, app, title, things);
    dialog.window.dialog = true;
    dialog
}

/// What it needs to send a message to someone.
pub fn chat() -> Pane {
    let things = vec![
        field("Message", ""),
        button("Send", Effect::Send("Message")),
        button("Emoji", Effect::Nothing),
    ];
    pane(1, "Chat", "Sam", things)
}

pub struct World {
    /// The last one is in front.
    pub panes: Vec<Pane>,
    /// The first window of each app that is not running yet.
    pub apps: Vec<Pane>,
    /// As the system says it.
    pub in_front: Option<InFront>,
    /// Every click of the person, with the window that they clicked into.
    pub clicks: Vec<(Instant, WindowId)>,
    /// What else their hands did.
    pub did: PersonDid,
    /// Asked instead, if their hands do something new all the time.
    pub hands: Option<Box<dyn FnMut() -> PersonDid>>,
    /// The real ones, instead of the stand-ins.
    pub rules: Option<Rules>,
    pub signal: Signal,
    pub sent: Vec<String>,
    /// Every input that really arrived.
    pub inputs: Vec<String>,
    /// What the desktop reports after the next inputs, although they arrived.
    pub reports: Vec<Trouble>,
    /// How many of the next steps on a control do not even begin, because the app answers too slowly.
    pub slow: usize,
    /// The same, because the person holds something down.
    pub held: usize,
    /// The same, because they type in a window of openctrl itself. Every look goes past that one.
    pub below_ours: usize,
    pub unreadable: Option<Trouble>,
    pub locked: bool,
    pub asks_before_closing: bool,
    /// Nothing as long as the keys that close a window are like all others.
    pub closes: Option<Closes>,
    pub never_quiet: bool,
    /// How long the last wait for some words was allowed to take.
    pub waits_for: Option<Duration>,
    pub settled_for: Duration,
    /// Rules that the task loop broke. Always empty.
    pub wrong: Vec<String>,
    pub chaos: Option<Chaos>,
    pub(super) newest: Look,
    /// The person or the clock had time to change something since the last look for the target.
    pub(super) old: bool,
    /// What the person allowed in the step under way.
    pub(super) allowed: Option<String>,
    pub words: String,
    pub risky: u32,
    /// The window that the AI saw when it planned its step, and when that was.
    pub meant: Option<WindowId>,
    pub meant_at: Option<Instant>,
    /// It has seen the newest look whenever it was asked once more. How often it was asked until the last step.
    pub decisions: Option<Arc<FakeDecisions>>,
    decided: usize,
    /// The list holds less than the window.
    pub cut: bool,
    /// What the window says that it is written in.
    pub language: &'static str,
    /// No text around a control belongs to it, as in most windows. Otherwise all of them do, as in a form.
    pub has_no_forms: bool,
    /// No AI plans anything, so every step is meant for the window of the newest look.
    pub without_ai: bool,
    /// What was really reached by every input that is about a control, with its row and how it was set, and the yes to it.
    pub touched: Vec<(String, Option<String>)>,
    pub selection: Option<String>,
    /// What the fields of this page make of what is written into them.
    pub takes: Option<fn(&str) -> String>,
    /// What a field makes of its text once something else gets the focus.
    pub leaves: Option<fn(&str) -> String>,
    /// The number of what is on the clipboard. Nothing changes it by itself.
    pub copies: Option<u64>,
    /// The names of the rows that commands and keys apply to.
    pub selected: Vec<String>,
    /// The stand-ins for the rules let everything pass.
    pub lax: bool,
    /// The rules heard that openctrl read a text from somebody else.
    pub judged_foreign: bool,
    /// What a picture of the screen shows, and the words that the computer recognizes in it. Without words nobody can say what is
    /// in it.
    pub picture: Option<Picture>,
    pub written: Option<Vec<Vec<Word>>>,
    /// What the menus have instead, if a step names something that is not in them.
    pub not_in_menu: Option<String>,
    /// What a menu shows that the person left open.
    pub menu: Vec<MenuItem>,
    /// So many tries to read a picture bring no answer.
    pub slow_to_read: u32,
    /// What the rules heard about the points that were clicked, each only once.
    pub judged_over: Vec<String>,
    /// The same with everything around it.
    pub judged_around: Vec<Written>,
    /// For each look, whether it was to bring a picture.
    pub looks: Vec<bool>,
    /// How often all apps were asked which windows they have.
    pub looked_around: u32,
    /// How often the task said that nobody may be there any more.
    pub left: u32,
    /// The keys that the person said yes to, with their places.
    agreed_keys: Vec<(String, Keys)>,
    /// The person's words are the yes to all that they ordered.
    pub no_questions: bool,
    /// A coding agent works here, so nobody knows the words of the person.
    pub is_for_an_agent: bool,
    /// What the last yes was for, if it was to delete one thing.
    deletes: Option<(String, String)>,
    /// What they said yes to last, until something else was done.
    agreed: Option<Agreed>,
    /// What they said yes to, and nothing at all was done of it.
    not_done: Option<String>,
    happenings: Vec<(Moment, u32, Happening)>,
}

/// What an app does when its window is to be closed with the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closes {
    AtOnce,
    /// It asks whether to save, and Escape closes the question.
    AfterAQuestion,
    Never,
}

/// Decides at every moment whether something happens.
pub type Chaos = Box<dyn FnMut(Moment, &mut World)>;

pub type Shared = Rc<RefCell<World>>;

impl World {
    pub fn new(panes: Vec<Pane>) -> World {
        World {
            panes,
            apps: Vec::new(),
            rules: None,
            signal: Signal::default(),
            takes: None,
            leaves: None,
            copies: None,
            selected: Vec::new(),
            sent: Vec::new(),
            inputs: Vec::new(),
            reports: Vec::new(),
            slow: 0,
            held: 0,
            below_ours: 0,
            unreadable: None,
            locked: false,
            asks_before_closing: false,
            closes: None,
            never_quiet: false,
            waits_for: None,
            settled_for: Duration::ZERO,
            wrong: Vec::new(),
            chaos: None,
            newest: Look::default(),
            old: false,
            allowed: None,
            words: String::new(),
            risky: 0,
            meant: None,
            meant_at: None,
            without_ai: false,
            decisions: None,
            cut: false,
            language: "en",
            has_no_forms: false,
            decided: 0,
            in_front: None,
            clicks: Vec::new(),
            did: PersonDid::default(),
            hands: None,
            touched: Vec::new(),
            selection: None,
            lax: false,
            judged_foreign: false,
            picture: None,
            written: None,
            not_in_menu: None,
            menu: vec![],
            slow_to_read: 0,
            left: 0,
            looks: Vec::new(),
            looked_around: 0,
            judged_over: Vec::new(),
            judged_around: Vec::new(),
            agreed_keys: Vec::new(),
            no_questions: false,
            is_for_an_agent: false,
            deletes: None,
            agreed: None,
            not_done: None,
            happenings: Vec::new(),
        }
    }

    pub fn judge(&self, action: &Action, target: &Target, told: &Told) -> Verdict {
        match &self.rules {
            Some(rules) => rules.judge(action, target, told),
            None if self.lax => fake::go(action, target),
            None => judge(action, target, told),
        }
    }

    /// Whether the words alone would do, as they do where nobody is asked.
    pub fn is_ordered(&self, question: &Question) -> bool {
        let (action, target) = fake::asked_about(question);
        let said = Told {
            words: (!self.is_for_an_agent).then(|| self.words.clone()),
            ..Told::default()
        };
        let verdict = self.judge(action, target, &said);
        matches!(verdict, Verdict::Go(_))
    }

    /// The first time that this moment comes.
    pub fn at(&mut self, moment: Moment, what: impl FnOnce(&mut World) + 'static) {
        self.after(0, moment, what);
    }

    /// After this moment came so many times without it.
    pub fn after(&mut self, times: u32, moment: Moment, what: impl FnOnce(&mut World) + 'static) {
        self.happenings.push((moment, times, Box::new(what)));
    }

    pub fn now(&mut self, moment: Moment) {
        for (_, left, _) in self.happenings.iter_mut().filter(|h| h.0 == moment) {
            *left = left.wrapping_sub(1);
        }
        let due = |h: &mut (Moment, u32, Happening)| h.0 == moment && h.1 == u32::MAX;
        let due: Vec<_> = self.happenings.extract_if(.., due).collect();
        for (_, _, happen) in due {
            happen(self);
        }
        if let Some(mut chaos) = self.chaos.take() {
            chaos(moment, self);
            self.chaos = Some(chaos);
        }
    }

    fn is_open(&self) -> Result<(), Trouble> {
        self.signal.check()?;
        if self.locked {
            return Err(Trouble::Locked);
        }
        Ok(())
    }

    pub fn wrong(&mut self, what: impl Into<String>) {
        self.wrong.push(what.into());
    }

    pub fn not_after_the_end(&mut self, what: &str) {
        if stopped(&self.signal) {
            self.wrong(format!("{what} after Stop"));
        }
    }

    /// In safe mode, everything that sends, pays, deletes or lets somebody in needs a yes of its own, whatever the request names.
    /// All other risky steps need an order, in both modes.
    fn needs_a_yes(&mut self, approved: &Approved) {
        let nobody_said = Told {
            words: Some(String::new()),
            agreed_to_delete: self.deletes.clone(),
            // The person agrees once to drawing and playing. That leaves what is a signature, or written there.
            canvas: match approved.action() {
                Action::Draw(..) => Some(Canvas::Drawing),
                Action::ClickAt { .. } if is_painted(approved.target().control.as_ref()) => {
                    Some(Canvas::Game)
                }
                Action::DragAt { .. } if is_painted(approved.target().drop.as_ref()) => {
                    Some(Canvas::Game)
                }
                Action::Key(..) => Canvas::wanted_in(&self.words),
                _ => None,
            },
            around_a_sheet: self.has_a_sheet_in(approved.target().control.as_ref()),
            agreed_keys: self.agreed_keys.clone(),
            ..Told::default()
        };
        if !matches!(approved.action(), Action::WaitFor(..)) {
            self.deletes = None;
        }
        let target = approved.target();
        let verdict = self.judge(approved.action(), target, &nobody_said);
        let Verdict::Ask(question) = verdict else {
            return;
        };
        self.risky += 1;
        self.not_beside_the_person("A risky step");
        let said = Told {
            words: (!self.is_for_an_agent).then(|| self.words.clone()),
            ..Told::default()
        };
        let agreed = self.agreed.take();
        match question.settled(!self.no_questions, &said) {
            Some(Unasked::Goes) => return,
            Some(Unasked::LeftOut(_)) => return self.wrong("A risky step that nobody ordered"),
            None => {}
        }
        let yes = [self.allowed.take(), self.not_done.take()];
        if yes.into_iter().flatten().any(|yes| yes == question.title) {
            self.agreed = question.agreed(&said);
            let place = place_of(&target.app, target.window.as_ref());
            if let (Action::Key(_, keys), Some(place)) = (approved.action(), &place) {
                self.agreed_keys.push((place.clone(), keys.clone()));
            }
            self.deletes = place.zip(question.deletes);
            return;
        }
        if !agreed.is_some_and(|before| question.is_agreed(&before, &said)) {
            self.wrong("A risky step without a yes");
        }
    }

    /// They may have pressed the same button, or have opened something else.
    fn not_beside_the_person(&mut self, what: &str) {
        let here = self.front().window.id;
        let is_new = |it: &(Instant, WindowId)| it.1 == here && Some(it.0) > self.meant_at;
        if self.clicks.iter().any(is_new) {
            self.wrong(format!("{what} after the person clicked in this window"));
        }
    }

    /// Whether something in front that can be drawn in begins in this control.
    fn has_a_sheet_in(&self, around: Option<&Control>) -> bool {
        let mut sheets = self.controls().into_iter().filter_map(|it| it.free);
        around.is_some_and(|around| sheets.any(|it| around.place.has(it.x, it.y)))
    }

    pub fn front(&self) -> &Pane {
        self.panes.last().expect("a window")
    }

    pub fn front_mut(&mut self) -> &mut Pane {
        self.panes.last_mut().expect("a window")
    }

    pub fn thing(&mut self, name: &str) -> &mut Thing {
        let mut things = self.panes.iter_mut().rev().flat_map(|p| &mut p.things);
        things
            .find(|t| t.control.name == name)
            .expect("a control with this name")
    }

    pub fn value(&mut self, name: &str) -> String {
        self.thing(name).control.value.clone().unwrap_or_default()
    }

    /// Comes to the front, and is opened if it is not there yet.
    pub fn show(&mut self, pane: Pane) {
        let there = self
            .panes
            .iter()
            .position(|p| p.window.id == pane.window.id);
        let pane = there.map_or(pane, |place| self.panes.remove(place));
        self.panes.push(pane);
    }

    /// The person clicks into this window, and it comes to the front.
    pub fn person_goes_to(&mut self, pane: Pane) {
        self.person_clicks(pane.window.id);
        self.show(pane);
    }

    /// The same with keys or with the bar that lists the windows, so they have not clicked into it.
    pub fn person_switches_to(&mut self, pane: Pane) {
        self.did.typed = Some(Instant::now());
        self.did.switched = self.did.typed;
        self.show(pane);
    }

    /// Into a window, where nothing comes of it.
    pub fn person_clicks(&mut self, window: WindowId) {
        let now = Instant::now();
        self.did.clicked = Some(now);
        self.clicks.push((now, window));
    }

    /// The person presses this in the window in front, and it does what it does for openctrl.
    pub fn person_presses(&mut self, name: &str) {
        self.person_clicks(self.front().window.id);
        let control = self.controls().into_iter().find(|it| it.name == name);
        if let Some(control) = control {
            let _ = self.press(&control);
        }
    }

    /// The person writes this into a field of the window in front.
    pub fn person_types(&mut self, name: &str, text: &str) {
        self.did.typed = Some(Instant::now());
        let field = self.front_mut().things.iter_mut();
        let field = field.map(|it| &mut it.control).find(|it| it.name == name);
        if let Some(value) = field.and_then(|it| it.value.as_mut()) {
            value.push_str(text);
        }
    }

    pub fn controls(&self) -> Vec<Control> {
        let things = self.front().things.iter().enumerate();
        let place = |line| Place {
            y: line as f32 * 20.0,
            width: 100.0,
            height: 20.0,
            ..Place::default()
        };
        // What other things lie in says where it is.
        let its_own = |thing: &Thing| Some(thing.control.place).filter(|it| it.width > 0.0);
        things
            .map(|(line, thing)| Control {
                // Other numbers in every look, so that a number from an old one leads nowhere.
                id: ControlId(self.newest.number as u32 * 1000 + line as u32),
                place: its_own(thing).unwrap_or(place(line)),
                ..thing.control.clone()
            })
            .collect()
    }

    pub(super) fn look(&mut self) -> Look {
        self.newest.number += 1;
        let mut controls = self.controls();
        controls.iter_mut().for_each(as_on_a_screen);
        let others = &self.panes[..self.panes.len() - 1];
        self.newest = Look {
            number: self.newest.number,
            front: self.front().window.app.clone(),
            window: Some(self.front().window.clone()),
            others: others.iter().map(|p| p.window.clone()).collect(),
            controls,
            cut: self.cut,
            selection: self.selection.clone(),
            menu: self.menu.clone(),
            ..Look::default()
        };
        if self.without_ai {
            self.means_the_newest_look();
        }
        self.newest.clone()
    }

    /// Whoever gives the steps knows nothing that came after it.
    pub fn means_the_newest_look(&mut self) {
        self.meant = self.newest.window.as_ref().map(|w| w.id);
        self.meant_at = Some(Instant::now());
    }

    /// A step of the decision model is meant for the look that it chose from.
    fn hears_of_decisions(&mut self) {
        let asked = self.decisions.as_ref().map_or(0, |it| it.asked().len());
        if asked > self.decided {
            self.decided = asked;
            self.means_the_newest_look();
        }
    }

    fn lost(&self) -> Trouble {
        Trouble::LostFocus(self.front().window.app.name.clone())
    }

    /// The same control in the front window as it is now.
    fn again(&self, seen: &Control) -> Result<Control, Trouble> {
        let same = |c: &Control| c.role == seen.role && c.name == seen.name && c.row == seen.row;
        let mut fit: Vec<_> = self.controls().into_iter().filter(same).collect();
        if fit.len() > 1 {
            fit.retain(|c| c.place == seen.place);
            return fit.pop().ok_or(Trouble::Several);
        }
        fit.pop().ok_or(Trouble::Gone)
    }

    /// What stands around this control. A page with things in it belongs to no form.
    fn around(&self, control: Option<&Control>) -> Vec<String> {
        let is_page = |thing: &Thing| Some(thing.control.place) == control.map(|it| it.place);
        if self.has_no_forms || self.front().things.iter().any(is_page) {
            return Vec::new();
        }
        let texts = |c: &Control| [Some(c.name.clone()), c.value.clone()];
        let things = self.front().things.iter();
        let texts = things.flat_map(|thing| texts(&thing.control)).flatten();
        texts.collect()
    }

    pub(super) fn target(&self, action: &Action, look: &Look) -> Result<Target, Trouble> {
        let front = self.front();
        let mut target = Target {
            complete: true,
            app: front.window.app.clone(),
            window: Some(front.window.clone()),
            language: Some(self.language.into()),
            ..Target::default()
        };
        match action {
            Action::OpenApp(name) => {
                let mut panes = self.panes.iter().rev().chain(&self.apps);
                let pane = panes.find(|p| p.window.app.name == *name);
                let pane = pane.ok_or(Trouble::Failed("There is no such app.".into()))?;
                target.app = pane.window.app.clone();
                target.window = None;
            }
            Action::Adjust(_) => return Ok(Target::default()),
            Action::Menu(_) if let Some(names) = &self.not_in_menu => {
                return Err(Trouble::NotInMenu(names.clone()));
            }
            Action::Menu(names) => {
                let item = names.last().ok_or(Trouble::Gone)?;
                target.control = Some(thing(Role::MenuItem, item, Effect::Nothing).control);
            }
            Action::FocusWindow(id) | Action::Arrange(id, _) => {
                let pane = self.panes.iter().find(|p| p.window.id == *id);
                let window = pane.ok_or(Trouble::Gone)?.window.clone();
                target.app = window.app.clone();
                target.window = Some(window);
            }
            Action::ClickAt { x, y, .. } => {
                target.control = self.under((*x, *y));
                target.around = self.around(target.control.as_ref());
            }
            Action::DragAt { from, to } => {
                target.control = self.under(*from);
                target.drop = self.under(*to);
                target.around = self.around(target.control.as_ref());
            }
            _ => {}
        }
        if let Some(id) = control_of(action) {
            let seen = look.controls.iter().find(|c| c.id == id);
            let seen = seen.ok_or(Trouble::Gone)?;
            if look.window.as_ref().map(|w| w.id) != Some(front.window.id) {
                return Err(self.lost());
            }
            let mut control = self.again(seen)?;
            as_on_a_screen(&mut control);
            target.control = Some(control);
            target.around = self.around(target.control.as_ref());
            let fields = target_fields(&self.front().things);
            target.fields = fields;
            let boxes = |state: &str| {
                let things = self.front().things.iter().map(|it| &it.control);
                let all = things.filter(|it| it.role == Role::CheckBox);
                let all = all.filter(|it| it.value.as_deref() == Some(state));
                all.map(|it| it.name.clone()).collect()
            };
            (target.ticked, target.unticked) = (boxes("on"), boxes("off"));
        }
        let is_command = |it: &Control| matches!(it.role, Role::Button | Role::MenuItem);
        if matches!(action, Action::Key(..)) || target.control.as_ref().is_some_and(is_command) {
            target.selected = self.selected.clone();
        }
        if let Action::Key(_, keys) = action
            && keys.key == "return"
            && !keys.shift
        {
            let send = |c: &Control| c.name == "Send";
            target.pressed_by_key = self.controls().into_iter().find(send);
        }
        Ok(target)
    }

    fn under(&self, (x, y): Spot) -> Option<Control> {
        let mut all = self.controls().into_iter();
        all.find(|control| control.place.has(x, y))
    }

    pub(super) fn act(&mut self, approved: &Approved) -> Result<Option<String>, Trouble> {
        self.not_after_the_end("An action");
        if self.old {
            self.wrong("An action without looking for the target again");
        }
        let yes = self.allowed.clone();
        self.needs_a_yes(approved);
        let action = approved.action();
        let writes = action.typed().is_some() || matches!(action, Action::SetValue(..));
        if writes || pastes(action, approved.target()) {
            self.not_beside_the_person("A text");
        }
        self.now(Moment::Act);
        self.is_open()?;
        let (action, target) = (approved.action(), approved.target());
        match action {
            Action::OpenApp(name) => {
                let mut panes = self.panes.iter().rev().chain(&self.apps);
                let pane = panes.find(|p| p.window.app.name == *name).cloned();
                self.arrived("Open", name);
                self.show(pane.ok_or(Trouble::Gone)?);
            }
            Action::OpenUrl(address) => {
                self.arrived("Visit", address.host());
                let words = text("Welcome to this page");
                let mut page = pane(90, "Browser", address.host(), vec![words]);
                page.window.address = Some(Ok(address.as_str().into()));
                self.panes.retain(|p| p.window.id != page.window.id);
                self.show(page);
            }
            Action::FocusWindow(id) => {
                let pane = self.panes.iter().find(|p| p.window.id == *id).cloned();
                self.arrived("Focus", "a window");
                self.show(pane.ok_or(Trouble::Gone)?);
            }
            Action::CloseApp(name) => {
                self.arrived("Close", name);
                return Ok(self.asks_before_closing.then(|| "asks".into()));
            }
            Action::EndApp(name) => self.arrived("End", name),
            Action::OpenFolder(folder) => self.arrived("Open the folder", folder.word()),
            Action::Key(_, keys)
                if let Some(closes) = self.closes
                    && ends_a_window(keys) =>
            {
                self.still(target)?;
                self.close_front(keys, closes);
            }
            Action::Adjust(_) => self.arrived("Adjust", "the computer"),
            Action::ShowMenu(names) => {
                self.arrived("Show the menu", &names.join(", "));
                self.menu.clear();
            }
            Action::Menu(names) => self.arrived("Choose", &names.join(", ")),
            Action::WaitFor(words, time) => {
                self.waits_for = Some(*time);
                let there = |c: &Control| c.name.contains(words.as_str());
                if target.app != self.front().window.app {
                    return Err(self.lost());
                }
                if !self.controls().iter().any(there) {
                    return Err(Trouble::Failed("It did not appear.".into()));
                }
            }
            Action::Scroll {
                direction: Direction::Down | Direction::Up,
                control: None,
                ..
            } => self.arrived("Scroll", "the window"),
            _ => {
                let deed = touch(action, target);
                let before = self.inputs.len();
                let result = self.act_on_control(action, target);
                if self.inputs.len() > before {
                    self.touched.push((deed, yes));
                }
                return result;
            }
        }
        self.report()
    }

    fn act_on_control(
        &mut self,
        action: &Action,
        target: &Target,
    ) -> Result<Option<String>, Trouble> {
        let control = target.control.as_ref().ok_or(Trouble::Gone)?;
        let window = target.window.as_ref().map(|w| w.id);
        if window != self.meant {
            self.wrong("An action in another window than the AI meant");
        }
        self.still(target)?;
        // The app itself has all of a long text.
        let control = &self.again(control)?;
        if self.slow > 0 {
            self.slow -= 1;
            return Err(Trouble::Slow);
        }
        if self.held > 0 {
            self.held -= 1;
            return Err(Trouble::Held);
        }
        if self.below_ours > 0 {
            self.below_ours -= 1;
            self.did.typed = Some(Instant::now());
            return Err(Trouble::LostFocus("openctrl".into()));
        }
        if self.around(Some(control)) != target.around {
            return Err(Trouble::Gone);
        }
        let name = control.name.clone();
        match action {
            Action::Press(_) | Action::DoubleClick(_) | Action::ClickAt { .. } => {
                self.arrived("Press", &name);
                self.press(control)?;
            }
            Action::DragAt { .. } => self.arrived("Drag", &name),
            Action::Key(_, keys) => {
                self.arrived(&keys.key, &name);
                if ["tab", "return"].contains(&keys.key.as_str()) {
                    let line = self.line(control)?;
                    self.leave(|at| at == line);
                }
                if let Some(button) = &target.pressed_by_key {
                    self.press(button)?;
                }
            }
            Action::SetValue(_, text) => {
                self.arrived("Fill", &name);
                self.write(control, String::new(), text);
            }
            Action::Type(_, text) => {
                let half = text.char_indices().nth(text.chars().count() / 2);
                let (first, second) = text.split_at(half.map_or(0, |(place, _)| place));
                self.arrived("Type", &name);
                // Letters take the place of what is in a cell.
                let before = control
                    .value
                    .as_ref()
                    .filter(|_| control.role != Role::Cell);
                let before = before.cloned().unwrap_or_default();
                self.write(control, before.clone(), first);
                self.now(Moment::Typing);
                self.signal.check()?;
                // Half of it is there already, so nobody can say any more that nothing was done.
                self.still(target).map_err(|trouble| match trouble {
                    Trouble::LostFocus(_) => Trouble::Unclear,
                    trouble => trouble,
                })?;
                self.write(control, before + first, second);
                if control.role == Role::Cell && text.ends_with(['\t', '\n']) {
                    let line = self.line(control)?;
                    let value = &mut self.front_mut().things[line].control.value;
                    *value = value.as_deref().map(|it| it.trim_end().into());
                    self.leave(|at| at == line);
                }
            }
            Action::Replace { old, new, .. } => {
                self.arrived("Replace", &name);
                let before = control.value.clone().unwrap_or_default();
                let after = replaced(&before, old, new);
                let after = after.ok_or(Trouble::Failed("These words are not there.".into()))?;
                self.write(control, String::new(), &after);
                // The caret is back.
                return self.report().map(|_| Some(String::new()));
            }
            Action::Select(..) => self.arrived("Select", &name),
            Action::ReadText(_) => {
                return Ok(Some(control.value.clone().unwrap_or(name)));
            }
            Action::Hover(_) => self.arrived("Hover", &name),
            Action::Draw(..) => self.arrived("Draw", &name),
            _ => return Err(Trouble::Failed("This world cannot do that.".into())),
        }
        self.report()
    }

    /// openctrl does this by itself, so no AI has meant a window.
    fn close_front(&mut self, keys: &Keys, closes: Closes) {
        let name = if keys.main { "window" } else { "question" };
        self.arrived("Close the", name);
        match closes {
            _ if self.front().window.dialog => {
                self.panes.pop();
            }
            Closes::AtOnce if self.panes.len() > 1 => {
                self.panes.pop();
            }
            Closes::AfterAQuestion => {
                let app = self.front().window.app.clone();
                let things = ["Save", "Don\u{2019}t Save", "Cancel"];
                let things = things.map(|it| button(it, Effect::Close)).into();
                let mut question = dialog(70, "", "Do you want to save the changes?", things);
                question.window.app = app;
                self.show(question);
            }
            _ => {}
        }
    }

    /// What a real desktop checks directly before an input.
    fn still(&self, target: &Target) -> Result<(), Trouble> {
        if target.window.as_ref().map(|w| w.id) != Some(self.front().window.id) {
            return Err(self.lost());
        }
        let control = target.control.as_ref().ok_or(Trouble::Gone)?;
        self.again(control).map(|_| ())
    }

    fn arrived(&mut self, what: &str, name: &str) {
        let title = &self.front().window.title;
        self.inputs.push(format!("{what} {name} in {title}"));
    }

    fn report(&mut self) -> Result<Option<String>, Trouble> {
        self.reports.pop().map_or(Ok(None), Err)
    }

    fn line(&self, control: &Control) -> Result<usize, Trouble> {
        let now = self.again(control)?;
        let line = self.controls().iter().position(|c| c.place == now.place);
        line.ok_or(Trouble::Gone)
    }

    fn write(&mut self, control: &Control, before: String, text: &str) {
        if let Ok(line) = self.line(control) {
            self.leave_others(line);
            let text = before + text;
            let value = self
                .takes
                .map_or_else(|| text.clone(), |takes| takes(&text));
            self.front_mut().things[line].control.value = Some(value);
        }
    }

    fn leave_others(&mut self, line: usize) {
        self.leave(|at| at != line);
    }

    fn leave(&mut self, is_left: impl Fn(usize) -> bool) {
        let Some(leaves) = self.leaves else {
            return;
        };
        for (at, thing) in self.front_mut().things.iter_mut().enumerate() {
            let value = &mut thing.control.value;
            let is_field = matches!(thing.control.role, Role::TextField | Role::Cell);
            if is_left(at) && is_field && value.is_some() {
                *value = value.as_deref().filter(|it| !it.is_empty()).map(leaves);
            }
        }
    }

    fn press(&mut self, control: &Control) -> Result<(), Trouble> {
        let line = self.line(control)?;
        self.leave_others(line);
        match self.front().things[line].effect.clone() {
            Effect::Nothing => {}
            Effect::Send(field) => {
                let mut things = self.front_mut().things.iter_mut();
                let field = things.find(|t| t.control.name == field);
                let text = field.and_then(|f| f.control.value.replace(String::new()));
                self.sent.push(text.unwrap_or_default());
            }
            Effect::Open(pane) => self.show(*pane),
            Effect::Close if self.panes.len() == 1 => {}
            Effect::Close => {
                self.panes.pop();
            }
            Effect::Switch => {
                let value = &mut self.front_mut().things[line].control.value;
                let on = value.as_deref() == Some("on");
                *value = Some(if on { "off" } else { "on" }.into());
            }
            Effect::Remove(name) => self.front_mut().things.retain(|t| t.control.name != name),
            Effect::Rename(old) => {
                let mut fields = self.front().things.iter().map(|t| &t.control);
                let new = fields.find(|c| c.name == "New name");
                let Some(name) = new.and_then(|c| c.value.clone()) else {
                    return Ok(());
                };
                self.panes.pop();
                let mut things = self.front_mut().things.iter_mut();
                if let Some(thing) = things.find(|t| t.control.name == old) {
                    let row = &mut thing.control.row;
                    *row = row.as_ref().map(|row| row.replace(old, &name));
                    thing.control.name = name;
                }
            }
            Effect::Add(new) => self.front_mut().things.push(text(new)),
            Effect::RemoveRow(row) => {
                let things = &mut self.front_mut().things;
                things.retain(|t| t.control.row.as_deref() != Some(row));
            }
        }
        Ok(())
    }
}

/// Neither the list nor a target holds more of a long text.
fn as_on_a_screen(control: &mut Control) {
    if let Some(value) = &mut control.value
        && let Some((end, _)) = value.char_indices().nth(2000)
    {
        value.replace_range(end.., "\u{2026}");
    }
}

fn target_fields(things: &[Thing]) -> Vec<Field> {
    let controls = things.iter().map(|thing| &thing.control);
    let fields = controls.filter(|c| matches!(c.role, Role::TextField | Role::TextArea));
    let field = |c: &Control| Field {
        name: c.name.clone(),
        content: c.value.clone().unwrap_or_default(),
    };
    fields.map(field).collect()
}

/// Without the numbers and the place, which are others every time.
fn touch(action: &Action, target: &Target) -> String {
    let what = |control: &Control| {
        let row = control.row.as_deref().unwrap_or("no row");
        let value = control.value.as_deref().unwrap_or("nothing");
        format!("{:?} {} in {row} with {value}", control.role, control.name)
    };
    let action = match action {
        Action::Press(_) => "Press".into(),
        Action::Also(_) => "Also press".into(),
        Action::SetValue(_, text) => format!("Fill {text} into"),
        Action::Type(_, text) => format!("Type {text} into"),
        Action::Replace { old, new, .. } => format!("Replace {old} by {new} in"),
        Action::Select(_, words) => format!("Select {words} in"),
        Action::Key(_, keys) => format!("{keys:?} on"),
        other => format!("{other:?}"),
    };
    let window = target.window.as_ref();
    let window = window.map(|w| (&w.app.id, &w.title, &w.address));
    format!(
        "{action} {:?} of {window:?}",
        target.control.as_ref().map(what)
    )
}

fn ends_a_window(keys: &Keys) -> bool {
    keys.key == "escape" || (keys.main && keys.key == "w")
}

pub fn stopped(signal: &Signal) -> bool {
    signal.check() == Err(Trouble::Stopped)
}

fn control_of(action: &Action) -> Option<ControlId> {
    match action {
        Action::Press(id)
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

pub struct FakeDesktop(pub Shared);

impl FakeDesktop {
    fn look_at(&mut self, picture: bool) -> Result<Look, Trouble> {
        let mut world = self.0.borrow_mut();
        world.looks.push(picture);
        world.now(Moment::Look);
        world.is_open()?;
        match &world.unreadable {
            Some(trouble) => Err(trouble.clone()),
            None => Ok(Look {
                picture: world.picture.clone().filter(|_| picture),
                ..world.look()
            }),
        }
    }
}

impl Desktop for FakeDesktop {
    fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.0.borrow_mut().looked_around += 1;
        self.look_at(picture)
    }

    fn in_front(&mut self) -> Option<InFront> {
        self.0.borrow().in_front
    }

    fn person_did(&mut self) -> PersonDid {
        let mut world = self.0.borrow_mut();
        let did = world.did;
        world.hands.as_mut().map_or(did, |hands| hands())
    }

    fn person_clicked_here(&mut self) -> Option<Instant> {
        let world = self.0.borrow();
        let here = world.front().window.id;
        let clicks = world.clicks.iter().filter(|it| it.1 == here);
        clicks.map(|it| it.0).max()
    }

    fn copies(&mut self) -> Option<u64> {
        self.0.borrow().copies
    }

    fn look_at_front(&mut self, picture: bool) -> Result<Look, Trouble> {
        Ok(Look {
            others: Vec::new(),
            ..self.look_at(picture)?
        })
    }

    fn words(&mut self, _picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        let mut world = self.0.borrow_mut();
        if let Some(left) = world.slow_to_read.checked_sub(1) {
            world.slow_to_read = left;
            return Err(Trouble::NoAnswer);
        }
        let broken = || Trouble::Failed("This picture could not be read.".into());
        world.written.clone().ok_or_else(broken)
    }

    fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
        let mut world = self.0.borrow_mut();
        world.hears_of_decisions();
        world.now(Moment::Find);
        world.is_open()?;
        world.old = false;
        world.target(action, look)
    }

    fn act(&mut self, approved: Approved, _signal: &Signal) -> Result<Option<String>, Trouble> {
        let mut world = self.0.borrow_mut();
        let (agreed, not_done) = (world.agreed.clone(), world.not_done.clone());
        let before = (
            world.risky,
            world.allowed.clone(),
            world.deletes.clone(),
            agreed,
        );
        let arrived = world.inputs.len();
        let done = world.act(&approved);
        if let Err(Trouble::LostFocus(_) | Trouble::Held | Trouble::Slow) = done {
            // Nothing was done, so the yes to it still counts.
            let yes = before.1.clone().or(not_done);
            (world.risky, world.allowed, world.deletes, world.agreed) = before;
            world.not_done = yes;
            if world.inputs.len() != arrived {
                world.wrong("Something was done, and it says that nothing was");
            }
        }
        done
    }

    fn texts_in(&mut self, window: WindowId) -> Result<Vec<String>, Trouble> {
        let world = self.0.borrow();
        world.is_open()?;
        let pane = world.panes.iter().find(|it| it.window.id == window);
        let things = pane.ok_or(Trouble::Gone)?.things.iter();
        let texts = |it: &Thing| [Some(it.control.name.clone()), it.control.value.clone()];
        Ok(things.flat_map(texts).flatten().collect())
    }

    fn settle(&mut self, limit: Duration) -> Settled {
        let mut world = self.0.borrow_mut();
        world.now(Moment::Settle);
        if world.never_quiet {
            world.settled_for += limit;
            return Settled::StillMoving;
        }
        Settled::Quiet
    }

    fn person_left(&mut self) {
        self.0.borrow_mut().left += 1;
    }
}
