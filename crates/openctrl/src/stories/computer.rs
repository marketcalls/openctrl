//! A pretended computer for whole orders: windows with fields and buttons that lead to other windows. It writes down every input.

use openctrl_core::action::Action;
use openctrl_core::safety::Approved;
use openctrl_core::screen::{
    Control, ControlId, Desktop, Field, InFront, Look, Place, Role, Running, Settled, Signal,
    Target, Trouble, Window, WindowId,
};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Every look gets the same one, so there is one for the person, one for the task and one for a coding agent.
#[derive(Clone)]
pub struct Pretended(Arc<Mutex<World>>);

struct World {
    /// The last one is in front.
    windows: Vec<Page>,
    inputs: Vec<String>,
    looks: u64,
}

#[derive(Clone)]
pub struct Page {
    window: Window,
    things: Vec<Thing>,
}

#[derive(Clone)]
struct Thing {
    control: Control,
    leads: Leads,
}

/// What comes of a press.
#[derive(Clone)]
pub enum Leads {
    Nowhere,
    /// The window shows this instead.
    To(Page),
    /// This one comes up in front of it.
    Opens(Page),
    Closes,
}

/// Always the same one, so that whoever writes down what an AI answers knows it in advance.
fn number(of: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// Of everything with this name.
pub fn id(name: &str) -> ControlId {
    ControlId((number(name) % 1_000_000_000) as u32)
}

/// A window of an app, or a web page if it has an address.
pub fn page(app: &str, title: &str) -> Page {
    let app = Running {
        name: app.into(),
        id: format!("com.example.{}", app.to_lowercase()),
        pid: (number(app) % 10_000) as u32,
    };
    let window = Window {
        id: WindowId(number((&app.id, title))),
        app,
        title: title.into(),
        place: Place {
            width: 800.0,
            height: 600.0,
            ..Place::default()
        },
        ..Window::default()
    };
    Page {
        window,
        things: Vec::new(),
    }
}

impl Page {
    /// Of a browser.
    pub fn at(mut self, address: &str) -> Page {
        self.window.address = Some(Ok(address.into()));
        self
    }

    /// As the system knows the app.
    pub fn with_id(mut self, id: &str) -> Page {
        self.window.app.id = id.into();
        self
    }

    pub fn in_a_dialog(mut self) -> Page {
        self.window.dialog = true;
        self
    }

    pub fn text(self, words: &str) -> Page {
        self.with(Role::Text, words, None, Leads::Nowhere)
    }

    pub fn field(self, name: &str) -> Page {
        self.with(Role::TextField, name, Some(""), Leads::Nowhere)
    }

    /// For a text of several lines, or for commands.
    pub fn area(self, name: &str, text: &str) -> Page {
        self.with(Role::TextArea, name, Some(text), Leads::Nowhere)
    }

    pub fn button(self, name: &str, leads: Leads) -> Page {
        self.with(Role::Button, name, None, leads)
    }

    /// An entry of a list.
    pub fn row(self, name: &str) -> Page {
        self.with(Role::Row, name, None, Leads::Nowhere)
    }

    fn with(mut self, role: Role, name: &str, value: Option<&str>, leads: Leads) -> Page {
        let control = Control {
            id: id(name),
            role,
            name: name.into(),
            value: value.map(Into::into),
            enabled: true,
            focused: role == Role::TextArea,
            place: Place {
                y: 20.0 * self.things.len() as f32,
                width: 200.0,
                height: 18.0,
                ..Place::default()
            },
            ..Control::default()
        };
        self.things.push(Thing { control, leads });
        self
    }

    fn thing(&mut self, id: ControlId) -> Option<&mut Thing> {
        self.things.iter_mut().find(|it| it.control.id == id)
    }

    fn texts(&self) -> Vec<String> {
        let texts = |it: &Thing| [Some(it.control.name.clone()), it.control.value.clone()];
        let texts = self.things.iter().flat_map(texts).flatten();
        texts.filter(|text| !text.is_empty()).collect()
    }

    fn fields(&self) -> Vec<Field> {
        let controls = self.things.iter().map(|it| &it.control);
        let fields = controls.filter(|it| matches!(it.role, Role::TextField | Role::TextArea));
        let field = |it: &Control| Field {
            name: it.name.clone(),
            content: it.value.clone().unwrap_or_default(),
        };
        fields.map(field).collect()
    }
}

/// The control that it is about.
fn control_of(action: &Action) -> Option<ControlId> {
    match action {
        Action::Press(id)
        | Action::Also(id)
        | Action::SetValue(id, _)
        | Action::Type(id, _)
        | Action::Key(id, _) => Some(*id),
        _ => None,
    }
}

impl World {
    fn front(&mut self) -> Result<&mut Page, Trouble> {
        self.windows.last_mut().ok_or(Trouble::Gone)
    }

    fn comes_to_the_front(&mut self, id: WindowId) -> Result<(), Trouble> {
        let is_it = |it: &Page| it.window.id == id;
        let place = self.windows.iter().position(is_it).ok_or(Trouble::Gone)?;
        let page = self.windows.remove(place);
        self.windows.push(page);
        Ok(())
    }

    fn press(&mut self, id: ControlId) -> Result<(), Trouble> {
        let front = self.front()?;
        let leads = front.thing(id).ok_or(Trouble::Gone)?.leads.clone();
        match leads {
            Leads::Nowhere => {}
            Leads::To(page) => *front = page,
            Leads::Opens(page) => self.windows.push(page),
            Leads::Closes => drop(self.windows.pop()),
        }
        Ok(())
    }
}

impl Pretended {
    pub fn new(windows: Vec<Page>) -> Pretended {
        Pretended(Arc::new(Mutex::new(World {
            windows,
            inputs: Vec::new(),
            looks: 0,
        })))
    }

    fn world(&self) -> MutexGuard<'_, World> {
        self.0.lock().unwrap()
    }

    /// Every input so far, such as "Press Send".
    pub fn inputs(&self) -> Vec<String> {
        self.world().inputs.clone()
    }

    pub fn presses(&self, name: &str) -> usize {
        let press = format!("Press {name}");
        self.inputs().iter().filter(|it| **it == press).count()
    }

    /// The title of the window in front.
    pub fn front(&self) -> String {
        let world = self.world();
        world
            .windows
            .last()
            .map(|it| it.window.title.clone())
            .unwrap_or_default()
    }

    /// The person goes to another window, which was not there before.
    pub fn person_opens(&self, page: Page) {
        self.world().windows.push(page);
    }

    /// The person presses it themselves in the window in front.
    pub fn person_presses(&self, name: &str) {
        self.world().press(id(name)).unwrap();
    }
}

impl Desktop for Pretended {
    fn look(&mut self, _: bool) -> Result<Look, Trouble> {
        let mut world = self.world();
        world.looks += 1;
        let number = world.looks;
        let (front, others) = world.windows.split_last().ok_or(Trouble::Gone)?;
        Ok(Look {
            number,
            front: front.window.app.clone(),
            window: Some(front.window.clone()),
            others: others.iter().map(|it| it.window.clone()).collect(),
            controls: front.things.iter().map(|it| it.control.clone()).collect(),
            ..Look::default()
        })
    }

    fn find(&mut self, action: &Action, _: &Look) -> Result<Target, Trouble> {
        let mut world = self.world();
        if let Action::FocusWindow(id) = action {
            let window = world.windows.iter().find(|it| it.window.id == *id);
            let window = window.ok_or(Trouble::Gone)?.window.clone();
            return Ok(Target {
                app: window.app.clone(),
                window: Some(window),
                ..Target::default()
            });
        }
        let id = control_of(action).ok_or(Trouble::Gone)?;
        let front = world.front()?;
        let control = front.thing(id).ok_or(Trouble::Gone)?.control.clone();
        Ok(Target {
            app: front.window.app.clone(),
            window: Some(front.window.clone()),
            control: Some(control),
            around: front.texts(),
            fields: front.fields(),
            complete: true,
            certain: front.window.dialog,
            ..Target::default()
        })
    }

    fn act(&mut self, it: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
        signal.check()?;
        let name = it.target().control.as_ref().map(|it| it.name.clone());
        let name = name.unwrap_or_default();
        let mut world = self.world();
        let input = match it.action() {
            Action::FocusWindow(id) => {
                world.comes_to_the_front(*id)?;
                return Ok(None);
            }
            Action::Press(id) | Action::Also(id) => {
                world.press(*id)?;
                format!("Press {name}")
            }
            Action::SetValue(id, text) | Action::Type(id, text) => {
                let adds = matches!(it.action(), Action::Type(..));
                let thing = world.front()?.thing(*id).ok_or(Trouble::Gone)?;
                let before = thing.control.value.take().filter(|_| adds);
                thing.control.value = Some(before.unwrap_or_default() + text);
                format!("Write {text} into {name}")
            }
            Action::Key(id, keys) => {
                // The command has run, and the shell waits for the next one.
                let thing = world.front()?.thing(*id).ok_or(Trouble::Gone)?;
                if let Some(text) = thing
                    .control
                    .value
                    .as_mut()
                    .filter(|_| keys.key == "return")
                {
                    text.push_str("\n% ");
                }
                format!("Key {}", keys.key)
            }
            _ => return Err(Trouble::Gone),
        };
        world.inputs.push(input);
        Ok(None)
    }

    fn in_front(&mut self) -> Option<InFront> {
        let world = self.world();
        let window = &world.windows.last()?.window;
        Some(InFront {
            pid: window.app.pid,
            window: window.id.0,
        })
    }

    fn settle(&mut self, _: Duration) -> Settled {
        Settled::Quiet
    }
}
