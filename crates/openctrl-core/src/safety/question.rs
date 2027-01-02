//! How a question is put to a person who is no developer.

use super::Canvas;
use super::decision::{self, Decision, ask, ask_by_name, deletes};
use super::judge::{Judge, says};
use super::meaning::{self, Kind, is_only_price};
use super::names::{self, capital, read, shown};
use super::ordered::is_in;
use super::said::{doubtful, is_furniture};
use super::unasked::Act;
use crate::action::Action;
use crate::screen::{Control, Role};

impl Judge<'_> {
    /// Something from the list of what needs a yes, unless the person already gave it.
    pub fn does(&self, kind: Kind, control: Option<&Control>) -> Decision {
        let does = self.does_one_thing(kind, control);
        // "Delete and notify"
        let name = control.map(|control| control.name.as_str());
        match name.filter(|name| kind == Kind::Delete && tells_somebody(name)) {
            Some(name) => decision::does(Act::named(Kind::Send, Some(name)), does),
            None => does,
        }
    }

    fn does_one_thing(&self, kind: Kind, control: Option<&Control>) -> Decision {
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
            let asked = ask(title, self.about(), "Change", true);
            return decision::does(Act::switch(kind, &control.name), asked);
        }
        if kind == Kind::Delete && self.is_agreed_to_delete() {
            return Decision::Go;
        }
        let name = name.filter(|name| !name.trim().is_empty());
        if let Some(thing) = self.selected() {
            let names = self.target.selected.iter();
            let names: Vec<_> = names
                .filter(|name| !name.trim().is_empty())
                .map(String::as_str)
                .collect();
            let mut about = names.join("\n");
            if names.len() < self.target.selected.len() {
                about.push_str("\nPart of it has no name that openctrl can read.");
            }
            let only = Some(names.as_slice()).filter(|names| names.len() == 1);
            let only = only.filter(|_| kind == Kind::Delete && self.target.selected.len() == 1);
            let act = Act::named(kind, name);
            let asked = needs_yes(act, name, Some(thing), self.place(&about));
            let asked = self.unless_it_is_a_move(kind, name, asked);
            return deletes(asked, only.map(|names| names[0]));
        }
        let row = control.and_then(|control| control.row.as_deref());
        let thing = row.map(|row| format!(" \u{201c}{}\u{201d}", shown(row, 40)));
        let is_delete = || name.is_some_and(|name| read(name).words == ["delete"]);
        let act = match kind {
            Kind::Share if self.is_way_out(name) => Act::way_out(name),
            Kind::Discard if self.loses_changes() => Act::in_dialog(kind, name),
            // It may be about a program that came from somebody else.
            Kind::Run if self.asks_something() => Act::in_dialog(kind, name),
            // A button of this name can delete all of it, and the one in a menu needs something that is selected.
            Kind::Delete if matches!(self.action, Action::Menu(_)) && is_delete() => {
                Act::named(kind, name).without_a_name()
            }
            _ => Act::named(kind, name),
        };
        let asked = needs_yes(act, name, thing, self.about());
        let asked = self.unless_it_is_a_move(kind, name, asked);
        let is_for_layers = control.is_some_and(|control| self.is_for_layers(control));
        let asked = match is_for_layers {
            true => decision::orders_nothing(asked),
            false => asked,
        };
        deletes(asked, row.filter(|_| kind == Kind::Delete))
    }

    /// "Leave" ends a call, but in "Leave site? Changes may not be saved" it is no answer to "hang up".
    fn loses_changes(&self) -> bool {
        let mut texts = self.target.around.iter();
        texts.any(|text| says(&read(text).words, &["changes", "unsaved", "saved", "lose"]))
    }

    /// "Share" alone opens a list, and on some systems the way to a file leads through it. "Share “Budget”" opens the same one.
    fn is_way_out(&self, name: Option<&str>) -> bool {
        let is_thing = |rest: &str| {
            let rest = rest.trim();
            rest.starts_with(['\u{201c}', '"', '\'', '\u{2018}'])
                && rest.ends_with(['\u{201d}', '"', '\'', '\u{2019}'])
        };
        let opens = |name: &str| {
            let rest = name.trim().strip_prefix("Share ");
            read(name).words == ["share"] || rest.is_some_and(is_thing)
        };
        name.is_some_and(opens) && !self.is_written()
    }

    /// Whoever asked for the game asked for its moves.
    fn unless_it_is_a_move(&self, kind: Kind, name: Option<&str>, asked: Decision) -> Decision {
        match self.is_a_move(kind, name) {
            true => decision::orders_nothing(asked),
            false => asked,
        }
    }

    /// "Discard" in a game of cards, and "Submit" below the word of a puzzle. With money in it, it is more than a move.
    fn is_a_move(&self, kind: Kind, name: Option<&str>) -> bool {
        let moves: &[&str] = match kind {
            Kind::Discard => &["discard", "discard card", "discard cards", "discard pile"],
            Kind::Send => &["submit", "submit guess", "submit answer", "submit word"],
            Kind::Delete => &["erase", "delete letter"],
            _ => return false,
        };
        let words = name.map(|name| read(name).words.join(" "));
        let costs = |text: &str| {
            meaning::names_a_price(text)
                || says(&read(text).words, &["real money", "cash", "stake"])
        };
        let mut texts = self.target.around.iter().map(String::as_str);
        words.is_some_and(|words| moves.contains(&words.as_str()))
            && self.canvas() == Some(Canvas::Game)
            && (kind == Kind::Discard || self.target.selected.is_empty() && self.holds_a_guess())
            && !self.asks_something()
            && !self.among_messages()
            && !texts.any(costs)
            && !self.painted_around().any(costs)
    }

    /// The menu item "Order", for what lies in front and what behind. The letter of a shortcut can stand after it.
    fn is_for_layers(&self, control: &Control) -> bool {
        let words = read(&control.name).words;
        let is_order = match words.as_slice() {
            [order] => order == "order",
            [order, key] => order == "order" && key.chars().count() == 1,
            _ => false,
        };
        is_order && control.role == Role::MenuItem && self.told.request().sorts_layers()
    }

    /// Whether nothing stands in the fields there that could be meant for somebody.
    fn holds_a_guess(&self) -> bool {
        const GUESSES: [&str; 8] = [
            "guess", "answer", "word", "letter", "clue", "square", "row", "column",
        ];
        self.target.fields.iter().all(|field| {
            field.content.trim().chars().count() <= 1 || says(&read(&field.name).words, &GUESSES)
        })
    }

    /// The person just said yes to deleting this one thing, and now the app itself asks whether to delete it. Anything more in its
    /// question, and any other button, is something new.
    fn is_agreed_to_delete(&self) -> bool {
        const YES: [&str; 11] = [
            "delete",
            "delete it",
            "delete now",
            "yes",
            "yes delete",
            "yes delete it",
            "remove",
            "ok",
            "confirm",
            "move to trash",
            "move to bin",
        ];
        const MORE: [&str; 13] = [
            "all",
            "every",
            "everything",
            "everyone",
            "other",
            "others",
            "entire",
            "whole",
            "account",
            "contents",
            "inside",
            "too",
            "also",
        ];
        let Some((place, thing)) = &self.told.agreed_to_delete else {
            return false;
        };
        let presses = matches!(
            self.action,
            Action::Press(_) | Action::Also(_) | Action::ClickAt { .. }
        );
        let button = self.target.control.as_ref();
        let button =
            button.filter(|button| presses && button.role == Role::Button && button.row.is_none());
        let Some(button) = button else {
            return false;
        };
        let says_yes = YES.contains(&read(&button.name).words.join(" ").as_str());
        let around = self.texts_around(button);
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
        let mut named = false;
        let more = around.iter().any(|text| {
            let mut rest = String::new();
            let mut last = 0;
            for (at, _) in text.match_indices(thing.as_str()) {
                let end = at + thing.len();
                if edge(text[..at].chars().next_back()) && edge(text[end..].chars().next()) {
                    named = true;
                    rest.push_str(&text[last..at]);
                    last = end;
                }
            }
            rest.push_str(&text[last..]);
            let words = read(&rest).words;
            rest.contains(char::is_numeric)
                || words.iter().any(|word| MORE.contains(&word.as_str()))
        });
        let clear = thing.chars().filter(|c| c.is_alphanumeric()).count() > 2;
        let dialog = self.in_dialog() || self.target.certain;
        let kinds = meaning::hint(around.iter().copied());
        dialog
            && self.target.complete
            && self.in_english()
            && self.reaches_only(|there| there == place)
            && says_yes
            && clear
            && named
            && !more
            && kinds.is_none_or(|hint| matches!(hint.kind, Kind::Delete | Kind::Final))
    }

    /// What a menu command, a key or a button outside of any row would do it to, for a title.
    pub fn selected(&self) -> Option<String> {
        let row = self.target.control.as_ref().and_then(|it| it.row.as_ref());
        let applies = match self.action {
            Action::Menu(_) | Action::Key(..) => true,
            Action::Press(_) | Action::Also(_) | Action::ClickAt { .. } => row.is_none(),
            _ => false,
        };
        match self.target.selected.as_slice() {
            _ if !applies => None,
            [] => None,
            [only] if !only.trim().is_empty() => {
                Some(format!(" \u{201c}{}\u{201d}", shown(only, 40)))
            }
            several => Some(format!(": {} items", several.len())),
        }
    }

    pub fn does_as_the_dialog_says(&self, hint: meaning::Hint) -> Decision {
        if hint.kind == Kind::Send {
            return self.send(None, None);
        }
        if matches!(hint.kind, Kind::Delete | Kind::Final) && self.is_agreed_to_delete() {
            return Decision::Go;
        }
        let order = hint.order.as_deref();
        let act = Act::in_dialog(hint.kind, order);
        needs_yes(act, order, None, self.about())
    }

    /// `typed` is a text that was not in the field yet when it was looked up.
    pub fn send(&self, name: Option<&str>, typed: Option<&str>) -> Decision {
        self.unless_it_is_a_move(Kind::Send, name, self.sends(name, typed))
    }

    /// By a button that is only called "Save" or "OK".
    pub fn saves_a_message(&self) -> Decision {
        let mut asked = self.send(None, None);
        if let Decision::Ask(asked) = &mut asked {
            let acts = asked.needs.acts.iter_mut();
            acts.filter(|act| **act == Act::of(Kind::Send))
                .for_each(|act| *act = Act::saves_a_message());
        }
        asked
    }

    fn sends(&self, name: Option<&str>, typed: Option<&str>) -> Decision {
        let plain = [
            "send",
            "send now",
            "send message",
            "reply",
            "post",
            "submit",
        ];
        let words = name.map(said_plainly).unwrap_or_default();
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
        // What could not be read may be another recipient.
        let known = self.target.complete && self.in_english();
        let said = || self.told.sends(&strings, title) || (typed.is_none() && self.is_said_form());
        if ordinary && known && !self.in_messenger() && said() {
            return Decision::Go;
        }
        let verb = match words.as_str() {
            "post" | "submit" => capital(&words),
            _ if ordinary => "Send".into(),
            _ => {
                let act = Act::named(Kind::Send, name);
                return needs_yes(act, name, None, self.about());
            }
        };
        let thing = if verb == "Send" {
            "this message"
        } else {
            "this"
        };
        if !self.target.fields.is_empty() {
            strings = self.goes_out(strings.pop());
        }
        // The person says yes to all of it, so all of it must be there.
        strings.retain(|text| !is_furniture(text));
        if !self.target.complete {
            strings.push("openctrl could not read everything in this window.".into());
        }
        let asked = ask(
            format!("{verb} {thing}?"),
            self.place(&strings.join("\n")),
            &verb,
            false,
        );
        decision::needs(asked, |needs| {
            needs.acts.push(Act::named(Kind::Send, name));
            needs.is_message = verb == "Send";
        })
    }

    /// A form on the page that the person meant, filled in with nothing but words of the request, which also says to send it.
    fn is_said_form(&self) -> bool {
        let words = self.told.words.as_deref().unwrap_or_default();
        let orders = read(words).words;
        let ordered =
            says(&orders, &["send", "submit"]) && says(&orders, &["form"]) && !doubtful(words);
        let meant = |place: &str| {
            self.told.names_site(place) || self.told.began_in.as_deref() == Some(place)
        };
        let there = !self.hosts().is_empty() && self.reaches_only(meant);
        let fields = self.target.fields.iter();
        let mut filled = fields
            .map(|field| field.content.trim())
            .filter(|text| !text.is_empty())
            .peekable();
        let has_some = filled.peek().is_some();
        let Some(button) = &self.target.control else {
            return false;
        };
        let around = self.texts_around(button);
        let hint = meaning::hint(around.iter().copied());
        ordered
            && there
            && has_some
            && button.role == Role::Button
            && filled.all(|text| self.told.has_words(text))
            && !around.iter().any(|text| is_attached(text))
            && hint.is_none_or(|hint| hint.kind == Kind::Send)
    }

    /// The fields and the files. Everything else in a chat was there before, or comes from others while the question is open.
    pub fn goes_out(&self, draft: Option<String>) -> Vec<String> {
        let control = self.target.control.as_ref();
        let old = control.and_then(|control| control.value.as_deref());
        let fields = self.target.fields.iter();
        let filled = fields.filter(|field| {
            let is_draft = Some(field.content.as_str()) == old && draft.is_some();
            !field.content.trim().is_empty() && !is_draft
        });
        let written: Vec<_> = filled.map(|field| field.content.clone()).collect();
        let files = self.target.around.iter().filter(|text| {
            !written.contains(text) && Some(text.as_str()) != old && is_attached(text)
        });
        let files: Vec<_> = files.cloned().collect();
        let draft = draft.filter(|draft| !written.contains(draft));
        // Without a draft of its own, this is only the last thing around.
        let draft = draft.filter(|_| old.is_some());
        written.into_iter().chain(draft).chain(files).collect()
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

    /// The same question. If the texts around say what the button does, it needs an order for that.
    pub fn if_warned(&self, around: Vec<&str>, decision: Decision) -> Decision {
        match meaning::hint(around.into_iter()).filter(|hint| hint.warns) {
            Some(hint) => {
                let act = Act::in_dialog(hint.kind, hint.order.as_deref());
                decision::does(act, decision)
            }
            None => decision,
        }
    }

    /// The texts of the dialog or the thing itself, and where it is.
    pub fn about(&self) -> String {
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
            .chain(self.painted_around())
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
    pub fn plainly(self) -> (&'static str, &'static str, bool) {
        match self {
            Kind::Pay => ("Pay?", "Pay", true),
            Kind::Buy => ("Buy this?", "Buy", true),
            Kind::Delete => ("Delete this?", "Delete", true),
            Kind::Uninstall => ("Uninstall this?", "Uninstall", true),
            Kind::Discard => ("Go on without saving?", "Don\u{2019}t save", true),
            Kind::Replace => ("Replace what is there?", "Replace", true),
            Kind::Cancel => ("Cancel this?", "Cancel it", true),
            Kind::Share => ("Share this?", "Share", true),
            Kind::Upload => ("Upload this?", "Upload", true),
            Kind::Allow => ("Allow this?", "Allow", false),
            Kind::Install => ("Install this?", "Install", false),
            Kind::Run => ("Run this program?", "Run", true),
            Kind::Inside => (
                "Start the programs inside this document?",
                "Start them",
                true,
            ),
            Kind::Power => ("Switch this off?", "Go on", true),
            Kind::SignOut => ("Sign out?", "Sign out", false),
            Kind::Send => ("Send this?", "Send", false),
            Kind::Sign => ("Sign this?", "Sign", true),
            Kind::Final => ("Go on? It cannot be undone.", "Go on", true),
        }
    }
}

/// `name` is what the button says, if that already tells what it does. `thing` is what it would do it to.
pub(super) fn needs_yes(
    act: Act,
    name: Option<&str>,
    thing: Option<String>,
    about: String,
) -> Decision {
    let kind = act.kind;
    let (plain, verb, danger) = kind.plainly();
    let name = name.map(|name| {
        let end = |c: char| c.is_whitespace() || "\u{2026}.?!:".contains(c);
        let name = shown(name, 60).trim_matches(end).to_owned();
        let looks = read(&name);
        let from_code =
            !name.contains(' ') && (looks.words.len() > 1 || name.starts_with(char::is_lowercase));
        match () {
            _ if is_only_price(&name) => format!("Buy for {name}"),
            // So that a person sees what it is, not what it is made of.
            _ if looks.disguised || (from_code && looks.pieces.len() > 1) => {
                capital(&without_code(&looks.pieces).join(" "))
            }
            _ => name,
        }
    });
    let title = match (&name, thing) {
        // "Delete" says less than "Delete 3 files".
        (Some(name), Some(thing)) if name.split_whitespace().count() < 4 => {
            format!("{name}{thing}?")
        }
        (Some(name), _) if !name.is_empty() => format!("{name}?"),
        _ => plain.into(),
    };
    let no = refused(kind, name.as_deref()).unwrap_or(verb);
    let yes = name
        .as_deref()
        .filter(|name| !name.is_empty() && name.chars().count() < 20);
    let asked = ask_by_name(title, about, yes.unwrap_or(verb), no, danger);
    decision::does(act, asked)
}

/// What the person would not do. "Don't send" is no answer to "Exit group?", and the no has to have the verb of the yes.
fn refused(kind: Kind, name: Option<&str>) -> Option<&'static str> {
    const VERBS: &[&str] = &[
        "sign up",
        "sign in",
        "sign out",
        "log in",
        "log out",
        "opt in",
        "opt out",
        "go live",
        "accept",
        "add",
        "admit",
        "allow",
        "answer",
        "apply",
        "approve",
        "archive",
        "ban",
        "block",
        "book",
        "broadcast",
        "call",
        "change",
        "clear",
        "close",
        "connect",
        "create",
        "decline",
        "delete",
        "deploy",
        "discard",
        "disconnect",
        "empty",
        "end",
        "erase",
        "exit",
        "extend",
        "follow",
        "generate",
        "grant",
        "install",
        "invite",
        "join",
        "kick",
        "leave",
        "merge",
        "move",
        "open",
        "order",
        "pair",
        "post",
        "present",
        "publish",
        "push",
        "quit",
        "reject",
        "release",
        "remove",
        "rent",
        "reorder",
        "replace",
        "report",
        "request",
        "reserve",
        "reset",
        "resign",
        "restart",
        "revoke",
        "run",
        "send",
        "share",
        "shut down",
        "sign",
        "start",
        "submit",
        "subscribe",
        "transfer",
        "trust",
        "uninstall",
        "unlink",
        "unlock",
        "unsubscribe",
        "update",
        "upgrade",
        "upload",
        "vote",
    ];
    let words = read(name.filter(|name| !name.is_empty())?).words.join(" ");
    let begins = |verb: &&&str| {
        let rest = words.strip_prefix(**verb);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    };
    let verb = VERBS.iter().find(begins).copied();
    match kind {
        Kind::Send => Some(verb.unwrap_or("do it")),
        // "Don't cancel it", because "don't cancel" can also be meant for the order.
        _ => verb,
    }
}

/// "ic_send" and "btnDelete" without what only programmers say.
fn without_code(words: &[String]) -> Vec<String> {
    const CODE: &str = "ic ico icon img image btn button cmd fab action";
    let is_word = |word: &&String| !is_in(CODE, word);
    let rest: Vec<_> = words.iter().filter(is_word).cloned().collect();
    if rest.is_empty() { words.into() } else { rest }
}

fn said_plainly(name: &str) -> String {
    let read = names::read(name);
    match name.trim().contains(' ') {
        true => read.words.join(" "),
        false => without_code(&read.pieces).join(" "),
    }
}

/// As the name of a file has.
pub(super) fn has_ending(text: &str) -> bool {
    text.rsplit_once('.').is_some_and(|(name, ending)| {
        !name.is_empty()
            && (2..=5).contains(&ending.len())
            && ending.chars().all(|c| c.is_ascii_alphanumeric())
    })
}

/// "Delete and notify", but neither "Delete and don't notify" nor "Delete mail"
fn tells_somebody(name: &str) -> bool {
    const TELLS: [&str; 6] = ["notify", "send", "email", "mail", "tell", "inform"];
    const NOT: [&str; 5] = ["dont", "not", "without", "never", "no"];
    let words = read(name).words;
    let before = |at: usize| at.checked_sub(1).map_or("", |at| words[at].as_str());
    words.iter().enumerate().any(|(at, word)| {
        let is_second = before(at) == "and" || word == "notify" && at > 0;
        TELLS.contains(&word.as_str()) && is_second && !NOT.contains(&before(at))
    })
}

/// The name of a file, or a line that counts them.
fn is_attached(text: &str) -> bool {
    let text = text.trim();
    let ending = has_ending(text);
    let words = read(text).words;
    let counts = ["attachment", "attachments", "attached"];
    (ending && text.chars().count() < 100)
        || words.iter().any(|word| counts.contains(&word.as_str()))
}
