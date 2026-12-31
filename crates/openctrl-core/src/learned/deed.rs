//! An action that can be done again on another day: with the control as a person would describe it instead of its number.

use super::request::{is_in, plain, words_of};
use super::sight::{mark, mark_all, place};
use super::spot::{Spot, state};
use crate::action::{Action, Dial, Direction, Keys};
use crate::address::Address;
use crate::folder::Folder;
use crate::screen::{Look, Target, Window};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Deed {
    OpenApp(String),
    CloseApp(String),
    OpenUrl(String),
    OpenFolder(Folder),
    FocusWindow {
        app: String,
        title: String,
    },
    Press(Spot),
    Also(Spot),
    DoubleClick(Spot),
    RightClick(Spot),
    Hover(Spot),
    SetValue(Spot, String),
    Menu(Vec<String>),
    Drag {
        from: Spot,
        to: Spot,
    },
    Scroll {
        control: Option<Spot>,
        #[serde(with = "DirectionName")]
        direction: Direction,
        pages: f32,
    },
    Type(Spot, String),
    Key(Spot, #[serde(with = "KeyNames")] Keys),
    Adjust(#[serde(with = "DialName")] Dial),
    WaitFor {
        text: String,
        milliseconds: u64,
    },
}

impl Deed {
    /// Nothing if it only makes sense at this moment, or if it is not clear what it is about.
    pub fn of(action: &Action, target: &Target, look: &Look) -> Option<Deed> {
        let window = target.window.as_ref();
        let on = |control: Option<&_>| {
            let spot = Spot::of(control?, window);
            spot.find(look).is_some().then_some(spot)
        };
        let control = || on(target.control.as_ref());
        Some(match action {
            Action::OpenApp(name) => Deed::OpenApp(name.clone()),
            Action::CloseApp(name) => Deed::CloseApp(name.clone()),
            Action::OpenUrl(address) => Deed::OpenUrl(address.as_str().into()),
            Action::OpenFolder(folder) => Deed::OpenFolder(*folder),
            Action::FocusWindow(_) => {
                let window = window?;
                the_only_window(look, &window.app.name, &window.title)?;
                Deed::FocusWindow {
                    app: window.app.name.clone(),
                    title: window.title.clone(),
                }
            }
            Action::Press(_) => Deed::Press(control()?),
            Action::Also(_) => Deed::Also(control()?),
            Action::DoubleClick(_) => Deed::DoubleClick(control()?),
            Action::RightClick(_) => Deed::RightClick(control()?),
            Action::Hover(_) => Deed::Hover(control()?),
            Action::SetValue(_, text) => Deed::SetValue(control()?, text.clone()),
            Action::Menu(names) => Deed::Menu(names.clone()),
            Action::Drag { .. } => Deed::Drag {
                from: control()?,
                to: on(target.drop.as_ref())?,
            },
            Action::Scroll {
                control: on,
                direction,
                pages,
            } => Deed::Scroll {
                control: match on {
                    Some(_) => Some(control()?),
                    None => None,
                },
                direction: *direction,
                pages: *pages,
            },
            Action::Type(_, text) => Deed::Type(control()?, text.clone()),
            Action::Key(_, keys) => Deed::Key(control()?, keys.clone()),
            Action::Adjust(dial) => Deed::Adjust(*dial),
            Action::WaitFor(text, limit) => Deed::WaitFor {
                text: text.clone(),
                milliseconds: u64::try_from(limit.as_millis()).ok()?,
            },
            // Next time there are other words in it.
            Action::Replace { .. }
            | Action::Select(..)
            | Action::ReadText(_)
            | Action::Photograph(..)
            | Action::Draw(..)
            | Action::ClickAt { .. }
            | Action::DragAt { .. }
            | Action::ShowMenu(_)
            | Action::EndApp(_)
            | Action::Arrange(..) => return None,
        })
    }

    /// Nothing if they are not the same. Of two waits for the same words, it is the longer one.
    pub fn and(&self, other: &Deed) -> Option<Deed> {
        use Deed::WaitFor;
        match (self, other) {
            (
                WaitFor {
                    text,
                    milliseconds: one,
                },
                WaitFor {
                    text: same,
                    milliseconds: two,
                },
            ) if text == same => Some(WaitFor {
                text: text.clone(),
                milliseconds: *one.max(two),
            }),
            _ => (self == other).then(|| self.clone()),
        }
    }

    /// The same with the numbers of this look. Nothing if there is not exactly one control that fits.
    pub fn in_look(&self, look: &Look) -> Option<Action> {
        let on = |spot: &Spot| spot.find(look).map(|control| control.id);
        Some(match self {
            Deed::OpenApp(name) => Action::OpenApp(name.clone()),
            Deed::CloseApp(name) => Action::CloseApp(name.clone()),
            Deed::OpenUrl(address) => Action::OpenUrl(Address::read(address)?.ok()?),
            Deed::OpenFolder(folder) => Action::OpenFolder(*folder),
            Deed::FocusWindow { app, title } => {
                Action::FocusWindow(the_only_window(look, app, title)?.id)
            }
            Deed::Press(spot) => Action::Press(on(spot)?),
            Deed::Also(spot) => Action::Also(on(spot)?),
            Deed::DoubleClick(spot) => Action::DoubleClick(on(spot)?),
            Deed::RightClick(spot) => Action::RightClick(on(spot)?),
            Deed::Hover(spot) => Action::Hover(on(spot)?),
            Deed::SetValue(spot, text) => Action::SetValue(on(spot)?, text.clone()),
            Deed::Menu(names) => Action::Menu(names.clone()),
            Deed::Drag { from, to } => Action::Drag {
                from: on(from)?,
                to: on(to)?,
            },
            Deed::Scroll {
                control,
                direction,
                pages,
            } => Action::Scroll {
                control: match control {
                    Some(spot) => Some(on(spot)?),
                    None => None,
                },
                direction: *direction,
                pages: *pages,
            },
            Deed::Type(spot, text) => Action::Type(on(spot)?, text.clone()),
            Deed::Key(spot, keys) => Action::Key(on(spot)?, keys.clone()),
            Deed::Adjust(dial) => Action::Adjust(*dial),
            Deed::WaitFor { text, milliseconds } => {
                Action::WaitFor(text.clone(), Duration::from_millis(*milliseconds))
            }
        })
    }

    /// The control that it is about.
    pub fn spot(&self) -> Option<&Spot> {
        match self {
            Deed::Press(spot)
            | Deed::Also(spot)
            | Deed::DoubleClick(spot)
            | Deed::RightClick(spot)
            | Deed::Hover(spot)
            | Deed::SetValue(spot, _)
            | Deed::Type(spot, _)
            | Deed::Key(spot, _)
            | Deed::Drag { from: spot, .. } => Some(spot),
            Deed::Scroll { control, .. } => control.as_ref(),
            _ => None,
        }
    }

    /// Whatever is in front, it does the same.
    pub fn works_anywhere(&self) -> bool {
        matches!(
            self,
            Deed::OpenApp(_)
                | Deed::OpenUrl(_)
                | Deed::OpenFolder(_)
                | Deed::FocusWindow { .. }
                | Deed::Adjust(_)
                | Deed::WaitFor { .. }
        )
    }
}

/// If the app has another window with this title, it could be either of them.
fn the_only_window<'l>(look: &'l Look, app: &str, title: &str) -> Option<&'l Window> {
    let windows = look.window.iter().chain(&look.others);
    let mut fits = windows.filter(|window| window.app.name == app && window.title == title);
    fits.next().filter(|_| fits.next().is_none())
}

/// What the action would really reach, as one number. If any part of it is different, it is something else.
pub(super) fn aim(action: &Action, target: &Target) -> u64 {
    let app = mark([target.app.id.as_str()]);
    let window = target.window.as_ref();
    let which = window.and_then(place).unwrap_or_default();
    match action {
        // They do not reach into the window that happens to be in front.
        Action::OpenUrl(_) | Action::Adjust(_) | Action::WaitFor(..) => return 0,
        Action::OpenApp(_) | Action::OpenFolder(_) => return app,
        Action::FocusWindow(_) => return mark_all([app, which]),
        _ => {}
    }
    let controls = [&target.control, &target.drop, &target.pressed_by_key];
    let controls = controls.map(|control| {
        let control = control.as_ref();
        control.map_or(0, |c| mark_all([Spot::of(c, window).mark(), state(c)]))
    });
    let menu_item = mark(target.menu_item.iter().map(String::as_str));
    // Many dialogs differ only in what they say.
    let dialog = window.is_some_and(|window| window.dialog);
    let texts = target.around.iter().map(String::as_str);
    let texts = if dialog { mark(texts) } else { 0 };
    let all = [app, which].into_iter().chain(controls);
    let selected = applies_to(action, target).map(|it| mark(it.iter().map(String::as_str)));
    mark_all(all.chain([menu_item, texts]).chain(selected))
}

/// The files, messages or rows that a command or a key does something with, if any are selected.
pub(super) fn applies_to<'t>(action: &Action, target: &'t Target) -> Option<&'t [String]> {
    const MAKES: &str = "new compose refresh reload find search settings preferences";
    const WHAT: &str =
        "note message mail email folder file window tab event list contact document chat";
    let name = match action {
        Action::Menu(names) => names.last().map(String::as_str),
        Action::Key(..) => None,
        _ => target.control.as_ref().map(|it| it.name.as_str()),
    };
    let name = plain(name.unwrap_or_default());
    let is_one_of = |list: &str| words_of(&name).any(|word| is_in(list, word));
    let is_known = |word: &str| is_in(MAKES, word) || is_in(WHAT, word);
    let leaves_it = is_one_of(MAKES) && words_of(&name).all(is_known);
    (!target.selected.is_empty() && !leaves_it).then_some(&target.selected)
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Direction", rename_all = "snake_case")]
enum DirectionName {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Dial", rename_all = "snake_case")]
enum DialName {
    Louder,
    Quieter,
    Volume(u8),
    SoundOff,
    SoundOn,
    Brighter,
    Darker,
    Brightness(u8),
    PlayOrPause,
    NextTrack,
    PreviousTrack,
    DarkMode,
    LightMode,
    Screenshot,
    OpenScreenshot,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Keys", deny_unknown_fields)]
struct KeyNames {
    key: String,
    main: bool,
    shift: bool,
    alt: bool,
    other: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::{Control, ControlId, Role, Window};

    /// As a simple press, a saved task would copy only the last file.
    #[test]
    fn a_saved_task_still_selects_one_more() {
        let row = |id, name: &str| Control {
            id: ControlId(id),
            role: Role::Row,
            name: name.into(),
            enabled: true,
            ..Control::default()
        };
        let look = Look {
            window: Some(Window::default()),
            controls: vec![row(1, "invoice.pdf"), row(2, "contract.pdf")],
            ..Look::default()
        };
        let target = Target {
            window: look.window.clone(),
            control: Some(look.controls[1].clone()),
            ..Target::default()
        };
        let also = Action::Also(ControlId(2));
        let deed = Deed::of(&also, &target, &look).unwrap();
        let written = serde_json::to_string(&deed).unwrap();
        let deed: Deed = serde_json::from_str(&written).unwrap();
        assert_eq!(deed.in_look(&look), Some(also));
    }

    #[test]
    fn a_command_that_makes_something_new_leaves_the_selected_alone() {
        let target = |name: &str| Target {
            control: Some(Control {
                name: name.into(),
                ..Control::default()
            }),
            selected: vec!["plan.txt".into()],
            ..Target::default()
        };
        let press = Action::Press(ControlId(1));
        for name in ["New note", "New", "Find", "Refresh", "Compose mail"] {
            assert_eq!(applies_to(&press, &target(name)), None, "{name}");
        }
        for name in [
            "New from selection",
            "Move to new folder\u{2026}",
            "Find duplicates",
            "Delete",
            "Note",
        ] {
            assert!(applies_to(&press, &target(name)).is_some(), "{name}");
        }
        let key = Action::Key(ControlId(1), crate::action::Keys::default());
        assert!(applies_to(&key, &target("New")).is_some());
    }
}
