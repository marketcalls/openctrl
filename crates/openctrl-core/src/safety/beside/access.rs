//! Who may see or do something: a role, a key, a password, a program, or somebody who asks to be let in.

use super::super::Sensitive;
use super::super::decision::{Decision, ask, counts_as};
use super::super::judge::Judge;
use super::super::names::{self, shown};
use super::super::ordered::is_in;
use super::{Beside, saves};
use crate::screen::{Control, Role};

/// A dialog with one of these is about what others may do.
const ABOUT_RIGHTS: &[&str] = &[
    "change role",
    "edit role",
    "role for",
    "role of",
    "new role",
    "select role",
    "choose role",
    "assign role",
    "permission",
    "permissions",
    "people with access",
    "who has access",
    "general access",
    "manage access",
    "who can see",
    "who can view",
    "who can edit",
    "who can access",
];
const ROLES: [&str; 31] = [
    "admin",
    "administrator",
    "owner",
    "co owner",
    "coowner",
    "editor",
    "viewer",
    "commenter",
    "member",
    "guest",
    "moderator",
    "maintainer",
    "contributor",
    "developer",
    "manager",
    "collaborator",
    "organizer",
    "organiser",
    "host",
    "can edit",
    "can view",
    "can comment",
    "can manage",
    "full access",
    "no access",
    "read only",
    "read and write",
    "read write",
    "view only",
    "restricted",
    "content manager",
];
/// Whoever reads this has to give the password that counts from now on.
const NEW_PASSWORD: &[&str] = &[
    "new password",
    "repeat password",
    "repeat new password",
    "confirm password",
    "confirm new password",
    "retype password",
];

impl Judge<'_> {
    pub(super) fn lets_somebody_in(&self, control: &Control, words: &[String]) -> Option<Beside> {
        self.gives_a_role(control, words)
            .or_else(|| self.changes_the_password(control, words))
            .or_else(|| self.switches_who_sees(control, words))
            .or_else(|| self.makes_a_key(control, words))
            .or_else(|| self.takes_somebody_as_a_friend(control, words))
            .or_else(|| self.ends_a_connection(control, words))
            .or_else(|| self.lets_a_program_in(control, words))
    }

    /// Asked once: if a button saves it, the choice before it does nothing yet.
    fn gives_a_role(&self, control: &Control, words: &[String]) -> Option<Beside> {
        let chooses = matches!(
            control.role,
            Role::RadioButton | Role::MenuItem | Role::Row | Role::Cell | Role::Button
        ) && ROLES.contains(&words.join(" ").as_str());
        // "Done" only closes a list of people where every choice counts at once.
        let ends = self.is_button(control) && saves(words) && words != ["done"];
        if !(chooses || ends) || !self.asks_something() || !self.speaks_of(control, ABOUT_RIGHTS) {
            return None;
        }
        let around = self.texts_around(control);
        if chooses {
            let is_saved = |text: &&str| {
                let words = names::read(text).words;
                saves(&words) && words != ["done"] || is_in("send invite share", &words.join(" "))
            };
            let title = format!(
                "Change access to \u{201c}{}\u{201d}?",
                shown(&control.name, 40)
            );
            return match around.iter().any(is_saved) {
                true => None,
                false => Beside::new(Sensitive::ChangesAccess, title, "Change"),
            };
        }
        let is_heading = |text: &&&str| {
            let words = names::read(text).words;
            words.len() > 2 && matches!(words[0].as_str(), "change" | "edit" | "assign")
        };
        let title = match around.iter().find(is_heading) {
            Some(heading) => format!("{}?", shown(heading, 60).trim_end_matches('?')),
            None => "Change who has access?".into(),
        };
        Beside::new(Sensitive::ChangesAccess, title, "Change")
    }

    fn changes_the_password(&self, control: &Control, words: &[String]) -> Option<Beside> {
        let is_it =
            self.is_button(control) && saves(words) && self.speaks_of(control, NEW_PASSWORD);
        is_it.then(|| Beside::new(Sensitive::ChangesAccess, "Change the password?", "Change"))?
    }

    /// "Private account" as a switch, and "Change visibility"
    fn switches_who_sees(&self, control: &Control, words: &[String]) -> Option<Beside> {
        const SEEN: &str = "public private";
        const THINGS: &str = "account profile page channel group calendar board playlist album repository project list event";
        let name = shown(&control.name, 40);
        let switches = matches!(control.role, Role::Switch | Role::CheckBox)
            && words.iter().any(|it| is_in(SEEN, it))
            && words.iter().any(|it| is_in(THINGS, it))
            && words.len() < 5;
        let changes = self.is_button(control)
            && words.len() < 5
            && words.first().is_some_and(|it| it == "change")
            && words.iter().any(|it| it == "visibility");
        match () {
            _ if switches => Beside::new(
                Sensitive::ChangesAccess,
                format!("Change \u{201c}{name}\u{201d}?"),
                "Change",
            ),
            _ if changes => Beside::new(Sensitive::ChangesAccess, format!("{name}?"), "Change"),
            _ => None,
        }
    }

    /// "Create new secret key". Whoever has it may do what the account may.
    fn makes_a_key(&self, control: &Control, words: &[String]) -> Option<Beside> {
        const MAKES: &str = "generate regenerate create new add issue roll rotate renew";
        const KEYS: &str =
            "token tokens key keys secret secrets credential credentials password passkey";
        /// "New key frame" and "Add key" in a program for music are something else.
        const WHOSE: &str = "a an the new my api app access secret private public personal ssh gpg deploy deployment signing service \
                             client account application recovery backup webhook developer";
        let (first, rest) = words.split_first()?;
        let (last, between) = rest.split_last()?;
        let alone = !between.iter().any(|it| !is_in("a an the new", it));
        let is_sure = !alone || !is_in("key keys", last) || is_in("generate regenerate", first);
        let is_it = self.is_button(control)
            && is_in(MAKES, first)
            && is_in(KEYS, last)
            && between.iter().all(|it| is_in(WHOSE, it))
            && is_sure;
        is_it.then(|| {
            let title = format!("{}?", shown(&control.name, 40));
            Beside::new(Sensitive::ChangesAccess, title, "Create")
        })?
    }

    /// From then on they see what friends see.
    fn takes_somebody_as_a_friend(&self, control: &Control, words: &[String]) -> Option<Beside> {
        const TAKES: [&str; 5] = ["confirm", "accept", "approve", "allow", "add"];
        const ASKS: &[&str] = &[
            "mutual friend",
            "mutual friends",
            "friend request",
            "friend requests",
            "follow request",
            "follow requests",
            "wants to follow you",
            "wants to connect",
            "wants to join",
            "connection request",
            "mutual connections",
        ];
        let row = control.row.as_deref().unwrap_or_default();
        let speaks = super::says(&names::read(row).words, ASKS) || self.speaks_of(control, ASKS);
        let is_it = self.is_button(control) && TAKES.contains(&words.join(" ").as_str()) && speaks;
        let title = match row.trim() {
            "" => "Accept the request?".into(),
            who => format!("Accept the request of \u{201c}{}\u{201d}?", shown(who, 40)),
        };
        is_it.then(|| Beside::new(Sensitive::ChangesAccess, title, "Accept"))?
    }

    /// An app that an account on the web works with. A pair of headphones is no account.
    fn ends_a_connection(&self, control: &Control, words: &[String]) -> Option<Beside> {
        const ENDS: &str = "disconnect unlink revoke";
        const WHERE: &str =
            "account accounts settings apps integrations connections connected security linked";
        let window = self.target.window.as_ref();
        let address = window.and_then(|it| it.address.as_ref()?.as_ref().ok());
        let address = address.and_then(|it| it.split(['?', '#']).next());
        let title = window.map(|it| it.title.as_str());
        let is_there = || {
            let words = [address, title].into_iter().flatten();
            words
                .flat_map(|it| names::read(it).words)
                .any(|it| is_in(WHERE, &it))
        };
        let is_it = self.is_button(control)
            && self.in_browser()
            && words.first().is_some_and(|it| is_in(ENDS, it))
            && words.len() < 5
            && is_there();
        is_it.then(|| {
            let row = control
                .row
                .as_deref()
                .map(str::trim)
                .filter(|it| !it.is_empty());
            let what = row.map(|it| format!(" \u{201c}{}\u{201d}", shown(it, 40)));
            let title = format!("{}{}?", shown(&control.name, 40), what.unwrap_or_default());
            Beside::new(Sensitive::ChangesAccess, title, "Disconnect")
        })?
    }

    /// An extension reads along on every page, and an update changes the whole system.
    fn lets_a_program_in(&self, control: &Control, words: &[String]) -> Option<Beside> {
        const UPDATES: [&str; 6] = [
            "update now",
            "upgrade now",
            "install now",
            "restart now",
            "update and restart",
            "download and install",
        ];
        let name = words.join(" ");
        let adds = words
            .first()
            .is_some_and(|it| is_in("add enable install", it));
        let to_the_browser = || {
            let browser = names::read(&self.target.app.name).words;
            words.starts_with(&["add".into(), "to".into()])
                && !browser.is_empty()
                && words[2..] == browser[..]
        };
        let extension = adds
            && (self.in_browser() && to_the_browser()
                || matches!(
                    name.as_str(),
                    "add extension" | "install extension" | "enable extension"
                )
                || self.speaks_of(control, &["read and change", "it can read"]));
        let updates = self.in_settings() && UPDATES.contains(&name.as_str());
        let verb = if extension { "Add" } else { "Update" };
        let is_it = self.is_button(control) && (extension || updates);
        is_it.then(|| {
            let title = format!("{}?", shown(&control.name, 40));
            Beside::new(Sensitive::ChangesAccess, title, verb)
        })?
    }

    /// On a Mac, a program is installed by dragging it there.
    pub(in crate::safety) fn installs(&self, onto: &Control) -> Decision {
        const PROGRAMS: &str = "applications programs programme programas programmi aplicaciones applicazioni aplicativos";
        let there = names::read(&onto.name).words;
        let from = self.target.control.as_ref().map(|it| it.name.trim());
        let name = from.and_then(|it| it.strip_suffix(".app"));
        match name {
            Some(name) if is_in(PROGRAMS, &there.join(" ")) => {
                let title = format!("Install \u{201c}{}\u{201d}?", shown(name, 40));
                let asked = ask(title, self.place(""), "Install", false);
                counts_as(Sensitive::ChangesAccess, asked)
            }
            _ => Decision::Go,
        }
    }
}
