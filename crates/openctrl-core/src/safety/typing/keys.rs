//! What a key or a shortcut would set off.

use super::*;

impl Judge<'_> {
    pub fn key(&self, control: Option<&Control>, keys: &Keys) -> Decision {
        let key = plain(keys);
        let held = keys.main || keys.alt || keys.other;
        let Some(control) = control else {
            return self.nameless(&format!("Press {}?", named(keys)));
        };
        if self.takes_a_tool_for_charts(keys) {
            return Decision::Go;
        }
        let menu = &self.target.menu_item;
        let by_menu = if menu.is_empty() {
            Decision::Go
        } else {
            self.menu(menu)
        };
        let writes = types(control.role);
        let dialog = self.in_dialog();
        // In the file manager of Windows, Control and D delete.
        let only_main = keys.main && !keys.shift && !keys.alt && !keys.other;
        let on_files = places::is_app(&self.target.app.id, "explorer.exe") && !writes;
        let key = match key.as_str() {
            "d" if only_main && on_files => "delete".to_owned(),
            _ => key,
        };
        by_menu.and(|| match key.as_str() {
            "return" => self.press_return(control, keys),
            "space" if !held && writes && self.target.pressed_by_key.is_none() => {
                self.type_into(Some(control), Some(" "))
            }
            "space" if !held => match (&self.target.pressed_by_key, control.role) {
                (Some(button), _) => self.press(Some(button)),
                // Shows a preview, or plays.
                (None, Role::Row | Role::List | Role::Table | Role::Cell) => Decision::Go,
                (None, _) => self.press(Some(control)),
            },
            "tab" | "escape" | "up" | "down" | "left" | "right" | "home" | "end" | "page up"
            | "page down"
                if !keys.main && !keys.alt && !keys.other =>
            {
                match control.role {
                    // The arrows choose something else there.
                    Role::RadioButton | Role::Slider | Role::PopUpButton => self.setting(control),
                    _ => Decision::Go,
                }
            }
            // In a dialog, Command and Backspace press "Delete" or "Don't save".
            "backspace" | "delete"
                if writes && !(keys.main && (keys.shift || dialog)) && !keys.other =>
            {
                Decision::Go
            }
            "backspace" | "delete" => {
                let everything = keys.main && keys.shift;
                if !everything && self.target.selected.is_empty() && self.is_whole(control) {
                    return self.delete_what_is_selected();
                }
                let name = if everything { "Empty trash" } else { "Delete" };
                let item = Control {
                    name: name.into(),
                    // Some rows keep their name in a field, where it is only the content.
                    row: control
                        .row
                        .clone()
                        .or(Some(control.name.clone()).filter(|name| !name.trim().is_empty()))
                        .or(control.value.clone())
                        .filter(|_| !everything),
                    ..Control::default()
                };
                self.does(Kind::Delete, Some(&item))
            }
            key if !held && key.chars().count() == 1 => self.letter(control, keys, key, writes),
            key => self.shortcut(control, keys, key),
        })
    }

    fn delete_what_is_selected(&self) -> Decision {
        let title = "Delete what is selected here?".into();
        let act = Act::of(Kind::Delete).without_a_name();
        does(act, ask(title, self.place(""), "Delete", true))
    }

    /// Whether this is all of a drawing or a page. Its name says nothing about what a key would do something to.
    fn is_whole(&self, control: &Control) -> bool {
        let name = control.name.trim();
        let title = self.target.window.as_ref();
        let title = title
            .map(|window| window.title.as_str())
            .unwrap_or_default();
        let mut parts = title.split(['\u{2014}', '\u{2013}', '-', '|', '\u{b7}']);
        let is_title = name == title.trim() || parts.any(|part| part.trim() == name);
        let holds_more = matches!(control.role, Role::Group | Role::Image) && control.row.is_none();
        control.free.is_some() || holds_more && !name.is_empty() && is_title
    }

    fn press_return(&self, control: &Control, keys: &Keys) -> Decision {
        let several_lines = control.role == Role::TextArea || self.is_message_field(control);
        let new_line = (keys.shift || keys.alt) && !keys.main && !keys.other;
        if new_line && several_lines && self.target.pressed_by_key.is_none() {
            return Decision::Go;
        }
        // With Command, most message windows send, also those where Return alone begins a new line.
        if (keys.main || keys.other)
            && (several_lines || self.in_context())
            && self.target.menu_item.is_empty()
        {
            return self.send(None, None);
        }
        self.enter(control, control.value.as_deref().unwrap_or_default())
    }

    /// A single letter types, or is a shortcut of a website or an app.
    fn letter(&self, control: &Control, keys: &Keys, letter: &str, writes: bool) -> Decision {
        let calculates = letter
            .chars()
            .all(|c| c.is_ascii_digit() || "+-*/=.,".contains(c));
        let in_calculator = places::is_calculator(&self.target.app.id);
        let is_in_a_sum = in_calculator && (calculates || "()%".contains(letter));
        if writes {
            self.type_into(Some(control), Some(letter))
        } else if control.role == Role::Slider && letter.chars().all(|c| c.is_ascii_digit()) {
            // Browsers show the parts of a date like this. A digit there is what `set` may fill in as well.
            self.setting(control)
        } else if calculates && !self.in_browser() && !self.in_context()
            || is_in_a_sum
            || self.is_wanted_letter(control, keys)
        {
            Decision::Go
        } else {
            self.unknown_keys(letter)
        }
    }

    fn shortcut(&self, control: &Control, keys: &Keys, key: &str) -> Decision {
        let name = pressed(keys, key);
        let name = name.as_str();
        if let Some((_, item)) = SYSTEM.iter().find(|(shortcut, _)| *shortcut == name) {
            let item = Control {
                name: (*item).into(),
                ..Control::default()
            };
            return self.does(Kind::Power, Some(&item));
        }
        let opens_a_console =
            self.in_browser() && CONSOLES.contains(&name) || self.in_editor() && name == "other `";
        // Opens the window that starts whatever is typed into it.
        let on_windows = places::is_windows(&self.target.app.id);
        if opens_a_console || name == "other r" && on_windows {
            return match self.is_for_an_agent() {
                true => never("openctrl does not type or press anything where commands are run."),
                false => Decision::Go,
            };
        }
        let copies = matches!(name, "main c" | "main x");
        if copies && is_secret(control) {
            return never("openctrl does not read passwords.");
        }
        let edits = matches!(
            name,
            "main c" | "main x" | "main v" | "main a" | "main z" | "main shift z"
        );
        // The mail apps of Windows send with it.
        if on_windows && name == "alt s" && self.among_messages() && self.is_written() {
            return self.send(None, None);
        }
        if on_windows && OF_WINDOWS.contains(&name) {
            return Decision::Go;
        }
        if matches!(name, "main -" | "main minus" | "other -") && is_for_sheets(&self.target.app.id)
        {
            return self.delete_what_is_selected();
        }
        let dialog = self.in_dialog();
        let opens = matches!(name, "main o" | "main down") && !types(control.role);
        if !self.in_english() {
            let unknown = self.not_english(&named(keys));
            return match opens {
                true => self.opens(Some(control)).and(|| unknown),
                false => unknown,
            };
        }
        match name {
            "main v" | "main shift v" | "main alt shift v" => self.type_into(Some(control), None),
            // Opens the field for the path of a folder.
            "main shift g" if dialog && !on_windows => Decision::Go,
            // In a dialog the same keys can press a button, whatever the menu says.
            _ if dialog && !edits => self.unknown_keys(&named(keys)),
            "main w" | "main shift w" | "main q" | "alt f4" => self.close(),
            "main alt v" if self.in_files() && !on_windows && !types(control.role) => {
                self.move_files_here()
            }
            // Opens what is selected
            "main o" | "main down" if types(control.role) => Decision::Go,
            "main o" | "main down" => self.opens(Some(control)),
            _ if !self.target.menu_item.is_empty() => Decision::Go,
            // They begin to forward the mail.
            "main f" if places::is_app(&self.target.app.id, "outlook.exe") => {
                self.unknown_keys(&named(keys))
            }
            _ if HARMLESS.contains(&name) => Decision::Go,
            _ if on_windows && HARMLESS_ON_WINDOWS.contains(&name) => Decision::Go,
            _ => self.unknown_keys(&named(keys)),
        }
    }

    fn unknown_keys(&self, keys: &str) -> Decision {
        ask(
            format!("Press {keys}?"),
            self.place("openctrl does not know what these keys do here."),
            "Press",
            false,
        )
    }
}

/// The key itself, always by the same name.
pub(super) fn plain(keys: &Keys) -> String {
    match keys.key.trim().to_lowercase().as_str() {
        "" if keys.key.starts_with(['\n', '\r']) => "return".into(),
        "" if keys.key.starts_with('\t') => "tab".into(),
        "" if !keys.key.is_empty() => "space".into(),
        "enter" => "return".into(),
        "esc" => "escape".into(),
        key => key.to_owned(),
    }
}

/// Always in the same order, such as "main shift z".
pub(super) fn pressed(keys: &Keys, key: &str) -> String {
    let held = [
        (keys.main, "main "),
        (keys.alt, "alt "),
        (keys.other, "other "),
        (keys.shift, "shift "),
    ];
    let held: String = held
        .iter()
        .filter(|(held, _)| *held)
        .map(|(_, name)| *name)
        .collect();
    held + key
}

/// For people.
fn named(keys: &Keys) -> String {
    let mac = cfg!(target_os = "macos");
    let held = [
        (keys.other, if mac { "Control + " } else { "Windows + " }),
        (keys.alt, if mac { "Option + " } else { "Alt + " }),
        (keys.shift, "Shift + "),
        (keys.main, if mac { "Command + " } else { "Control + " }),
    ];
    let held: String = held
        .iter()
        .filter(|(held, _)| *held)
        .map(|(_, name)| *name)
        .collect();
    shown(&format!("{held}{}", capital(&keys.key)), 60)
}

/// They reach the system, whatever the app in front says about them.
const SYSTEM: [(&str, &str); 9] = [
    ("main shift q", "Log out"),
    ("main alt shift q", "Log out now"),
    ("main other q", "Lock the screen"),
    ("main alt escape", "Force quit an app"),
    ("main alt shift escape", "Force quit this app"),
    ("other l", "Lock the screen"),
    ("main alt delete", "Open the security screen"),
    ("main other power", "Restart"),
    ("alt other power", "Sleep"),
];

const CONSOLES: [&str; 12] = [
    "f12",
    "main alt i",
    "main alt j",
    "main alt c",
    "main alt u",
    "main alt k",
    "main shift i",
    "main shift j",
    "main shift c",
    "main shift k",
    "shift f5",
    "shift f7",
];

/// They belong to Windows and not to the app in front, and only show something: Start, the quick settings, the icons beside the
/// clock, the desktop, the files, the settings and the taskbar.
const OF_WINDOWS: [&str; 7] = [
    "main escape",
    "other a",
    "other b",
    "other d",
    "other e",
    "other i",
    "other t",
];

const HARMLESS_ON_WINDOWS: [&str; 10] = [
    // Those of the block of numbers.
    "main plus",
    "main minus",
    "f2",
    "f6",
    "f11",
    "alt d",
    "main shift n",
    "main shift s",
    // They move the window to another display.
    "other shift left",
    "other shift right",
];

const HARMLESS: [&str; 55] = [
    "main c",
    "main x",
    "main a",
    "main z",
    "main shift z",
    "main y",
    "main f",
    "main g",
    "main shift g",
    "main s",
    "main p",
    "main n",
    "main t",
    "main shift t",
    "main r",
    "main l",
    "main h",
    "main m",
    "main ,",
    "main +",
    "main =",
    "main -",
    "main 0",
    "main 1",
    "main 2",
    "main 3",
    "main 4",
    "main 5",
    "main 6",
    "main 7",
    "main 8",
    "main 9",
    "main b",
    "main i",
    "main u",
    "main [",
    "main ]",
    "main shift [",
    "main shift ]",
    "main `",
    "main tab",
    "main shift tab",
    "other tab",
    "other shift tab",
    "main up",
    "main left",
    "main right",
    "alt up",
    "alt down",
    "alt left",
    "alt right",
    "main space",
    "main home",
    "main end",
    "f5",
];
