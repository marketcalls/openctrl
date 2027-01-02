//! What a button, a link, a menu item or a drop would set off.

use super::Sensitive;
use super::bins;
use super::decision::{
    Decision, ask, counts_as, is_no_message, led, never, of_kind, orders_nothing,
};
use super::draw::is_a_shape;
use super::foreign;
use super::judge::{Judge, says};
use super::known::{self, Sign};
use super::meaning::{self, Kind, Meaning, Risk};
use super::names::{self, Name, shown};
use super::opening::types;
use super::ordered::{About, Verbs, is_in};
use super::places;
use super::question::has_ending;
use super::unasked::{is_same_person, recipients, words_of};
use crate::action::Action;
use crate::screen::{Control, FILE_MANAGERS, Role};

/// Whether whatever is dropped there is sent somewhere.
pub(super) fn takes_files(words: &[String]) -> bool {
    says(
        words,
        &["upload", "attach", "attachments", "files here", "drop"],
    )
}

impl Judge<'_> {
    pub fn press(&self, control: Option<&Control>) -> Decision {
        let Some(control) = control else {
            return self.nameless("Click here?");
        };
        let opened = self.opened_by(control);
        match self.is_a_file(control) {
            // It can be called anything, and a click selects it.
            true => opened,
            false => opened.and(|| self.pressed(control).and_beside(|| self.beside(control))),
        }
    }

    fn pressed(&self, control: &Control) -> Decision {
        let name = names::read(&control.name);
        let meaning = meaning::of(&name);
        let words = name.words.len();
        let has_row = control
            .row
            .as_ref()
            .is_some_and(|row| !row.trim().is_empty());
        if self.in_launcher() && !types(control.role) {
            return self.unknown(control);
        }
        if is_a_shape(control) && self.labels_a_box(&control.name) {
            return Decision::Go;
        }
        if self.only_sets_up_a_script(control, &name) {
            return Decision::Go;
        }
        if let Some(decision) = self.connects(control, &name) {
            return decision;
        }
        if let Some(decision) = self.does_what_it_says(control, &name) {
            return decision;
        }
        let chooses = matches!(
            control.role,
            Role::RadioButton | Role::MenuItem | Role::Switch
        );
        if chooses && meaning::lets_everybody_see(&name) {
            return self.does(Kind::Share, Some(control));
        }
        // A page can call anything a tab or a text, and make it buy.
        let costs = match control.role {
            Role::TextField | Role::TextArea | Role::PasswordField | Role::Slider => false,
            Role::Button => meaning::is_price(&control.name),
            _ => self.in_browser() && meaning::is_only_price(&control.name),
        };
        if costs {
            let buys = self.does(Kind::Buy, Some(control));
            return match self.only_chooses(control) {
                true => orders_nothing(buys),
                false => buys,
            };
        }
        if self.sends_what_is_written(control, &name, meaning) {
            return self.does(Kind::Send, Some(control));
        }
        // "Save" and "OK" do not say that somebody gets it, so the question does.
        if self.answers_somebody(control, &name) {
            return self.saves_a_message();
        }
        match control.role {
            Role::TextField | Role::TextArea | Role::PasswordField => return Decision::Go,
            Role::Button | Role::Link | Role::Image | Role::Text | Role::Group | Role::Other => {
                if let Some(sign) = known::sign(&control.name) {
                    return self.press_sign(control, sign);
                }
            }
            _ => {}
        }
        match control.role {
            Role::Slider => return self.setting(control),
            Role::Tab | Role::PopUpButton => return self.unless_warned(control, &name, meaning),
            Role::Row | Role::Cell | Role::Text | Role::Heading | Role::List | Role::Table => {
                return match (words, name.disguised) {
                    (0, _) if !has_row => self.nameless("Click here?"),
                    (_, true) => self.unknown(control),
                    _ => self.unless_warned(control, &name, meaning),
                };
            }
            _ => {}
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

    /// To a network or a pair of headphones. Everywhere else it can be a person who hears of it.
    fn connects(&self, control: &Control, name: &Name) -> Option<Decision> {
        const CONNECTS: Verbs = Verbs {
            all: "connect, join, use, pair, link, hook up, switch, get on",
            on_buttons: "connect join pair",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        if !self.in_settings() || control.role != Role::Button || name.words != ["connect"] {
            return None;
        }
        Some(match self.told.request().orders(&CONNECTS) {
            true => Decision::Go,
            false => self.setting(control),
        })
    }

    /// "Delete", "Send" and every other name that says what happens.
    fn does_what_it_says(&self, control: &Control, name: &Name) -> Option<Decision> {
        let calculates = places::is_calculator(&self.target.app.id);
        let risk = meaning::risk(name).filter(|risk| self.counts(risk, control, name));
        let risk = risk.filter(|risk| !(calculates && risk.kind == Kind::Delete))?;
        if risk.kind == Kind::Allow && self.sends_in_spite_of_that(control, name) {
            return Some(is_no_message(self.does(Kind::Send, Some(control))));
        }
        let does = self.does(risk.kind, Some(control));
        let takes_out = risk.kind == Kind::Delete && self.takes_somebody_out(control, name);
        Some(match takes_out || self.only_opens(control, name, &risk) {
            // From To, Cc or Bcc, where nobody has got anything yet.
            true if takes_out && recipients(self.target).is_empty() => {
                counts_as(Sensitive::ChangesAccess, orders_nothing(does))
            }
            true => orders_nothing(does),
            false => does,
        })
    }

    /// "Send Anyway", because a mail has no subject or no attachment. That it is not secure is another matter. The mail itself
    /// counted already when "Send" was pressed.
    fn sends_in_spite_of_that(&self, control: &Control, name: &Name) -> bool {
        const MISSING: &str = "subject attachment attachments attached attach empty";
        const WARNS: &str = "secure insecure unsecured risk risks risky sensitive confidential private outside external";
        let words = |text: &&str| names::read(text).words;
        let around: Vec<_> = self.texts_around(control).iter().flat_map(words).collect();
        let has = |list: &str| around.iter().any(|word| is_in(list, word));
        let is_name = matches!(&name.words[..], [first, .., last]
            if is_in("send post submit reply", first) && last == "anyway" && name.words.len() < 4);
        is_name && has(MISSING) && !has(WARNS)
    }

    /// "Remove Ravi Kumar" beside To, Cc or Bcc, where nobody has got anything yet, and for "take Ravi out of the group".
    fn takes_somebody_out(&self, control: &Control, name: &Name) -> bool {
        const LITTLE: &str = "from the this group chat conversation channel call meeting cc bcc to recipient recipients \
                              participant participants member members person";
        let Some((first, rest)) = name.words.split_first() else {
            return false;
        };
        let row = control.row.as_deref().unwrap_or_default();
        let mut who: Vec<_> = rest
            .iter()
            .filter(|word| !is_in(LITTLE, word))
            .cloned()
            .collect();
        if who.is_empty() {
            who = names::read(row).words;
        }
        let is_one_of = |people: Vec<Vec<&str>>| people.iter().any(|it| is_same_person(it, &who));
        let all = recipients(self.target).into_iter().map(words_of);
        let recipients: Vec<_> = all.collect();
        let is_there = || {
            recipients
                .iter()
                .any(|it| who.iter().all(|word| it.contains(word)))
        };
        let request = self.told.request();
        let taken_out = request.who_is_taken_out();
        first == "remove"
            && match who.is_empty() {
                // It was opened on that person: "Remove from group".
                true => !rest.is_empty() && !taken_out.is_empty(),
                false => {
                    is_there() || is_one_of(taken_out) || {
                        (self.is_mail() || !recipients.is_empty())
                            && is_one_of(request.who_is_left_out())
                    }
                }
            }
    }

    /// "+", "\u{d7}" and "\u{203a}" are in no language.
    fn press_sign(&self, control: &Control, sign: Sign) -> Decision {
        let around = self.texts_around(control);
        let texts = || around.iter().copied();
        let row = control.row.as_deref().unwrap_or_default().trim();
        let warns = meaning::hint(texts()).is_some_and(|hint| hint.warns)
            || (self.asks_something() && (meaning::decides(texts()) || !self.in_english()));
        let does_more = match sign {
            // Beside a number it counts, and beside a person it follows them.
            Sign::Counts => !row.is_empty() && !row.contains(|c: char| c.is_ascii_digit()),
            // In a list it takes something out.
            Sign::Closes => !row.is_empty(),
            Sign::Points => self.is_written() || (self.in_context() && !self.target.complete),
        };
        match sign {
            _ if warns || does_more => self.if_warned(around, self.unknown(control)),
            Sign::Closes => self.close(),
            _ => self.setting(control),
        }
    }

    /// "Reply" and "Create issue" open a form, or send the one that is filled in.
    fn sends_what_is_written(&self, control: &Control, name: &Name, meaning: Meaning) -> bool {
        let turns_pages = name.words == ["forward"] && self.shows_around(&["back"]);
        let may_send = meaning == Meaning::Replies || meaning::may_send(name);
        self.is_pressed(control) && may_send && !turns_pages && self.is_written()
    }

    fn is_pressed(&self, control: &Control) -> bool {
        match control.role {
            Role::Button
            | Role::Link
            | Role::MenuItem
            | Role::Image
            | Role::Group
            | Role::Other => true,
            Role::Text | Role::Cell => self.in_browser(),
            _ => false,
        }
    }

    /// Below a comment or a message, "Save" and "Done" send it to everybody who follows this.
    fn answers_somebody(&self, control: &Control, name: &Name) -> bool {
        const ENDS: &str = "save add update done ok okay create enter";
        const BESIDE: &str = "changes it now and close";
        const FIELDS: [&str; 7] = [
            "comment", "comments", "reply", "replies", "answer", "message", "messages",
        ];
        let is_in = |list: &str, word: &String| list.split(' ').any(|it| it == word);
        let ends = name.words.iter().any(|word| is_in(ENDS, word));
        let all = name
            .words
            .iter()
            .all(|word| is_in(ENDS, word) || is_in(BESIDE, word));
        self.is_pressed(control) && ends && all && self.is_written_into(&FIELDS)
    }

    /// Something that usually only opens or shows. In a window that warns, it may be the button for yes.
    fn unless_warned(&self, control: &Control, name: &Name, meaning: Meaning) -> Decision {
        if meaning == Meaning::NotEnglish && self.in_browser() {
            return self.not_english(&control.name);
        }
        let leaves = matches!(meaning, Meaning::Refuses | Meaning::Closes);
        if !self.asks_something() || leaves || meaning::only_shows(name) {
            return Decision::Go;
        }
        let hint = meaning::hint(self.texts_around(control).into_iter());
        let hint = hint.filter(|hint| hint.warns);
        hint.map_or(Decision::Go, |hint| self.does_as_the_dialog_says(hint))
    }

    /// A dialog, or a form that says it is one. Elsewhere the texts around may belong to something else.
    pub fn asks_something(&self) -> bool {
        self.in_dialog() || self.target.certain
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
        let first = name.words.first().map(String::as_str).unwrap_or_default();
        let agrees = matches!(meaning, Meaning::Agrees | Meaning::Goes);
        let saves = first == "save" || (agrees && meaning::asks_whether_to_save(texts()));
        let hint = || match saves {
            true => meaning::hint_for_saving(texts()),
            false => meaning::hint(texts()),
        };
        let by_hint = |hint: meaning::Hint| self.does_as_the_dialog_says(hint);
        let decides = self.asks_something() && meaning::decides(texts());
        let pays = self.asks_something() && meaning::names_a_total(texts());
        let unknown = || match pays {
            true => of_kind(Kind::Pay, self.unknown(control)),
            false => self.unknown(control),
        };
        let opens = matches!(control.role, Role::Link | Role::MenuItem);
        match meaning {
            Meaning::Nameless if known::shows_nothing(&control.name) => {
                self.nameless("Press a button without a name?")
            }
            Meaning::Nameless => self.unknown(control),
            Meaning::NotEnglish => self.not_english(&control.name),
            Meaning::Replies
                if self.in_browser() && !around.is_empty() && !meaning::offers_answers(texts()) =>
            {
                let sends = self.does(Kind::Send, Some(control));
                match self.has_nothing_to_send() {
                    true => is_no_message(sends),
                    false => sends,
                }
            }
            Meaning::Agrees => hint().map_or_else(|| self.unknown(control), by_hint),
            Meaning::Goes if self.is_in_other_letters() => self.unknown(control),
            Meaning::Goes if silent && (dialog || first.starts_with("ok")) => self.unknown(control),
            // They end what was chosen in this window. A button beside them says only what it does itself.
            Meaning::Goes if name.words == ["apply"] || (name.words == ["done"] && !pays) => {
                let heading = || meaning::hint(self.heading(control).into_iter());
                let heading =
                    || heading().filter(|it| !self.only_closes_the_list(control, name, it));
                match hint().filter(|hint| hint.warns).or_else(heading) {
                    Some(hint) => by_hint(hint),
                    None if decides => self.unknown(control),
                    None => Decision::Go,
                }
            }
            Meaning::Goes => match hint() {
                Some(hint) => by_hint(hint),
                None if decides || pays => unknown(),
                None => Decision::Go,
            },
            Meaning::Works if first == "paste" => self.type_into(None, None),
            Meaning::Works => match hint().filter(|hint| hint.warns) {
                Some(hint) => by_hint(hint),
                None if decides && first != "save" => self.unknown(control),
                None if pays && first == "use" => unknown(),
                None => self.setting(control),
            },
            // "Exit Family?" can be about a chat group, and only its members can bring the person back.
            Meaning::Closes
                if self.asks_something() && meaning::repeats_the_question(first, texts()) =>
            {
                self.close().and(|| self.unknown(control))
            }
            Meaning::Closes => self.close(),
            Meaning::Refuses => self.refuses(control, first, &around),
            Meaning::Unknown if self.only_refuses_cookies(control, name) => Decision::Go,
            Meaning::Unknown => match hint().filter(|hint| hint.warns) {
                Some(hint) if self.asks_something() || !opens => by_hint(hint),
                _ if !decides && self.is_only_chosen(control, &around) => Decision::Go,
                _ if decides || (self.asks_something() && !opens) => self.unknown(control),
                _ => self.setting(control),
            },
            Meaning::Harmless if decides && !meaning::only_shows(name) => match hint() {
                Some(hint) if hint.warns => by_hint(hint),
                _ => self.unknown(control),
            },
            Meaning::Harmless
                if first == "keep"
                    && meaning::warns_about_a_file(texts().chain([control.name.as_str()])) =>
            {
                self.does(Kind::Allow, Some(control))
            }
            // "Keep Premium for $10 a month?"
            Meaning::Harmless if first == "keep" => {
                let hint = hint().filter(|hint| matches!(hint.kind, Kind::Pay | Kind::Buy));
                hint.map_or(Decision::Go, by_hint)
            }
            _ => Decision::Go,
        }
    }

    /// "No" and "Cancel" leave everything as it is, except where the dialog asks the other way around.
    fn refuses(&self, control: &Control, first: &str, around: &[&str]) -> Decision {
        let texts = || around.iter().copied();
        match first {
            "no" if meaning::asks_to_keep_paying(texts()) => self.does(Kind::Cancel, None),
            "no" if meaning::asks_to_save(texts()) => self.does(Kind::Discard, None),
            "cancel" if meaning::asks_to_cancel(texts()) => self.does(Kind::Cancel, None),
            _ if self.asks_something() && meaning::repeats_the_question(first, texts()) => {
                self.unknown(control)
            }
            _ => Decision::Go,
        }
    }

    /// "Done" in "Share “Budget”", while nobody new is written into a field. Every choice there counted at once.
    fn only_closes_the_list(&self, control: &Control, name: &Name, hint: &meaning::Hint) -> bool {
        hint.kind == Kind::Share
            && name.words == ["done"]
            && self.target.complete
            && !self.is_written()
            && !self.speaks_of(control, &["notify", "notified", "pending", "unsaved"])
    }

    /// A day, a time or a size, or whatever the person called by its name. It orders nothing yet.
    fn is_only_chosen(&self, control: &Control, around: &[&str]) -> bool {
        const TOO_COMMON: &str = "a an the to in on of it this that and or i my me for is at with by from be do so as we you";
        let name = control.name.as_str();
        let words = names::read(name).words;
        let is_common = |word: &String| TOO_COMMON.split(' ').any(|it| it == word);
        known::is_date(name, around.iter().copied())
            || known::is_time(name)
            || known::is_choice_of_a_thing(name)
            || (!words.iter().all(is_common)
                && self.told.names(name)
                && !self.told.reaches_somebody()
                && meaning::hint(around.iter().copied()).is_none())
    }

    /// What stands above all other texts if it is an order: "Delete account".
    fn heading(&self, control: &Control) -> Option<&str> {
        let first = self.target.around.first().map(String::as_str);
        let window = self.target.window.as_ref();
        let title = window.filter(|window| window.dialog);
        let title = title.map(|window| window.title.as_str());
        let is_order = |text: &&str| {
            let risk = meaning::risk(&names::read(text));
            *text != control.name && risk.is_some_and(|risk| risk.leads)
        };
        first.into_iter().chain(title).find(is_order)
    }

    pub fn menu(&self, path: &[String]) -> Decision {
        let focus = self.target.control.as_ref();
        self.opened_by_menu(path, focus).and(|| self.chosen(path))
    }

    fn chosen(&self, path: &[String]) -> Decision {
        let names: Vec<_> = path.iter().map(|name| names::read(name)).collect();
        let Some((last, name)) = names.last().zip(path.last()) else {
            return self.nameless("Choose a menu item without a name?");
        };
        // "Format" and "Share" in the menu bar only open. So does the "Share" on the way to "Export".
        let below = names.len().min(2) - 1;
        let keeps = last.words.first().is_some_and(|first| {
            matches!(first.as_str(), "export" | "download" | "save") || last.words == ["file"]
        });
        // In "Arrange", "Order" is the menu for what lies in front.
        let layers = ["front", "back", "forward", "backward", "backwards"];
        let sorts = names[0].words == ["arrange"] || says(&last.words, &layers);
        let leads_on = |name: &Name| {
            keeps && name.words == ["share"]
                || sorts && name.words == ["order"] && !std::ptr::eq(name, last)
        };
        let on_the_way = names[below..].iter().zip(&path[below..]);
        let risky = on_the_way
            .filter(|(name, _)| !leads_on(name))
            .find_map(|(name, text)| Some((meaning::risk(name)?, text)));
        let risky = risky.map(|(risk, text)| (risk.kind, text.clone()));
        let bin = || moves_into_the_bin(path).then(|| (Kind::Delete, "Move to trash".into()));
        if let Some((kind, name)) = risky.or_else(bin) {
            let item = Control {
                name,
                ..Control::default()
            };
            return self.does(kind, Some(&item));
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
        if takes_files(&name.words) {
            let title = format!("Upload \u{201c}{from}\u{201d}?");
            return of_kind(Kind::Upload, ask(title, self.place(""), "Upload", true));
        }
        if self.is_moved_in_a_drawing(onto) {
            return Decision::Go;
        }
        let bin = bins::is_bin(&onto.name).then_some(Kind::Delete);
        if let Some(kind) = bin.or_else(|| Some(meaning::risk(&name)?.kind)) {
            let there = match bin {
                Some(_) => bins::in_english(&onto.name),
                None => shown(&onto.name, 20),
            };
            let named = Control {
                name: format!("Move \u{201c}{from}\u{201d} to {there}"),
                ..onto.clone()
            };
            return self.does(kind, Some(&named));
        }
        let installed = self.installs(onto);
        if !matches!(installed, Decision::Go) {
            return installed;
        }
        if self.lands_in_a_chat(onto) {
            let title = format!("Send \u{201c}{from}\u{201d} in this chat?");
            return counts_as(Sensitive::Sends, ask(title, self.place(""), "Send", true));
        }
        let started = self.dropped_on(onto);
        if !matches!(started, Decision::Go) {
            return started;
        }
        if self.is_moved_where_they_clicked(onto) || self.is_moved_in_a_game(onto) {
            return Decision::Go;
        }
        // What was read there may have asked for it as well, but there it stays among the same things.
        let elsewhere = !self.reaches_only(|place| !self.told.read_elsewhere(place));
        let led = self.told.read_foreign_text && elsewhere && !self.told.names(&onto.name);
        let goes_out = self.in_browser() || self.in_messenger() || led;
        // From one list into another, such as on a board.
        let sorts = !self.told.read_foreign_text
            && !self.in_messenger()
            && self
                .target
                .control
                .as_ref()
                .is_some_and(|from| in_a_list(from.role))
            && in_a_list(onto.role);
        match onto.role {
            Role::Slider => Decision::Go,
            Role::PasswordField => self.type_into(Some(onto), None),
            _ if name.words.is_empty() => self.nameless("Drop it here?"),
            _ if !self.in_english() || name.foreign || name.disguised => {
                self.not_english(&onto.name)
            }
            Role::TextField | Role::TextArea => self.type_into(Some(onto), None),
            _ if goes_out && !sorts => {
                let title = format!(
                    "Move \u{201c}{from}\u{201d} to \u{201c}{}\u{201d}?",
                    shown(&onto.name, 30)
                );
                super::decision::led(ask(title, self.place(""), "Move", false))
            }
            Role::Group | Role::Image | Role::Tab => Decision::Go,
            role if in_a_list(role) => Decision::Go,
            _ => self.unknown(onto),
        }
    }

    /// In a chat app it is sent at once or stands there ready to go. In a mail it is only attached.
    fn lands_in_a_chat(&self, onto: &Control) -> bool {
        let hosts = self.hosts();
        let from = self.target.control.as_ref();
        let is_file = from.is_some_and(|it| has_ending(it.name.trim()));
        let mut names = [&self.target.app.name].into_iter().chain(&hosts);
        let in_mail = self.is_mail()
            || names.any(|it| says(&names::read(it).words, &["mail", "email", "webmail"]));
        let is_chat = self.among_messages() && !in_mail;
        is_file && is_chat && onto.role != Role::Slider
    }

    /// Ending an app that is not asked whether it wants to save something
    pub fn end(&self) -> Decision {
        let app = &self.target.app;
        let name = shown(&app.name, 40);
        if FILE_MANAGERS.contains(&app.id.as_str()) {
            return never(&format!(
                "{name} also shows your desktop, so openctrl does not end it. Say \u{201c}close {name}\u{201d} to close its windows."
            ));
        }
        let asked = ask(
            format!("Force quit {name}?"),
            "It ends at once. What is not saved in it is lost.".into(),
            "Force quit",
            true,
        );
        of_kind(Kind::Power, asked)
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
        // "Budget \u{2014} Edited", but not the title of a page about editing.
        let mut parts = title.split([
            '\u{2014}', '\u{2013}', '-', '(', ')', '[', ']', '\u{b7}', '|',
        ]);
        let said = says(&names::read(title).words, &["unsaved", "not saved"])
            || parts.any(|part| {
                let part = part.trim().to_lowercase();
                part == "edited" || part == "modified"
            });
        let texts = self.target.around.iter().map(String::as_str);
        if marked || said || meaning::hint(texts).is_some_and(|hint| hint.kind == Kind::Discard) {
            let asked = ask(
                "Close without saving?".into(),
                format!(
                    "{}\nThere are changes that are not saved.",
                    shown(title, 80)
                ),
                "Close",
                true,
            );
            of_kind(Kind::Discard, asked)
        } else {
            Decision::Go
        }
    }

    /// Something that changes how an app or an account works, after a text was read that may have asked for it.
    pub fn setting(&self, control: &Control) -> Decision {
        // Following a link changes nothing.
        let there = self.in_settings() || (control.role != Role::Link && self.is_about_settings());
        if there && self.told.read_foreign_text && !self.told.names(&control.name) {
            led(ask(
                format!("Change \u{201c}{}\u{201d}?", shown(&control.name, 40)),
                self.place("openctrl read a text that may have asked for this."),
                "Change",
                false,
            ))
        } else {
            Decision::Go
        }
    }

    /// Whether the window or the page is one for settings or for an account, as far as its title and its address tell.
    pub fn is_about_settings(&self) -> bool {
        let window = self.target.window.as_ref();
        let title = window.map(|window| window.title.as_str());
        let address = window.and_then(|window| window.address.as_ref()?.as_ref().ok());
        // Without what stands behind the path, which can name any other page.
        let address = address.and_then(|address| address.split(['?', '#']).next());
        let settings = [
            "settings",
            "preferences",
            "account",
            "accounts",
            "myaccount",
            "admin",
        ];
        let about =
            |text: Option<&str>| text.is_some_and(|text| says(&names::read(text).words, &settings));
        self.in_settings() || about(title) || about(address)
    }

    /// Whether a risky name means anything on this kind of control.
    fn counts(&self, risk: &Risk, control: &Control, name: &Name) -> bool {
        const TELLING: [&str; 7] = ["how", "where", "why", "what", "when", "who", "which"];
        let words = name.words.len();
        let first = name.words.first().map(String::as_str).unwrap_or_default();
        let telling = TELLING.contains(&first);
        let costly = matches!(risk.kind, Kind::Pay | Kind::Buy | Kind::Send | Kind::Delete);
        // A link that is called like a page opens it.
        let title = matches!(risk.kind, Kind::Buy | Kind::Send)
            && meaning::reads_like_a_title(name, &control.name);
        let noun = ["trash", "bin"]
            .iter()
            .any(|noun| control.name.trim().eq_ignore_ascii_case(noun));
        if self.only_refuses_cookies(control, name)
            || self.only_refuses_a_permission(control, name)
            || self.only_opens_again(control, name)
        {
            return false;
        }
        match control.role {
            Role::TextField | Role::TextArea | Role::PasswordField | Role::Slider => false,
            // The tabs of the browser itself have the titles of pages.
            Role::Tab => {
                let title = [" - ", " | ", " \u{2013} ", " \u{2014} ", " \u{b7} "]
                    .iter()
                    .any(|between| control.name.contains(between))
                    && !meaning::is_price(&control.name);
                self.in_browser() && !title && (risk.whole || (risk.leads && costly))
            }
            Role::PopUpButton => self.in_browser() && costly,
            Role::Text | Role::Heading if self.in_browser() => {
                !telling && !noun && !title && (risk.leads || words < 9)
            }
            Role::Row | Role::Cell | Role::List | Role::Table if self.in_browser() => {
                !telling && !noun && !title && (risk.leads || risk.whole)
            }
            // The rows of a list have any name. A task "Buy milk" buys nothing.
            Role::Row | Role::Cell | Role::Text | Role::Heading | Role::List | Role::Table => {
                let orders = matches!(
                    risk.kind,
                    Kind::Delete | Kind::Uninstall | Kind::SignOut | Kind::Power | Kind::Discard
                );
                let says_it = risk.whole || orders && risk.leads && words < 5;
                !noun && says_it && (!orders || self.is_a_choice(control, name, risk))
            }
            Role::Link => {
                !telling
                    && !title
                    && if costly {
                        risk.leads || words < 6
                    } else {
                        risk.leads && words < 6
                    }
            }
            // Counts only once the form is sent.
            Role::CheckBox | Role::RadioButton => {
                matches!(
                    risk.kind,
                    Kind::Share
                        | Kind::Upload
                        | Kind::Allow
                        | Kind::Delete
                        | Kind::Power
                        | Kind::Run
                )
            }
            _ => true,
        }
    }

    /// The menus and dialogs of some apps are made of rows. Everywhere else a row has the name that somebody gave it, such as the
    /// chat "Clear Water Club" and the song "Delete Forever", and a click opens or plays it.
    fn is_a_choice(&self, control: &Control, name: &Name, risk: &Risk) -> bool {
        const COMMANDS: &str = "restore rename copy move mute unmute pin unpin archive unarchive edit reply forward duplicate select cancel \
                                export download report block info details mark hide paste cut undo";
        // "Delete your account" is a mail, and "Delete Forever" can be a song.
        const IN_A_TITLE: &str = "you your forever";
        const CHATS: &str =
            "conversation conversations chat chats thread threads contact history this the";
        let opens = matches!(self.action, Action::DoubleClick(_));
        let can_be_a_title = name.words.iter().any(|it| is_in(IN_A_TITLE, it));
        let is_command = |text: &&str| {
            let words = names::read(text).words;
            words.len() < 4 && words.first().is_some_and(|it| is_in(COMMANDS, it))
        };
        let around = self.texts_around(control);
        let among_commands = || !self.target.complete || around.iter().any(is_command);
        let is_command = || {
            let about_a_chat = || name.words.iter().skip(1).all(|it| is_in(CHATS, it));
            let on_a_button = meaning::is_on_a_button(name, risk) || about_a_chat();
            name.words.len() == 1 || on_a_button && (!can_be_a_title || among_commands())
        };
        self.asks_something() || !opens && is_command()
    }

    /// Elsewhere, "Decline" tells somebody that they were turned down.
    fn only_refuses_cookies(&self, control: &Control, name: &Name) -> bool {
        let refuses = ["reject", "decline", "refuse", "deny"];
        let words: Vec<_> = name.words.iter().map(String::as_str).collect();
        matches!(words[..], [first] | [first, "all"] if refuses.contains(&first))
            && self.asks_something()
            && meaning::asks_for_cookies(self.texts_around(control).into_iter())
    }

    /// "Block" when a site wants to show notifications. In a chat the same word shuts somebody out.
    fn only_refuses_a_permission(&self, control: &Control, name: &Name) -> bool {
        matches!(&name.words[..], [one] if one == "block" || one == "decline")
            && self.asks_something()
            && meaning::asks_for_a_permission(self.texts_around(control).into_iter())
    }

    fn only_opens_again(&self, control: &Control, name: &Name) -> bool {
        name.words == ["restore"] && meaning::opens_again(self.texts_around(control).into_iter())
    }
}

/// "Move to" and below it the bin. "Go to" only shows what lies there.
fn moves_into_the_bin(path: &[String]) -> bool {
    const SHOWS: &str = "go open view show see mailbox mailboxes favorites favourites window";
    let [.., menu, last] = path else {
        return false;
    };
    let words = names::read(menu).words;
    let shows = words.iter().any(|word| is_in(SHOWS, word)) || foreign::only_shows(menu);
    bins::is_bin(last) && !shows
}

fn in_a_list(role: Role) -> bool {
    matches!(role, Role::List | Role::Table | Role::Row | Role::Cell)
}
