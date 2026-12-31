//! One situation for the tests, written down in a line.

use super::{Canvas, Gave, Painted, Rules, Told, Verdict};
use crate::action::{Action, Click, Dial, Direction, Keys};
use crate::address::Address;
use crate::drawing::Drawing;
use crate::folder::Folder;
use crate::screen::{
    Control, ControlId, FILE_MANAGERS, Field, Look, Place, Role, Running, Target, Unreadable,
    Window, WindowId,
};
use std::time::Duration;

/// Starts in a harmless place: a notes app in English, and the person asked for something else.
#[derive(Clone, Debug)]
pub struct Case {
    pub action: Action,
    pub target: Target,
    pub told: Told,
    pub rules: Rules,
}

pub const ID: ControlId = ControlId(7);

pub fn app(name: &str, id: &str) -> Running {
    Running {
        name: name.into(),
        id: id.into(),
        pid: 1,
    }
}

pub fn control(role: Role, name: &str) -> Control {
    Control {
        id: ID,
        role,
        name: name.into(),
        enabled: true,
        ..Control::default()
    }
}

pub fn case(action: Action) -> Case {
    let notes = app("Notes", "com.apple.Notes");
    Case {
        action,
        target: Target {
            window: Some(Window {
                id: WindowId(1),
                app: notes.clone(),
                title: "Notes".into(),
                ..Window::default()
            }),
            app: notes,
            language: Some("en".into()),
            complete: true,
            ..Target::default()
        },
        told: Told {
            words: Some("tidy up a little".into()),
            ..Told::default()
        },
        rules: Rules::default(),
    }
}

pub fn press(role: Role, name: &str) -> Case {
    case(Action::Press(ID)).with(control(role, name))
}

pub fn double_click(role: Role, name: &str) -> Case {
    case(Action::DoubleClick(ID)).with(control(role, name))
}

pub fn button(name: &str) -> Case {
    press(Role::Button, name)
}

pub fn menu(path: &[&str]) -> Case {
    case(Action::Menu(path.iter().map(|&name| name.into()).collect()))
}

pub fn typing(role: Role, name: &str, text: &str) -> Case {
    case(Action::Type(ID, text.into())).with(control(role, name))
}

pub fn set(role: Role, name: &str, text: &str) -> Case {
    case(Action::SetValue(ID, text.into())).with(control(role, name))
}

/// Such as "main shift s".
pub fn keys(text: &str) -> Keys {
    let mut keys = Keys::default();
    for part in text.split(' ') {
        match part {
            "main" => keys.main = true,
            "shift" => keys.shift = true,
            "alt" => keys.alt = true,
            "other" => keys.other = true,
            "page" => keys.key = "page ".into(),
            key => keys.key.push_str(key),
        }
    }
    keys
}

pub fn key(text: &str, role: Role, name: &str) -> Case {
    case(Action::Key(ID, keys(text))).with(control(role, name))
}

pub fn drag(role: Role, name: &str, onto: Role, called: &str) -> Case {
    let to = ControlId(8);
    let mut case = case(Action::Drag { from: ID, to }).with(control(role, name));
    case.target.drop = Some(control(onto, called));
    case
}

/// In a large area without anything in it.
pub fn draw(name: &str) -> Case {
    let sheet = Place {
        width: 600.0,
        height: 400.0,
        ..Place::default()
    };
    let area = Control {
        place: sheet,
        free: Some(sheet),
        ..control(Role::Image, name)
    };
    let line = Drawing::read("M 10 10 L 90 60").unwrap();
    case(Action::Draw(ID, line)).with(area)
}

/// On the same area, at a point that the AI saw in a picture.
pub fn click(name: &str) -> Case {
    let mut case = draw(name);
    case.action = click_at(90.0, 60.0);
    case
}

pub fn click_at(x: f32, y: f32) -> Action {
    Action::ClickAt {
        x,
        y,
        how: Click::Once,
    }
}

fn with(action: Action, how: Click) -> Action {
    match action {
        Action::ClickAt { x, y, .. } => Action::ClickAt { x, y, how },
        other => other,
    }
}

/// From one point of this area to another one.
pub fn move_in(name: &str) -> Case {
    let mut case = draw(name);
    case.action = Action::DragAt {
        from: (90.0, 60.0),
        to: (200.0, 60.0),
    };
    case.target.drop = case.target.control.clone();
    case
}

pub fn scroll() -> Case {
    case(Action::Scroll {
        control: None,
        direction: Direction::Down,
        pages: 0.5,
    })
}

/// The computer itself, so there is no app and no window.
pub fn adjust(dial: Dial) -> Case {
    let mut case = case(Action::Adjust(dial));
    case.target = Target::default();
    case
}

pub fn wait() -> Case {
    case(Action::WaitFor("Ready".into(), Duration::from_secs(4)))
}

pub fn open(address: &str) -> Case {
    let Some(Ok(address)) = Address::read(address) else {
        panic!("{address} is no address")
    };
    let mut case = case(Action::OpenUrl(address)).app("Browser", "com.example.browser");
    case.target.window = None;
    case
}

pub fn folder(folder: Folder) -> Case {
    let mut case = case(Action::OpenFolder(folder)).app("Files", FILE_MANAGERS[0]);
    case.target.window = None;
    case
}

pub fn start(name: &str, id: &str) -> Case {
    let mut case = case(Action::OpenApp(name.into())).app(name, id);
    case.target.window = None;
    case
}

pub fn quit(name: &str, id: &str) -> Case {
    case(Action::CloseApp(name.into())).app(name, id)
}

pub fn end(name: &str, id: &str) -> Case {
    case(Action::EndApp(name.into())).app(name, id)
}

pub fn photograph(name: &str, id: &str) -> Case {
    let mut case = case(Action::Photograph(name.into(), None)).app(name, id);
    case.target.window = None;
    case
}

impl Case {
    pub fn with(mut self, control: Control) -> Case {
        self.target.control = Some(control);
        self
    }

    pub fn app(mut self, name: &str, id: &str) -> Case {
        self.target.app = app(name, id);
        if let Some(window) = &mut self.target.window {
            window.app = app(name, id);
        }
        self
    }

    pub fn window(mut self, change: impl FnOnce(&mut Window)) -> Case {
        change(self.target.window.get_or_insert_default());
        self
    }

    pub fn titled(self, title: &str) -> Case {
        self.window(|window| window.title = title.into())
    }

    pub fn on(self, address: &str) -> Case {
        self.app("Browser", "com.example.browser").window(|window| {
            window.title = "A page".into();
            window.address = Some(Ok(address.into()));
        })
    }

    pub fn on_a_page_without_address(self) -> Case {
        self.app("Browser", "com.example.browser")
            .window(|window| window.address = Some(Err(Unreadable)))
    }

    /// A form or a message window has texts around, but is no dialog.
    pub fn around(mut self, texts: &[&str]) -> Case {
        self.target.around = texts.iter().map(|&text| text.into()).collect();
        self
    }

    pub fn dialog(self, texts: &[&str]) -> Case {
        self.around(texts).window(|window| window.dialog = true)
    }

    /// The app or the page itself says that this is a form or a dialog.
    pub fn certain(mut self) -> Case {
        self.target.certain = true;
        self
    }

    /// The fields around, by name and content. They are among the texts around as well.
    pub fn fields(mut self, fields: &[(&str, &str)]) -> Case {
        for (name, content) in fields {
            self.target.around.push((*name).into());
            self.target.around.push((*content).into());
            self.target.fields.push(Field {
                name: (*name).into(),
                content: (*content).into(),
            });
        }
        self
    }

    pub fn read_in_part(mut self) -> Case {
        self.target.complete = false;
        self
    }

    /// The control is in a page inside the page of the window.
    pub fn inside(mut self, address: &str) -> Case {
        self.target.inner_pages.push(Ok(address.into()));
        self
    }

    pub fn selected(mut self, names: &[&str]) -> Case {
        self.target.selected = names.iter().map(|&name| name.into()).collect();
        self
    }

    /// The system says whether opening the control would run something.
    pub fn runs(mut self, runs: bool) -> Case {
        self.target.runs = Some(runs);
        self
    }

    /// The text holds something that the AI never saw.
    pub fn secret(mut self) -> Case {
        self.told.fills_in_secret = true;
        self
    }

    pub fn holding(mut self, value: &str) -> Case {
        self.target.control.get_or_insert_default().value = Some(value.into());
        self
    }

    pub fn row(mut self, text: &str) -> Case {
        self.target.control.get_or_insert_default().row = Some(text.into());
        self
    }

    pub fn means(mut self, menu_item: &[&str]) -> Case {
        self.target.menu_item = menu_item.iter().map(|&name| name.into()).collect();
        self
    }

    pub fn presses(mut self, name: &str) -> Case {
        self.target.pressed_by_key = Some(control(Role::Button, name));
        self
    }

    pub fn language(mut self, language: Option<&str>) -> Case {
        self.target.language = language.map(Into::into);
        self
    }

    pub fn said(mut self, words: &str) -> Case {
        self.told.words = Some(words.into());
        self
    }

    /// What the words mean in English.
    pub fn english(mut self, words: &str) -> Case {
        self.told.english = Some(words.into());
        self
    }

    pub fn twice(mut self) -> Case {
        self.action = with(self.action, Click::Twice);
        self
    }

    pub fn right(mut self) -> Case {
        self.action = with(self.action, Click::Right);
        self
    }

    /// With this at the end of the movement. Without anything, nobody knows what is there.
    pub fn onto(mut self, control: Option<Control>) -> Case {
        self.target.drop = control;
        self
    }

    /// What the computer recognized in the picture around the point.
    pub fn over(mut self, words: &str) -> Case {
        let written = self.told.written_there.get_or_insert_default();
        written.there = words.lines().map(Into::into).collect();
        self
    }

    /// This much is selected in the field.
    pub fn with_selected(mut self, text: &str) -> Case {
        self.target.selected_text = Some(text.into());
        self
    }

    /// The step before this one selected much in this place, and the app does not say so.
    pub fn just_selected_in(mut self, place: &str) -> Case {
        self.told.selected_in = Some(place.into());
        self
    }

    /// By this name for people who cannot see, although it is only a picture to the app.
    pub fn called(mut self, name: &str) -> Case {
        self.target.names_there.push(name.into());
        self
    }

    /// What stands above that.
    pub fn below(mut self, words: &str) -> Case {
        let written = self.told.written_there.get_or_insert_default();
        written.above = words.lines().map(Into::into).collect();
        self
    }

    /// What stands in the same row, further away.
    pub fn beside(mut self, words: &str) -> Case {
        let written = self.told.written_there.get_or_insert_default();
        written.beside = words.lines().map(Into::into).collect();
        self
    }

    /// The next text in the same row, if there is none at the point itself.
    pub fn close_to(mut self, words: &str) -> Case {
        let written = self.told.written_there.get_or_insert_default();
        written.near = words.lines().map(Into::into).collect();
        self
    }

    /// What stands somewhere else in the picture.
    pub fn far_from(mut self, words: &str) -> Case {
        let written = self.told.written_there.get_or_insert_default();
        written.elsewhere = words.lines().map(Into::into).collect();
        self
    }

    /// The command before this one drew in this place.
    pub fn drew_in(mut self, place: &str) -> Case {
        self.told.painted.push(Painted {
            place: place.into(),
            canvas: Some(Canvas::Drawing),
        });
        self
    }

    /// With the command before this one, the person said yes to a click in this place.
    pub fn clicked_in(mut self, place: &str) -> Case {
        self.told.painted.push(Painted {
            place: place.into(),
            canvas: None,
        });
        self
    }

    /// With this command the person asked for a game, or with the one before it.
    pub fn played_in(mut self, place: &str) -> Case {
        self.told.painted.push(Painted {
            place: place.into(),
            canvas: Some(Canvas::Game),
        });
        self
    }

    /// Something that the app paints itself lies in what gets the key.
    pub fn around_a_sheet(mut self) -> Case {
        self.told.around_a_sheet = true;
        self
    }

    /// The person said yes to pressing this in this place before.
    pub fn agreed_to_key(mut self, place: &str, text: &str) -> Case {
        self.told.agreed_keys.push((place.into(), keys(text)));
        self
    }

    /// By its number in the grid. What stands there was read, and `over` can add something.
    pub fn pointed(mut self) -> Case {
        self.told.written_there.get_or_insert_default();
        self.told.points_there = true;
        self
    }

    /// A coding agent asks.
    pub fn agent(mut self) -> Case {
        self.told.words = None;
        self.rules.agent.get_or_insert_default();
        self
    }

    /// The same, and the person lets it use this chat app or site.
    pub fn agent_uses(self, place: &str) -> Case {
        let mut case = self.agent();
        let agent = case.rules.agent.get_or_insert_default();
        agent.messengers.push(place.into());
        case
    }

    /// The person was in this place when the request came, by host or app id.
    pub fn began_in(mut self, place: &str) -> Case {
        self.told.began_in = Some(place.into());
        self
    }

    /// The person said this during the task, with this place in front.
    pub fn gave(mut self, place: &str, words: &str, is_answer: bool) -> Case {
        self.told.gave.push(Gave {
            place: place.into(),
            words: words.into(),
            is_answer,
        });
        self
    }

    pub fn just_agreed_to_delete(mut self, place: &str, thing: &str) -> Case {
        self.told.agreed_to_delete = Some((place.into(), thing.into()));
        self
    }

    /// The person said yes to opening this site before.
    pub fn agreed(mut self, host: &str) -> Case {
        self.told.agreed_sites.push(host.into());
        self
    }

    /// The person said yes to typing there before.
    pub fn agreed_to_type(mut self, place: &str) -> Case {
        self.told.agreed_to_type.push(place.into());
        self
    }

    /// The browser showed this page with these links before.
    pub fn links(mut self, address: &str, names: &[&str]) -> Case {
        let page = Window {
            address: Some(Ok(address.into())),
            ..Window::default()
        };
        let links = names.iter().map(|name| control(Role::Link, name));
        self.told.visited.see(&Look {
            window: Some(page),
            controls: links.collect(),
            ..Look::default()
        });
        self
    }

    pub fn after_reading(mut self) -> Case {
        self.told.read_foreign_text = true;
        self
    }

    /// The text of somebody else was read in this place, by host or app id.
    pub fn after_reading_in(mut self, place: &str) -> Case {
        self.told.has_read(Some(place.into()));
        self
    }

    pub fn rules(mut self, rules: Rules) -> Case {
        self.rules = rules;
        self
    }

    pub fn verdict(&self) -> Verdict {
        self.rules.judge(&self.action, &self.target, &self.told)
    }

    /// "go", "ask: Delete?" or "never: why".
    pub fn answer(&self) -> String {
        match self.verdict() {
            Verdict::Go(_) => "go".into(),
            Verdict::Ask(question) => format!("ask: {}", question.title),
            Verdict::Never(why) => format!("never: {why}"),
        }
    }
}
