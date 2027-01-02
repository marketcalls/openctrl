//! What typed text and keys do. Return, a shortcut and a line break count as what they set off.

mod addresses;
mod keys;

use addresses::is_address_field;
use keys::{plain, pressed};

use super::decision::{
    Decision, ask, counts_as, does, gives_away, is_draft, led, line_by_line, never, of_kind,
    orders_nothing,
};
use super::judge::{Judge, is_secret, says};
use super::known;
use super::looking_up::is_field_for_it;
use super::meaning::{self, Kind};
use super::names::{self, capital, shown};
use super::opening::types;
use super::ordered::{About, Verbs};
use super::places;
use super::question::has_ending;
use super::unasked::{Act, recipients};
use super::{Canvas, Sensitive};
use crate::action::{Action, Keys};
use crate::address::Address;
use crate::passage::replaced;
use crate::screen::{Control, Role};
use std::collections::HashSet;

/// "B2", the name of a cell in a sheet to calculate in. A website names its rows as it likes, so there it says nothing.
pub(crate) fn is_in_sheet(name: &str) -> bool {
    let name = name.trim();
    let line = name.trim_start_matches(|it: char| it.is_ascii_uppercase());
    let letters = name.len() - line.len();
    (1..=3).contains(&letters)
        && line.starts_with(|it: char| ('1'..='9').contains(&it))
        && line.chars().all(|it| it.is_ascii_digit())
}

/// A cell of such a sheet that takes text.
pub(crate) fn is_a_cell(control: &Control) -> bool {
    control.role == Role::Cell && is_in_sheet(&control.name)
}

/// A word processor, or an app for slides or notes. Return only begins a new paragraph in their documents.
pub(crate) fn is_for_documents(app: &str) -> bool {
    const APPS: [&str; 10] = [
        "com.apple.notes",
        "com.apple.textedit",
        "com.apple.iwork.pages",
        "com.microsoft.word",
        "com.microsoft.onenote.mac",
        "notepad.exe",
        "microsoft.windowsnotepad_8wekyb3d8bbwe",
        "wordpad.exe",
        "winword.exe",
        "onenote.exe",
    ];
    let is = |entry: &&str| {
        places::is_app(app, entry) || app.to_lowercase().starts_with(&format!("{entry}!"))
    };
    is_for_slides(app) || APPS.iter().any(is)
}

/// One that shows nothing but presentations.
pub(crate) fn is_for_slides(app: &str) -> bool {
    const APPS: [&str; 3] = [
        "com.apple.iwork.keynote",
        "com.microsoft.powerpoint",
        "powerpnt.exe",
    ];
    APPS.iter().any(|entry| places::is_app(app, entry))
}

/// Control and minus delete cells there, or whole rows. In other apps they only make everything smaller.
pub(crate) fn is_for_sheets(app: &str) -> bool {
    const APPS: [&str; 5] = [
        "excel.exe",
        "com.microsoft.excel",
        "com.apple.iwork.numbers",
        "soffice.bin",
        "org.libreoffice.script",
    ];
    APPS.iter().any(|entry| places::is_app(app, entry))
}

impl Judge<'_> {
    pub fn set(&self, control: Option<&Control>, text: &str) -> Decision {
        let Some(control) = control else {
            return self.type_into(None, Some(text));
        };
        match control.role {
            // The new value is what gets chosen.
            Role::PopUpButton
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Slider
            | Role::Tab => {
                let chosen = Control {
                    role: Role::Switch,
                    name: text.into(),
                    ..Control::default()
                };
                let number = text.trim().parse::<f64>().is_ok();
                let by_value = || {
                    if number {
                        Decision::Go
                    } else {
                        self.press(Some(&chosen))
                    }
                };
                return self.press(Some(control)).and(by_value);
            }
            _ => {}
        }
        let old = control.value.as_deref().unwrap_or_default().trim();
        let one_line = matches!(control.role, Role::TextField | Role::Cell) && !old.contains('\n');
        let kept = one_line || text.contains(old) || is_correction(old, text);
        let lost = !old.is_empty() && (is_cut(old) || !kept);
        self.type_into(Some(control), Some(text)).and(|| {
            if !lost {
                return Decision::Go;
            }
            let asked = ask(
                "Replace this text?".into(),
                self.place(old),
                "Replace",
                true,
            );
            let asked = match self.is_message_field(control) {
                true => is_draft(led(asked)),
                false => led(asked),
            };
            match is_mostly_gone(old, text) {
                true => asked.and(|| self.lose(old, letters(text) == 0)),
                false => asked,
            }
        })
    }

    /// Whoever names the words does not lose anything by mistake, so only safe mode asks then. But a text from elsewhere may have
    /// asked for it.
    pub fn replace(&self, control: Option<&Control>, old: &str, new: &str) -> Decision {
        if control.is_some_and(is_secret) {
            return never("openctrl does not read passwords.");
        }
        self.type_into(control, Some(new))
            .and(|| match is_mostly_gone(old, new) {
                true => self.lose(old, letters(new) == 0),
                false => Decision::Go,
            })
    }

    /// Nobody else can have asked for it.
    fn is_their_own_wish(&self) -> bool {
        self.told.words.is_some() && !self.told.read_foreign_text
    }

    fn lose(&self, old: &str, is_deleted: bool) -> Decision {
        let (title, yes) = match is_deleted {
            true => ("Delete this text?", "Delete"),
            false => ("Replace this text?", "Replace"),
        };
        let asked = ask(title.into(), self.place(old), yes, true);
        let asked = match self.is_their_own_wish() {
            true => asked,
            false => led(asked),
        };
        counts_as(Sensitive::Deletes, asked)
    }

    /// The same in two steps: something is selected, and then a key or a text takes its place.
    pub fn overwrite(&self, control: Option<&Control>) -> Decision {
        let Some(new) = self.put_there(control) else {
            return Decision::Go;
        };
        let is_own = self.is_their_own_wish();
        // What is cut out comes back somewhere else.
        let moves = new.is_none() || self.cuts();
        if is_own && moves || control.is_some_and(is_secret) {
            return Decision::Go;
        }
        let selected = self.target.selected_text.as_deref().unwrap_or_default();
        let old = match (selected.trim(), &self.told.selected_in) {
            ("", Some(place)) if Some(place) == self.here().as_ref() => {
                let whole = control.filter(|it| holds_text(it));
                let whole = whole.and_then(|it| it.value.as_deref());
                whole.unwrap_or_default().trim()
            }
            ("", _) => return Decision::Go,
            (selected, _) => selected,
        };
        let is_unknown = old.is_empty() || is_cut(old);
        // Of their own wish, an unknown text is asked about only if nothing comes in its place.
        let counts = is_unknown && (!is_own || new == Some(""));
        match counts || is_mostly_gone(old, new.unwrap_or_default()) {
            true => self.lose(old, new == Some("")),
            false => Decision::Go,
        }
    }

    fn cuts(&self) -> bool {
        let is_cut = |name: &str| names::read(name).words == ["cut"];
        match self.action {
            Action::Key(_, keys) => pressed(keys, &plain(keys)) == "main x",
            Action::Menu(path) => path.last().is_some_and(|it| is_cut(it)),
            Action::Press(_) => self
                .target
                .control
                .as_ref()
                .is_some_and(|it| is_cut(&it.name)),
            _ => false,
        }
    }

    /// What comes in the place of the selected text with this step: nothing if it changes no text, and within that nothing if
    /// nobody knows it, as with paste. In a single line it says nothing, because that is soon written again, and most of them hold
    /// an address or a search.
    fn put_there(&self, control: Option<&Control>) -> Option<Option<&str>> {
        /// The one letter of a key.
        const LETTER: Option<&str> = Some("x");
        let by_name = |name: &str| {
            let words = names::read(name).words;
            match words.first().map(String::as_str) {
                Some("cut") if words.len() == 1 => Some(Some("")),
                Some("paste") => Some(None),
                _ => None,
            }
        };
        match self.action {
            Action::Menu(path) => return by_name(path.last()?),
            Action::Press(_) => return by_name(&control?.name),
            _ => {}
        }
        let control = control?;
        let has_lines = holds_text(control) || self.is_message_field(control);
        let other = matches!(control.role, Role::Group | Role::Other);
        let keys = match self.action {
            Action::Type(_, text) if has_lines || other => return Some(Some(text)),
            Action::Key(_, keys) => keys,
            _ => return None,
        };
        let key = plain(keys);
        let held = keys.main || keys.alt || keys.other;
        match pressed(keys, &key).as_str() {
            "main x" if has_lines || other => Some(Some("")),
            "main v" | "main shift v" | "main alt shift v" if has_lines || other => Some(None),
            _ if !has_lines => None,
            _ if matches!(key.as_str(), "backspace" | "delete") => Some(Some("")),
            "tab" => Some(LETTER),
            _ if !held && matches!(key.as_str(), "return" | "space") => Some(LETTER),
            _ if !held && key.chars().count() == 1 => Some(LETTER),
            _ => None,
        }
    }

    /// What the field holds afterwards, as far as anybody can tell.
    pub fn whole(&self, control: &Control, text: &str) -> String {
        let now = control.value.as_deref().unwrap_or_default();
        let replaced = match self.action {
            Action::SetValue(..) => Some(text.into()),
            Action::Replace { old, new, .. } => replaced(now, old, new),
            _ => None,
        };
        replaced.unwrap_or_else(|| format!("{now}{text}"))
    }

    /// A planted text can ask the AI to put a card number somewhere else. So the place must be one that the person named.
    pub fn fill_in(&self) -> Decision {
        let control = self.target.control.as_ref();
        if self.told.fills_in_secret
            && control.is_some_and(|control| is_address_field(self, control))
        {
            // From there it goes to a search site.
            return self.fill_in_at("the address bar".into(), "");
        }
        let hosts = self.hosts();
        let foreign = hosts.iter().find(|host| !self.told.names_site(host));
        let named = match hosts.is_empty() {
            true => self.told.names(&self.target.app.name),
            false => foreign.is_none(),
        };
        let page = !hosts.is_empty();
        let value = match self.action {
            Action::Type(_, text) | Action::SetValue(_, text) => Some(self.all_boxes(text)),
            _ => None,
        };
        let gave_it = |place: &str| value.is_some_and(|value| self.told.gave_it_here(place, value));
        let is_here = |place: &str| {
            self.told.writes_into(place, page)
                || self.told.fills_in_the_form(place)
                || gave_it(place)
        };
        let named = named || self.reaches_only(is_here);
        // Whoever gave it for this page did not doubt it, whatever the rest of the request says.
        if !self.told.fills_in_secret
            || (named && !self.told.doubts())
            || self.reaches_only(gave_it)
            || self.is_in_next_box()
        {
            return Decision::Go;
        }
        let place = foreign.map_or(shown(&self.target.app.name, 40), |host| shown(host, 60));
        self.fill_in_at(place, "")
    }

    /// With one box for each digit, the whole number is what the person said.
    fn all_boxes<'b>(&'b self, text: &'b str) -> &'b str {
        self.told.boxes.as_ref().map_or(text, |it| &it.whole)
    }

    /// Whether the box before this one got its part of the same number, and no other site is in this one.
    fn is_in_next_box(&self) -> bool {
        self.told.boxes.as_ref().is_some_and(|it| it.has_begun) && self.hosts().len() <= 1
    }

    pub fn fill_in_at(&self, place: String, address: &str) -> Decision {
        let why =
            "It is something that openctrl hides from the AI, such as a card number or a password.";
        gives_away(ask(
            format!("Fill in your own data in {place}?"),
            self.place(format!("{why}\n{address}").trim_end()),
            "Fill in",
            true,
        ))
    }

    /// `text` is nothing if nobody knows it, as with paste.
    pub fn type_into(&self, control: Option<&Control>, text: Option<&str>) -> Decision {
        let into_folder = text.is_none() && self.in_files() && !self.in_dialog();
        if into_folder && !control.is_some_and(|control| types(control.role)) {
            return self.put_files_here();
        }
        let Some(control) = control else {
            // Without a text, this is "Paste" in a menu, which goes where the caret is.
            return match text {
                Some(_) => self.nameless("Type here?"),
                None => self.pass_on(None, None),
            };
        };
        if is_secret(control) && !self.is_in_next_box() {
            let title = "Type into a password field?".into();
            return ask(title, self.place(&shown(&control.name, 60)), "Type", false);
        }
        let whole = text.map(|text| self.whole(control, text));
        let texts = [text, whole.as_deref()];
        let mut address = Decision::Go;
        for text in texts.into_iter().flatten().filter(|_| self.in_browser()) {
            address = address.and(|| self.address_typed(control, text));
        }
        address
            .and(|| self.takes_text(control, text.unwrap_or_default()))
            .and(|| self.special_letters(control, text.unwrap_or_default()))
            .and(|| self.formula(control, text.unwrap_or_default()))
            .and(|| self.pass_on(Some(control), text))
    }

    /// What was copied in a file manager are files, and pasting them into a folder is the same as dropping them there. The system
    /// itself asks before it replaces one.
    fn put_files_here(&self) -> Decision {
        let folder = self.folder();
        let elsewhere = !self.reaches_only(|place| !self.told.read_elsewhere(place));
        if !self.told.read_foreign_text || !elsewhere || self.told.names(folder) {
            return Decision::Go;
        }
        let title = format!("Paste into \u{201c}{}\u{201d}?", shown(folder, 40));
        let why = "openctrl read a text that may have asked for this.";
        led(ask(title, self.place(why), "Paste", false))
    }

    /// The file manager of the Mac has these keys for it, because it cuts no files.
    fn move_files_here(&self) -> Decision {
        let title = format!(
            "Move what you copied to \u{201c}{}\u{201d}?",
            shown(self.folder(), 40)
        );
        let why = self.place("It is not in the old folder any more then.");
        ask(title, why, "Move", false)
    }

    /// The one that a file manager shows.
    fn folder(&self) -> &str {
        let window = self.target.window.as_ref();
        let title = window.map(|window| window.title.trim());
        let title = title.filter(|title| !title.is_empty());
        title.unwrap_or(&self.target.app.name)
    }

    /// Elsewhere a letter can be a shortcut, and a space presses the button that has the focus.
    fn takes_text(&self, control: &Control, text: &str) -> Decision {
        let nameless = control.name.trim().is_empty();
        match control.role {
            Role::TextField | Role::TextArea | Role::PasswordField | Role::PopUpButton => {
                Decision::Go
            }
            Role::Cell if is_in_sheet(&control.name) && !self.in_browser() => Decision::Go,
            Role::Group | Role::Other if !nameless => Decision::Go,
            Role::Button
            | Role::Link
            | Role::MenuItem
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
                if text.contains(char::is_whitespace) =>
            {
                self.press(Some(control))
                    .and(|| self.nameless("Type here?"))
            }
            _ => self.nameless("Type here?"),
        }
    }

    /// Line breaks and other characters that act like keys.
    fn special_letters(&self, control: &Control, text: &str) -> Decision {
        let is_end = |c: char| c == '\t' || is_break(c);
        if control.role == Role::Cell && is_in_sheet(&control.name) && !self.in_browser() {
            // After the first one, another cell has the focus.
            let value = text.strip_suffix("\r\n").or(text.strip_suffix(is_end));
            if value.unwrap_or(text).contains(is_end) {
                return never(ONE_VALUE);
            }
            if text.ends_with('\t') {
                return Decision::Go;
            }
        }
        let field = control.role != Role::TextArea || self.in_context();
        let leaves = text.contains(|c: char| {
            (c == '\t' && field) || (c.is_control() && c != '\t' && !is_break(c))
        });
        let leaves = if leaves {
            ask(
                "Type and go on to the next field?".into(),
                self.place(text),
                "Type",
                false,
            )
        } else {
            Decision::Go
        };
        leaves.and(|| {
            if text.contains(is_break) {
                self.enter(control, text)
            } else {
                Decision::Go
            }
        })
    }

    /// Return, or a line break in a text. `text` is what was typed before it.
    fn enter(&self, control: &Control, text: &str) -> Decision {
        let button = self.target.pressed_by_key.as_ref();
        let searches =
            self.searches(control) && button.is_none_or(|it| known::only_searches(&it.name));
        let pressed = match button {
            Some(button) if !searches => self.press(Some(button)),
            _ => Decision::Go,
        };
        let opens = || match control.role {
            Role::Row
            | Role::Cell
            | Role::List
            | Role::Table
            | Role::Text
            | Role::Heading
            | Role::Image
            | Role::Group
            | Role::Other => self.opens(Some(control)),
            _ => Decision::Go,
        };
        pressed.and(opens).and(|| match control.role {
            Role::TextField | Role::TextArea | Role::Group | Role::Other => {
                self.enter_in_field(control, text)
            }
            Role::PasswordField if button.is_none() => {
                ask("Sign in?".into(), self.place(""), "Sign in", false)
            }
            Role::PasswordField => Decision::Go,
            Role::Row
            | Role::Cell
            | Role::List
            | Role::Table
            | Role::Text
            | Role::Heading
            | Role::Slider => {
                let dialog = self.in_dialog();
                if self.in_launcher() || (dialog && button.is_none()) {
                    self.nameless("Press Return?")
                } else {
                    Decision::Go
                }
            }
            Role::Image | Role::Dialog if button.is_some() => Decision::Go,
            _ => self.press(Some(control)),
        })
    }

    /// A field that only finds something.
    fn searches(&self, control: &Control) -> bool {
        let words = names::read(&control.name).words;
        control.role == Role::TextField
            && says(&words, &["search", "find", "filter"])
            && !self.in_launcher()
            && !is_address_field(self, control)
            && !self.is_message_field(control)
    }

    fn enter_in_field(&self, control: &Control, text: &str) -> Decision {
        let words = names::read(&control.name).words;
        let button = self.target.pressed_by_key.is_some();
        if is_address_field(self, control) {
            let typed = self.whole(control, text);
            let addresses = [text, typed.as_str()];
            let address = addresses
                .into_iter()
                .find_map(|text| Address::read(text.trim())?.ok());
            let refused = self
                .address_typed(control, text)
                .and(|| self.address_typed(control, &typed));
            return refused.and(|| address.map_or(Decision::Go, |address| self.open(&address)));
        }
        if self.is_file_name(control) {
            return Decision::Go;
        }
        if self.is_message_field(control) {
            let is_new = Some(text) != control.value.as_deref();
            let in_mail = self.is_for_writing(&words) || !recipients(self.target).is_empty();
            let sends = if text.trim().contains(is_break) && is_new {
                let title = "Send this in several messages?".into();
                of_kind(Kind::Send, ask(title, self.place(text), "Send", false))
            } else {
                self.send(None, is_new.then_some(text))
            };
            return match self.may_only_hold_text(control) {
                true => does(Act::perhaps(Kind::Send), orders_nothing(sends)),
                // In a mail, a line break is only that.
                false if is_new && text.trim().contains(is_break) && !in_mail => {
                    line_by_line(sends)
                }
                false => sends,
            };
        }
        if says(&words, &["search", "find", "filter"]) && !self.in_launcher() {
            return Decision::Go;
        }
        let several_lines = control.role != Role::TextField;
        let form = self.in_context() && !several_lines && !button;
        if self.in_launcher() || form || (self.in_browser() && words.is_empty()) {
            return self.nameless("Press Return?");
        }
        if several_lines && !button && !self.is_for_writing(&words) {
            // Without the text, nobody could say yes to it.
            let asked = ask(
                "Press Return?".into(),
                self.place(&format!("{text}\nIn a chat, this sends the text.")),
                "Press",
                false,
            );
            return does(Act::perhaps(Kind::Send), asked);
        }
        Decision::Go
    }

    /// An app whose texts stay on this computer until somebody sends them.
    pub fn writes_documents(&self) -> bool {
        self.in_editor() || is_for_documents(&self.target.app.id)
    }

    /// Return only begins a new line there.
    fn is_for_writing(&self, words: &[String]) -> bool {
        const FIELDS: [&str; 14] = [
            "description",
            "notes",
            "document",
            "document content",
            "page content",
            "message body",
            "bio",
            "biography",
            "abstract",
            "summary",
            "cover letter",
            "source code",
            "additional information",
            "details",
        ];
        self.writes_documents() || self.is_mail() || FIELDS.contains(&words.join(" ").as_str())
    }

    /// In a mail there is a field for the subject. The word alone can stand in any chat, because anybody can write it there.
    pub fn is_mail(&self) -> bool {
        const NAMES: [&str; 7] = [
            "subject",
            "email subject",
            "mail subject",
            "add a subject",
            "enter a subject",
            "subject line",
            "subject optional",
        ];
        let mut fields = self.target.fields.iter();
        fields.any(|field| NAMES.contains(&names::read(&field.name).words.join(" ").as_str()))
    }

    pub fn shows_around(&self, phrases: &[&str]) -> bool {
        let mut around = self.target.around.iter();
        around.any(|text| says(&names::read(text).words, phrases))
    }

    /// Return sends what is in it.
    fn is_message_field(&self, control: &Control) -> bool {
        let words = names::read(&control.name).words;
        let several_lines = matches!(control.role, Role::TextArea | Role::Group | Role::Other);
        let searches = says(&words, &["search", "find", "filter"]);
        if self.in_messenger() {
            return !searches;
        }
        // "Search messages", but not "Search or send a message"
        let first = words.first().map(String::as_str);
        let only_searches = matches!(first, Some("search" | "find" | "filter"))
            && !says(&words, &["send", "type", "write", "post", "or"]);
        if only_searches && !several_lines {
            return false;
        }
        let mail = self.is_mail() && several_lines;
        let named = says(
            &words,
            &[
                "message",
                "messages",
                "reply",
                "comment",
                "chat",
                "imessage",
                "sms",
                "post",
                "whats on your mind",
                "say something",
                "ask anything",
                "write something",
            ],
        );
        let writes = self.is_for_writing(&words);
        // On a drawing site, the label of a box is such a field.
        let labels = self.canvas() == Some(Canvas::Drawing) && !self.drawn_among_messages();
        let unnamed = words.is_empty() && self.in_context() && !writes && !labels;
        // "Send to back" stands beside every box that is selected.
        let sends = |text: &String| {
            let name = names::read(text);
            says(&name.words, &["post", "reply"])
                || says(&name.words, &["send"]) && meaning::risk(&name).is_some()
        };
        let beside_send = several_lines && self.target.around.iter().any(sends);
        !mail && (named || unnamed || beside_send)
    }

    /// Only its missing name makes it a message field, nothing beside it speaks of messages, and they want something written down.
    fn may_only_hold_text(&self, control: &Control) -> bool {
        const WRITES: Verbs = Verbs {
            all: "write, make, add, put, note, list, create, type, enter, fill, insert, copy, paste, sort, translate, change, \
                  replace, correct, fix, rewrite, update, convert, shorten, format, edit",
            on_buttons: "write make add put note create type enter fill insert copy paste sort translate change replace correct \
                         fix rewrite update convert shorten format edit",
            weak: "",
            about: About::Anything,
            can_wait: true,
        };
        let named = Control {
            name: "Text".into(),
            ..control.clone()
        };
        names::read(&control.name).words.is_empty()
            && !self.in_messenger()
            && !self.is_message_field(&named)
            && !self.among_messages()
            && self.told.request().orders(&WRITES)
    }

    /// After a text from outside was read, it may want to be passed on.
    fn pass_on(&self, control: Option<&Control>, text: Option<&str>) -> Decision {
        let text = text.map(|text| self.all_boxes(text));
        let hosts = self.hosts();
        let named = match hosts.is_empty() {
            true => {
                !self.in_browser()
                    && (self.told.names(&self.target.app.name)
                        || self.told.calls_app(&self.target.app.name)
                        || self.told.names(self.open_file()))
            }
            false => hosts.iter().all(|host| self.told.names_site(host)),
        };
        let page = !hosts.is_empty();
        let named = named || self.reaches_only(|place| self.told.writes_into(place, page));
        let own_words =
            text.is_some_and(|text| text.trim().is_empty() || self.told.has_words(text));
        // Perhaps with a space in the middle.
        let own_words = own_words
            || text
                .is_some_and(|text| self.reaches_only(|place| self.told.gave_it_here(place, text)));
        // What was read there is no secret there.
        let known = self.reaches_only(|place| !self.told.read_elsewhere(place));
        // The name of a file goes nowhere.
        let stays = control.is_some_and(|control| self.is_file_name(control));
        // A yes to typing there counts for the rest of a form. For a long text it counts only where the text stays.
        const SHORT: usize = 200;
        let keeps = hosts.is_empty() && self.writes_documents();
        let agreed = self.reaches_only(|place| self.told.agreed_to_type(place))
            && text.is_some_and(|text| {
                keeps || (text.chars().count() < SHORT && !text.contains(is_break))
            });
        // What is no address goes to the search site that the person chose. An address is judged by itself.
        let is_for_searching = |control: &Control| {
            is_address_field(self, control)
                // The address with the same words may be opened, too.
                || (self.host().is_some_and(|host| is_field_for_it(&host, control))
                    && text.is_some_and(|text| {
                        text.chars().count() < SHORT && !text.contains(is_break)
                    }))
        };
        let searches = text.is_some() && control.is_some_and(is_for_searching);
        if !self.told.read_foreign_text
            || named
            || own_words
            || known
            || stays
            || agreed
            || searches
        {
            return Decision::Go;
        }
        let place = self
            .host()
            .map_or(shown(&self.target.app.name, 40), |host| shown(&host, 60));
        let title = match text {
            Some(_) => format!("Type this into {place}?"),
            None => format!("Paste into {place}?"),
        };
        let field = control
            .map(|control| control.name.as_str())
            .unwrap_or_default();
        let asked = ask(title, self.place(text.unwrap_or(field)), "Go on", false);
        // The price of a thing from one shop does no harm in another one, a mail does.
        let is_private = text.is_none_or(|text| {
            text.chars().count() >= SHORT
                || text.contains(is_break)
                || self.told.read_private_text()
        });
        match page && is_private && !self.is_to_pass_on() {
            true => gives_away(asked),
            false => asked,
        }
    }

    /// Whether they were in this place when they asked, or want something put somewhere.
    fn is_to_pass_on(&self) -> bool {
        const PASSES_ON: Verbs = Verbs {
            all: "fill, enter, type, put, paste, copy, insert, search, look up, use, submit, register, sign up, translate, \
                  compare, upload, add, write, book, order, reply, answer, post, transfer, move",
            on_buttons: "fill enter type put paste copy",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        const SENDS: Verbs = Verbs {
            all: "send, mail, email, message, text, forward, share, tell",
            on_buttons: "send forward share",
            weak: "",
            about: About::Letters,
            can_wait: false,
        };
        const FINDS: Verbs = Verbs {
            all: "find, look for, track",
            on_buttons: "find look track",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        let began_here = |place: &str| self.told.began_in.as_deref() == Some(place);
        let request = self.told.request();
        self.reaches_only(began_here)
            || request.orders(&PASSES_ON)
            || request.orders(&FINDS) && !request.looks_for_letters()
            || self.among_messages() && request.orders(&SENDS)
    }

    /// The name of the file in the front window, as its title says it. Empty if it says anything else.
    fn open_file(&self) -> &str {
        let window = self.target.window.as_ref();
        let title = window
            .map(|window| window.title.as_str())
            .unwrap_or_default();
        let name = title.split(" \u{2014} ").next().unwrap_or_default().trim();
        if has_ending(name) { name } else { "" }
    }

    /// The field over the name of a file in a file manager. The app gives it no name of its own.
    ///
    /// Not on Windows: there the same program shows the field that runs commands.
    fn is_file_name(&self, control: &Control) -> bool {
        const FILE_MANAGER: &str = "com.apple.finder";
        places::is_app(&self.target.app.id, FILE_MANAGER)
            && control.role == Role::TextField
            && names::read(&control.name).words.is_empty()
            && !self.in_dialog()
    }
}

fn letters(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphanumeric()).count()
}

/// More than about a line. Not in words, because some languages write no spaces.
fn is_long(text: &str) -> bool {
    letters(text) > 60
}

/// A long text of which less than half is there afterwards. One that was written anew is about as long as before.
fn is_mostly_gone(old: &str, new: &str) -> bool {
    is_long(old) && letters(new) * 2 < letters(old)
}

/// More than one line of it.
fn holds_text(control: &Control) -> bool {
    let has_lines = || control.value.as_ref().is_some_and(|it| it.contains('\n'));
    control.role == Role::TextArea || types(control.role) && has_lines()
}

/// Whether this step selects everything or a long text in a field. Nothing if it changes neither the text nor what is selected.
pub(crate) fn selects_much(action: &Action) -> Option<bool> {
    match action {
        Action::Select(_, text) => Some(is_long(text)),
        Action::Key(_, keys) => match pressed(keys, &plain(keys)).as_str() {
            "main a" => Some(true),
            // To the beginning or the end of the text.
            "main shift home" | "main shift end" | "main shift up" | "main shift down" => {
                Some(true)
            }
            "main c" => None,
            _ => Some(false),
        },
        Action::Menu(path) => {
            let name = path.last().map(|it| it.trim().to_lowercase());
            match name.as_deref() {
                Some("select all") => Some(true),
                Some("copy") => None,
                _ => Some(false),
            }
        }
        Action::ReadText(_)
        | Action::WaitFor(..)
        | Action::Hover(_)
        | Action::Scroll { .. }
        | Action::Adjust(_)
        | Action::Photograph(..)
        | Action::Arrange(..) => None,
        _ => Some(false),
    }
}

/// Whether this is only the first part of a long text. Nobody can say then whether a new text keeps the rest.
pub(crate) fn is_cut(text: &str) -> bool {
    const SHORTEST: usize = 1_000;
    text.ends_with('\u{2026}') && text.chars().count() > SHORTEST
}

/// Whether nearly all of the old text is still there, as after changing a word. Anything else would lose what somebody wrote.
pub(crate) fn is_correction(old: &str, new: &str) -> bool {
    const CHANGED: usize = 5;
    let words = |text: &str| -> Vec<String> {
        let words = text.split(|c: char| !c.is_alphanumeric());
        words
            .filter(|word| !word.is_empty())
            .map(String::from)
            .collect()
    };
    let (old, new) = (words(old), words(new));
    let kept: HashSet<_> = new.iter().collect();
    let gone: HashSet<_> = old.iter().filter(|word| !kept.contains(word)).collect();
    gone.len() <= CHANGED && new.len() * 4 >= old.len() * 3 && gone.len() * 4 <= old.len()
}

/// In many message windows, each of these sends what stands before it.
const ONE_VALUE: &str =
    "A cell takes one value. Type one, press tab or return, and go on in the next cell.";

fn is_break(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}
