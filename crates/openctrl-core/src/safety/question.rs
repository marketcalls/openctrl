//! How a question is put to a person who is no developer.

use super::decision::{Decision, ask, ask_by_name};
use super::judge::Judge;
use super::meaning::{self, Kind, is_price};
use super::names::{self, capital, read, shown};
use super::said::is_furniture;
use crate::screen::{Control, Role};

impl Judge<'_> {
    /// Something from the list of what needs a yes, unless the person already gave it.
    pub fn does(&self, kind: Kind, control: Option<&Control>) -> Decision {
        let name = control.map(|control| control.name.as_str());
        if kind == Kind::Send {
            return self.send(name, None);
        }
        let toggle = |control: &&Control| {
            matches!(
                control.role,
                Role::Switch | Role::CheckBox | Role::RadioButton
            )
        };
        if let Some(control) = control.filter(toggle) {
            let title = format!("Change \u{201c}{}\u{201d}?", shown(&control.name, 40));
            return ask(title, self.about(), "Change", true);
        }
        let row = control.and_then(|control| control.row.as_deref());
        let name = name.filter(|name| !name.trim().is_empty());
        needs_yes(kind, name, row, self.about())
    }

    pub fn does_as_the_dialog_says(&self, hint: meaning::Hint) -> Decision {
        if hint.kind == Kind::Send {
            return self.send(None, None);
        }
        needs_yes(hint.kind, hint.order.as_deref(), None, self.about())
    }

    /// `typed` is a text that was not in the field yet when it was looked up.
    pub fn send(&self, name: Option<&str>, typed: Option<&str>) -> Decision {
        let plain = [
            "send",
            "send now",
            "send message",
            "reply",
            "post",
            "submit",
        ];
        let words = name
            .map(|name| names::read(name).words.join(" "))
            .unwrap_or_default();
        let ordinary = words.is_empty() || plain.contains(&words.as_str());
        let mut strings = self.target.around.clone();
        let field = self
            .target
            .control
            .as_ref()
            .and_then(|control| control.value.as_deref());
        strings.push(format!(
            "{}{}",
            field.unwrap_or_default(),
            typed.unwrap_or_default()
        ));
        strings.retain(|text| !text.trim().is_empty());
        strings.dedup();
        let title = self
            .target
            .window
            .as_ref()
            .map(|window| window.title.as_str());
        let title = title.unwrap_or_default();
        if ordinary && !self.in_messenger() && self.in_english() && self.told.sends(&strings, title)
        {
            return Decision::Go;
        }
        let verb = match words.as_str() {
            "post" | "submit" => capital(&words),
            _ if ordinary => "Send".into(),
            _ => return needs_yes(Kind::Send, name, None, self.about()),
        };
        let thing = if verb == "Send" {
            "this message"
        } else {
            "this"
        };
        // The person says yes to all of it, so all of it must be there.
        strings.retain(|text| !is_furniture(text));
        ask(
            format!("{verb} {thing}?"),
            self.place(&strings.join("\n")),
            &verb,
            false,
        )
    }

    pub fn unknown(&self, control: &Control) -> Decision {
        ask(
            format!("Press \u{201c}{}\u{201d}?", shown(&control.name, 40)),
            self.about(),
            "Press",
            false,
        )
    }

    pub fn nameless(&self, title: &str) -> Decision {
        let about = self.place("openctrl cannot tell what this is.");
        ask(title.into(), about, "Go on", false)
    }

    pub fn not_english(&self, name: &str) -> Decision {
        ask(
            format!("Press \u{201c}{}\u{201d}?", shown(name, 40)),
            self.place("openctrl only understands English for certain."),
            "Press",
            false,
        )
    }

    /// The texts of the dialog or the thing itself, and where it is.
    fn about(&self) -> String {
        let row = self
            .target
            .control
            .iter()
            .filter_map(|control| control.row.as_deref());
        let texts: Vec<_> = self
            .target
            .around
            .iter()
            .map(String::as_str)
            .chain(row)
            .collect();
        let texts = texts.join("\n");
        let start = texts
            .char_indices()
            .nth(1_000)
            .map_or(texts.as_str(), |(at, _)| &texts[..at]);
        let more = if start.len() < texts.len() {
            "\u{2026}"
        } else {
            ""
        };
        self.place(&format!("{start}{more}"))
    }

    /// Ends with the app and the window or website, so that nobody has to guess.
    pub fn place(&self, text: &str) -> String {
        let app = shown(&self.target.app.name, 40);
        let window = self
            .target
            .window
            .as_ref()
            .map(|window| shown(&window.title, 60));
        let place = match (self.host(), window) {
            (Some(host), _) => format!("On {host}"),
            (None, Some(window)) if !window.is_empty() && window != app => {
                format!("In {app}, \u{201c}{window}\u{201d}")
            }
            _ => format!("In {app}"),
        };
        let visible: String = text.chars().filter(|&c| !names::is_invisible(c)).collect();
        if visible.trim().is_empty() {
            place
        } else {
            format!("{}\n{place}", visible.trim())
        }
    }
}

impl Kind {
    /// The question if there is no better name for it, the button for yes, and whether it is final.
    fn plainly(self) -> (&'static str, &'static str, bool) {
        match self {
            Kind::Pay => ("Pay?", "Pay", true),
            Kind::Buy => ("Buy this?", "Buy", true),
            Kind::Delete => ("Delete this?", "Delete", true),
            Kind::Uninstall => ("Uninstall this?", "Uninstall", true),
            Kind::Discard => ("Go on without saving?", "Don\u{2019}t save", true),
            Kind::Replace => ("Replace what is there?", "Replace", true),
            Kind::Cancel => ("Cancel this?", "Cancel it", true),
            Kind::Share => ("Share this?", "Share", true),
            Kind::Allow => ("Allow this?", "Allow", false),
            Kind::Install => ("Install this?", "Install", false),
            Kind::Run => ("Run this program?", "Run", true),
            Kind::Power => ("Switch this off?", "Go on", true),
            Kind::SignOut => ("Sign out?", "Sign out", false),
            Kind::Send => ("Send this?", "Send", false),
            Kind::Final => ("Go on? It cannot be undone.", "Go on", true),
        }
    }
}

/// `name` is what the button says, if that already tells what it does. `thing` is what it would do it to.
pub(super) fn needs_yes(
    kind: Kind,
    name: Option<&str>,
    thing: Option<&str>,
    about: String,
) -> Decision {
    let (plain, verb, danger) = kind.plainly();
    let name = name.map(|name| {
        let end = |c: char| c.is_whitespace() || "\u{2026}.?!:".contains(c);
        let name = shown(name, 60).trim_matches(end).to_owned();
        let looks = read(&name);
        let from_code =
            !name.contains(' ') && (looks.words.len() > 1 || name.starts_with(char::is_lowercase));
        match () {
            _ if is_price(&name) => format!("Buy for {name}"),
            // So that a person sees what it is, not what it is made of.
            _ if looks.disguised || (from_code && looks.pieces.len() > 1) => {
                capital(&looks.pieces.join(" "))
            }
            _ => name,
        }
    });
    let title = match (&name, thing) {
        // "Delete" says less than "Delete 3 files".
        (Some(name), Some(thing)) if name.split_whitespace().count() < 3 => {
            format!("{name} \u{201c}{}\u{201d}?", shown(thing, 40))
        }
        (Some(name), _) if !name.is_empty() => format!("{name}?"),
        _ => plain.into(),
    };
    let yes = name.filter(|name| !name.is_empty() && name.chars().count() < 20);
    ask_by_name(title, about, yes.as_deref().unwrap_or(verb), verb, danger)
}
