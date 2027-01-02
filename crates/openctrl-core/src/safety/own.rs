//! What belongs to openctrl itself: its settings, where the mode stands, and its own program. Only the person changes them, in both
//! modes, so that no AI and no agent can take the questions away. `shell/own.rs` has the same for a line in a terminal.

pub(super) mod paths;
#[cfg(test)]
mod tests;

use super::decision::{Decision, never};
use super::judge::{Judge, says};
use super::names;
use super::places::{is_app, is_run_window, is_terminal, is_windows};
use crate::action::{Action, Keys};
use crate::screen::{Control, Role};
use paths::Near;

pub(super) const WRITES: &str =
    "openctrl does not change its own settings. Only you do that, in its window or by voice.";
pub(super) const ENDS: &str = "openctrl does not end itself. Only you do that, in its menu.";

const NAME: &str = "openctrl";

/// What a command in a menu or a button does to a text or to a file, as its name says.
const CHANGES: [&str; 20] = [
    "save",
    "paste",
    "cut",
    "delete",
    "clear",
    "erase",
    "replace",
    "undo",
    "redo",
    "revert",
    "insert",
    "format",
    "sort",
    "move",
    "rename",
    "trash",
    "recycle",
    "remove",
    "overwrite",
    "restore",
];

impl Judge<'_> {
    /// In a window: the file with the settings in an editor, its folder among other files, and a dialog that would save there.
    pub fn own_settings(&self) -> Decision {
        let app = &self.target.app.id;
        let is_changed = || match () {
            () if is_terminal(app) => false,
            () if self.in_files() => self.changes_its_files() || self.leads_there(),
            () => self.changes_its_text() || self.leads_there(),
        };
        match () {
            () if self.only_looks() => Decision::Go,
            () if self.ends_it() => never(ENDS),
            () if is_changed() => never(WRITES),
            () => Decision::Go,
        }
    }

    /// In the window with everything that runs.
    fn ends_it(&self) -> bool {
        let lists = ["com.apple.ActivityMonitor", "Taskmgr.exe"];
        let mut selected = self.target.selected.iter();
        let control = self.target.control.as_ref();
        let is_order = match self.action {
            Action::Menu(_) | Action::Key(..) => true,
            _ => control.is_some_and(|it| matches!(it.role, Role::Button | Role::MenuItem)),
        };
        is_order
            && lists.iter().any(|it| is_app(&self.target.app.id, it))
            && selected.any(|name| is_it(name))
    }

    fn own_title(&self) -> &str {
        let window = self.target.window.as_ref();
        window.map_or("", |window| window.title.as_str())
    }

    /// The settings are open in an editor, whatever its window is called.
    fn changes_its_text(&self) -> bool {
        let title = self.own_title().to_lowercase();
        let control = self.target.control.as_ref();
        let text = control.and_then(|control| control.value.as_deref());
        let text = text.unwrap_or_default();
        let keys = [
            "first_start_done",
            "ai_asked",
            "hides_from_others",
            "daily_limit",
        ];
        let is_named = |key: &&&str| text.contains(&format!("\"{key}\""));
        // A page that only tells about the file is no JSON.
        let holds_it = (text.trim_start().starts_with('{') || title.contains("settings.json"))
            && is_named(&&"asks")
            && keys.iter().filter(is_named).count() >= 2;
        let is_open = holds_it || paths::read(&title).near() == Some(Near::Inside);
        is_open
            && match self.action {
                Action::Type(..) | Action::SetValue(..) | Action::Replace { .. } => true,
                Action::Key(_, keys) => changes_a_text(keys) || self.is_named_as_a_change(),
                _ => self.is_named_as_a_change(),
            }
    }

    fn is_named_as_a_change(&self) -> bool {
        let control = self.target.control.as_ref();
        let pressed = |it: &&Control| matches!(it.role, Role::Button | Role::MenuItem);
        let name = match self.action {
            Action::Menu(path) => path.last(),
            Action::Key(..) => self.target.menu_item.last(),
            Action::Press(_)
            | Action::Also(_)
            | Action::DoubleClick(_)
            | Action::ClickAt { .. } => control.filter(pressed).map(|control| &control.name),
            _ => None,
        };
        name.is_some_and(|name| says(&names::read(name).words, &CHANGES))
    }

    /// Its folder, or a file in it, is moved, deleted or gets another name.
    fn changes_its_files(&self) -> bool {
        let title = self.own_title().to_lowercase();
        // Windows writes the name of its own app behind the folder.
        let title = title.split(" - file explorer").next().unwrap_or(&title);
        let around = [
            "application support",
            "roaming",
            ".config",
            "applications",
            "programs",
            "program files",
        ];
        let near = match paths::read(title).near() {
            _ if around.contains(&title) => Some(Near::Around),
            near => near,
        };
        let control = self.target.control.iter().chain(&self.target.drop);
        let names = control.map(|control| &control.name);
        let names: Vec<_> = names.chain(&self.target.selected).collect();
        // Windows leaves out the end of a name.
        let is_its_file = |name: &&String| {
            let name = name.to_lowercase();
            paths::is_file(&name) || matches!(name.as_str(), "settings" | "settings-damaged")
        };
        let is_folder = |name: &&String| is_it(name);
        let is_there = match near {
            Some(Near::Inside) => true,
            Some(Near::Around) => names.iter().any(is_folder),
            _ => title == NAME && names.iter().any(is_its_file),
        };
        is_there
            && match self.action {
                Action::Drag { .. } | Action::DragAt { .. } => true,
                // Only the field with the name of a file.
                Action::Type(..) | Action::SetValue(..) | Action::Replace { .. } => {
                    let control = self.target.control.as_ref();
                    let named = control.and_then(|control| control.value.as_ref());
                    named.is_some_and(|it| is_its_file(&it) || is_folder(&it))
                }
                Action::Key(_, keys) => {
                    changes_a_file(keys, is_windows(&self.target.app.id))
                        || self.is_named_as_a_change()
                }
                _ => self.is_named_as_a_change(),
            }
    }

    /// A field for a path gets this one, or the button of such a dialog is pressed.
    fn leads_there(&self) -> bool {
        let control = self.target.control.as_ref();
        let is_there = |text: &str| paths::read(text).near() == Some(Near::Inside);
        let text = match self.action {
            Action::Type(_, text) => text,
            Action::SetValue(_, text) => text,
            Action::Replace { new, .. } => new,
            Action::Press(_) => return self.saves_there() && !self.is_taken_back(),
            Action::Key(_, keys) if keys.key == "return" => return self.saves_there(),
            _ => return false,
        };
        let is_field = control.is_some_and(|it| it.role == Role::TextField);
        let runs = is_run_window(&self.target.app.id, self.own_title());
        let is_for_paths = self.in_dialog()
            || self.in_files()
            || self.in_launcher()
            || runs
            || self.in_editor() && is_field;
        let now = control.and_then(|control| control.value.as_deref());
        let whole = format!("{}{text}", now.unwrap_or_default());
        is_for_paths && (is_there(text) || is_there(&whole))
    }

    /// The name of the file and its folder stand in the fields of a dialog, or in the question whether to write over it.
    fn saves_there(&self) -> bool {
        let fields = &self.target.fields;
        let holds = |is_it: &dyn Fn(&str) -> bool| fields.iter().any(|it| is_it(&it.content));
        let is_folder = |text: &str| {
            text.trim().eq_ignore_ascii_case(NAME) || paths::read(text).near() == Some(Near::Inside)
        };
        let is_file = |text: &str| paths::is_file(&text.trim().to_lowercase());
        let around = self.target.around.iter().map(|it| it.to_lowercase());
        let around = around.collect::<Vec<_>>().join("\n");
        let is_asked = around.contains("settings.json")
            && ["\u{201c}openctrl\u{201d}", "\"openctrl\""]
                .iter()
                .any(|it| around.contains(it));
        holds(&|text| paths::read(text).near() == Some(Near::Inside))
            || holds(&is_file) && holds(&is_folder)
            || is_asked
    }

    fn is_taken_back(&self) -> bool {
        let control = self.target.control.as_ref();
        let name = control.map(|control| names::read(&control.name).words);
        name.is_some_and(|name| says(&name, &["cancel", "no", "close", "back", "help", "don t"]))
    }
}

/// Its folder or its program.
fn is_it(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    matches!(name.as_str(), NAME | "openctrl.app" | "openctrl.exe")
}

/// Everything but going around in it, choosing and copying.
fn changes_a_text(keys: &Keys) -> bool {
    let key = keys.key.trim().to_lowercase();
    match keys.main || keys.other {
        true => matches!(
            key.as_str(),
            "v" | "x" | "s" | "z" | "y" | "d" | "k" | "backspace" | "delete" | "return" | "/"
        ),
        false => {
            let is_far = key.starts_with('f') && key.len() > 1;
            let goes = [
                "up",
                "down",
                "left",
                "right",
                "home",
                "end",
                "page up",
                "page down",
                "escape",
            ];
            !is_far && !goes.contains(&key.as_str())
        }
    }
}

fn changes_a_file(keys: &Keys, is_windows: bool) -> bool {
    let key = keys.key.trim().to_lowercase();
    match key.as_str() {
        "backspace" => keys.main && !is_windows,
        "delete" | "f2" => true,
        // There it gives the file another name.
        "return" => !is_windows && !keys.main,
        "d" => keys.main && is_windows,
        "v" | "x" | "z" => keys.main,
        _ => false,
    }
}
