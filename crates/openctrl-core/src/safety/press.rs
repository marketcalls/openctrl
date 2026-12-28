//! What a button, a link, a menu item or a drop would set off.

use super::decision::{Decision, ask};
use super::judge::{Judge, says};
use super::meaning::{self, Kind, Meaning, Risk};
use super::names::{self, Name, shown};
use super::places;
use crate::screen::{Control, Role};

const CALCULATOR: &str = "com.apple.calculator";

impl Judge<'_> {
    pub fn press(&self, control: Option<&Control>) -> Decision {
        let Some(control) = control else {
            return self.nameless("Click here?");
        };
        let name = names::read(&control.name);
        let meaning = meaning::of(&name);
        let words = name.words.len();
        let has_row = control
            .row
            .as_ref()
            .is_some_and(|row| !row.trim().is_empty());
        let types = matches!(
            control.role,
            Role::TextField | Role::TextArea | Role::PasswordField
        );
        if self.in_launcher() && !types {
            return self.unknown(control);
        }
        let calculates = places::is_app(&self.target.app.id, CALCULATOR);
        let risk = meaning::risk(&name).filter(|risk| counts(risk, control, &name));
        if let Some(risk) = risk.filter(|risk| !(calculates && risk.kind == Kind::Delete)) {
            return self.does(risk.kind, Some(control));
        }
        match control.role {
            Role::TextField
            | Role::TextArea
            | Role::PasswordField
            | Role::Tab
            | Role::PopUpButton => return Decision::Go,
            Role::Slider => return self.setting(control),
            Role::Row | Role::Cell | Role::Text | Role::Heading | Role::List | Role::Table => {
                return match (words, name.disguised) {
                    (0, _) if !has_row => self.nameless("Click here?"),
                    (_, true) => self.unknown(control),
                    _ => Decision::Go,
                };
            }
            _ => {}
        }
        if control.role == Role::Button && meaning::is_price(&control.name) {
            return self.does(Kind::Buy, Some(control));
        }
        if !self.in_english() || name.disguised || (name.foreign && control.role != Role::Link) {
            return self.not_english(&control.name);
        }
        let toggles = matches!(
            control.role,
            Role::CheckBox | Role::RadioButton | Role::Switch
        );
        if toggles {
            let known = words > 0 || (has_row && control.role != Role::Switch);
            return if known {
                self.setting(control)
            } else {
                self.nameless("Switch this?")
            };
        }
        self.press_named(control, &name, meaning)
    }

    /// A button, a link or a menu item in English that has none of the risky names.
    fn press_named(&self, control: &Control, name: &Name, meaning: Meaning) -> Decision {
        let around = self.texts_around(control);
        let texts = || around.iter().copied();
        let dialog = self.in_dialog();
        let silent = self
            .target
            .around
            .iter()
            .all(|text| text.trim().is_empty() || *text == control.name);
        let hint = || meaning::hint(texts());
        let by_hint = |hint: meaning::Hint| self.does_as_the_dialog_says(hint);
        let first = name.words.first().map(String::as_str).unwrap_or_default();
        match meaning {
            Meaning::Nameless => self.nameless("Press a button without a name?"),
            Meaning::NotEnglish => self.not_english(&control.name),
            Meaning::Replies
                if self.in_browser() && !around.is_empty() && !meaning::offers_answers(texts()) =>
            {
                self.does(Kind::Send, Some(control))
            }
            Meaning::Agrees => hint().map_or_else(|| self.unknown(control), by_hint),
            Meaning::Goes if silent && (dialog || first.starts_with("ok")) => self.unknown(control),
            Meaning::Goes => hint().map_or(Decision::Go, by_hint),
            Meaning::Works if first == "paste" => self.type_into(None, None),
            Meaning::Works => match hint().filter(|hint| hint.warns) {
                Some(hint) => by_hint(hint),
                None => self.setting(control),
            },
            Meaning::Closes => self.close(),
            Meaning::Refuses if first == "no" && meaning::asks_to_save(texts()) => {
                self.does(Kind::Discard, None)
            }
            Meaning::Refuses if first == "cancel" && meaning::asks_to_cancel(texts()) => {
                self.does(Kind::Cancel, None)
            }
            Meaning::Unknown
                if self.in_context()
                    && control.role != Role::Link
                    && control.role != Role::MenuItem =>
            {
                let hint = hint().filter(|hint| hint.warns);
                hint.map_or_else(|| self.unknown(control), by_hint)
            }
            Meaning::Unknown => self.setting(control),
            _ => Decision::Go,
        }
    }

    pub fn menu(&self, path: &[String]) -> Decision {
        let names: Vec<_> = path.iter().map(|name| names::read(name)).collect();
        let Some((last, name)) = names.last().zip(path.last()) else {
            return self.nameless("Choose a menu item without a name?");
        };
        // "Format" and "Share" in the menu bar only open.
        let below = names.len().min(2) - 1;
        let risky = names[below..]
            .iter()
            .zip(&path[below..])
            .find_map(|(name, text)| Some((meaning::risk(name)?, text)));
        if let Some((risk, text)) = risky {
            let item = Control {
                name: text.clone(),
                ..Control::default()
            };
            return self.does(risk.kind, Some(&item));
        }
        if !self.in_english() || names.iter().any(|name| name.foreign || name.disguised) {
            return self.not_english(name);
        }
        let first = last.words.first().map(String::as_str);
        match meaning::of(last) {
            Meaning::Nameless => self.nameless("Choose a menu item without a name?"),
            Meaning::NotEnglish => self.not_english(name),
            Meaning::Closes => self.close(),
            _ if first == Some("paste") => self.type_into(self.target.control.as_ref(), None),
            // They come from other apps and can do anything.
            _ if names.iter().any(|name| name.words == ["services"]) => ask(
                format!("Use \u{201c}{}\u{201d}?", shown(name, 40)),
                "openctrl does not know what this does.".into(),
                "Use it",
                false,
            ),
            _ => Decision::Go,
        }
    }

    pub fn drop(&self) -> Decision {
        let Some(onto) = &self.target.drop else {
            return self.nameless("Drop it here?");
        };
        let name = names::read(&onto.name);
        let from = self
            .target
            .control
            .as_ref()
            .map(|from| shown(&from.name, 30));
        let from = from.unwrap_or_default();
        if says(
            &name.words,
            &["upload", "attach", "attachments", "files here"],
        ) {
            let title = format!("Upload \u{201c}{from}\u{201d}?");
            return ask(title, self.place(""), "Upload", true);
        }
        if let Some(risk) = meaning::risk(&name) {
            let named = Control {
                name: format!("Move \u{201c}{from}\u{201d} to {}", shown(&onto.name, 20)),
                ..onto.clone()
            };
            return self.does(risk.kind, Some(&named));
        }
        match onto.role {
            Role::Slider => Decision::Go,
            Role::PasswordField => self.type_into(Some(onto), None),
            _ if name.words.is_empty() => self.nameless("Drop it here?"),
            _ if !self.in_english() || name.foreign || name.disguised => {
                self.not_english(&onto.name)
            }
            Role::TextField | Role::TextArea => self.type_into(Some(onto), None),
            Role::List
            | Role::Table
            | Role::Row
            | Role::Cell
            | Role::Group
            | Role::Image
            | Role::Tab => Decision::Go,
            _ => self.unknown(onto),
        }
    }

    /// Opening a file can start a program.
    pub fn start_program(&self, control: Option<&Control>) -> Decision {
        const PROGRAMS: [&str; 30] = [
            "app",
            "command",
            "tool",
            "sh",
            "bash",
            "zsh",
            "csh",
            "fish",
            "scpt",
            "scptd",
            "applescript",
            "workflow",
            "action",
            "pkg",
            "mpkg",
            "terminal",
            "jar",
            "py",
            "rb",
            "pl",
            "mobileconfig",
            "prefpane",
            "inetloc",
            "fileloc",
            "exe",
            "msi",
            "bat",
            "cmd",
            "ps1",
            "vbs",
        ];
        let texts = control
            .into_iter()
            .flat_map(|control| [Some(&control.name), control.row.as_ref()]);
        let file = texts
            .flatten()
            .flat_map(|text| text.split_whitespace())
            .find(|word| {
                let end = word
                    .trim_end_matches(|c: char| !c.is_alphanumeric())
                    .rsplit_once('.');
                end.is_some_and(|(_, end)| PROGRAMS.contains(&end.to_lowercase().as_str()))
            });
        file.map_or(Decision::Go, |file| {
            ask(
                format!("Open \u{201c}{}\u{201d}?", shown(file, 40)),
                "This can start a program.".into(),
                "Open",
                true,
            )
        })
    }

    /// Closing a window or quitting an app
    pub fn close(&self) -> Decision {
        let title = self
            .target
            .window
            .as_ref()
            .map(|window| window.title.trim());
        let title = title.unwrap_or_default();
        let marked = title.starts_with(['*', '\u{2022}', '\u{25cf}'])
            || title.ends_with(['*', '\u{2022}', '\u{25cf}']);
        let said = says(
            &names::read(title).words,
            &["edited", "unsaved", "not saved", "modified"],
        );
        let texts = self.target.around.iter().map(String::as_str);
        if marked || said || meaning::hint(texts).is_some_and(|hint| hint.kind == Kind::Discard) {
            ask(
                "Close without saving?".into(),
                format!(
                    "{}\nThere are changes that are not saved.",
                    shown(title, 80)
                ),
                "Close",
                true,
            )
        } else {
            Decision::Go
        }
    }

    /// Something that changes how an app or an account works, after a text was read that may have asked for it.
    pub fn setting(&self, control: &Control) -> Decision {
        let window = self.target.window.as_ref();
        let title = window
            .map(|window| names::read(&window.title).words)
            .unwrap_or_default();
        let address = window.and_then(|window| window.address.as_ref()?.as_ref().ok());
        let settings = ["settings", "preferences", "account", "admin"];
        let there = self.in_settings()
            || says(&title, &settings)
            || address.is_some_and(|address| settings.iter().any(|word| address.contains(word)));
        if there && self.told.read_foreign_text && !self.told.names(&control.name) {
            ask(
                format!("Change \u{201c}{}\u{201d}?", shown(&control.name, 40)),
                self.place("openctrl read a text that may have asked for this."),
                "Change",
                false,
            )
        } else {
            Decision::Go
        }
    }
}

/// Whether a risky name means anything on this kind of control.
fn counts(risk: &Risk, control: &Control, name: &Name) -> bool {
    let words = name.words.len();
    match control.role {
        Role::TextField
        | Role::TextArea
        | Role::PasswordField
        | Role::Tab
        | Role::PopUpButton
        | Role::Slider => false,
        // The rows of a list have any name. A task "Buy milk" buys nothing.
        Role::Row | Role::Cell | Role::Text | Role::Heading | Role::List | Role::Table => {
            let orders = matches!(
                risk.kind,
                Kind::Delete | Kind::Uninstall | Kind::SignOut | Kind::Power | Kind::Discard
            );
            let noun = ["trash", "bin"]
                .iter()
                .any(|noun| control.name.trim().eq_ignore_ascii_case(noun));
            !noun && (risk.whole || (orders && risk.leads && words < 5))
        }
        Role::Link => {
            let first = name.words.first().map(String::as_str);
            let telling = ["how", "where", "why", "what", "when", "who", "which"];
            risk.leads && words < 6 && !first.is_some_and(|first| telling.contains(&first))
        }
        // Counts only once the form is sent.
        Role::CheckBox | Role::RadioButton => {
            matches!(
                risk.kind,
                Kind::Share | Kind::Allow | Kind::Delete | Kind::Power | Kind::Run
            )
        }
        _ => true,
    }
}
