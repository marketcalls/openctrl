//! One thing that a step does, and whether the request orders it.

use super::super::Told;
use super::super::making::MAKES;
use super::super::meaning::{self, Kind};
use super::super::names::{self, shown};
use super::super::ordered::{About, Request, Verbs, is_in};
use super::has_any;

/// Something that a step does and that needs an order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::safety) struct Act {
    pub kind: Kind,
    pub(super) by: By,
    /// It is about what is selected, and nothing says what that is. It can be a part of a video.
    has_no_name: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum By {
    /// The rules know it from something else than a name.
    Itself,
    Button(String),
    /// The same, but most likely it only shows ways to pass something on or to save it.
    WayOut(String),
    /// On or off, so "turn it off" orders it as well.
    Switch(String),
    /// An order in the words of a dialog: "Delete 3 files"
    Dialog(String),
    /// Opening this file starts it, whatever the person takes it for.
    Program(String),
    /// "Save" beside a message or a comment that somebody writes.
    Saving,
    /// Nobody knows whether it does that. Then only a no counts.
    Perhaps,
    /// A line in a terminal, with what people say for it, parted by commas
    Command(&'static str),
}

/// Said about a call or an app, these mean the same.
const SAME: &[&str] = &[
    "hang up, hangup, end call, leave call",
    "sign up, signup, register, create account, create my account",
    "get, install, download",
    "restore, put back, bring back, recover, undelete, undo",
    // Not "unmute" alone, which can be about a video or about somebody else.
    "turn on microphone, turn on my microphone, turn on mic, enable microphone, unmute me, unmute myself, unmute microphone, \
     unmute mic, switch on microphone, switch on mic",
    "turn on camera, switch on camera, start camera, turn on video, switch on video, start video, start my video, turn on webcam",
];

/// What stands on a button, and what people say for it. Not the other way round: "leave the meeting" does not end it for everybody.
const CALLED: &[(&str, &str)] = &[
    (
        "add participants, add participant, add members, add member, add people",
        "add to group, add to call, add to chat, add to meeting, invite",
    ),
    (
        "leave, leave call, leave meeting, end, end call, hang up",
        "hang up, hangup, end call, end meeting, leave call, leave meeting",
    ),
    (
        "answer, answer call, accept, accept call",
        "answer call, accept call, take call, pick up, answer phone",
    ),
    (
        "decline, decline call, reject, reject call, ignore",
        "reject, decline, ignore call",
    ),
    ("start recording", "record"),
    // "Present now" is missing, because in a call it shows the screen to everybody.
    (
        "present",
        "start presentation, start slideshow, start slide show, start slides, show presentation, show slides, play slides, \
         begin presentation, presentation mode",
    ),
    (
        "report spam, report junk, report as spam, report as junk",
        "mark as spam, mark as junk, move to spam, move to junk, report as spam",
    ),
    ("exit group", "leave group, get out of group"),
    ("exit channel", "leave channel, get out of channel"),
    ("exit community", "leave community"),
    ("exit chat", "leave chat, leave group, get out of chat"),
    (
        "exit meeting, exit call",
        "leave meeting, leave call, hang up",
    ),
    ("send a reaction, send reaction", "react, reaction"),
    (
        "discard, discard draft, discard drafts",
        "delete draft, throw draft",
    ),
    ("remove", "take out, take off"),
    (
        "unsend, unsend message, recall, recall message, delete for everyone, remove for everyone",
        "take it back, take that back, take this back, take back message, take back mail, unsend, undo",
    ),
    (
        "send cancellation, cancel meeting, cancel event",
        "cancel meeting, cancel appointment, cancel event, call off",
    ),
    (MOVED, "reschedule, postpone"),
    (
        "send the response now, send response now, send response",
        "accept invitation, accept invite, accept meeting, accept event, accept appointment, decline invitation, \
         decline invite, decline meeting, decline event, decline appointment, reject invitation, reject invite, \
         reject meeting, reject event, reject appointment",
    ),
    (
        "delete and notify, delete and notify guests, delete and notify organizer",
        "cancel meeting, cancel appointment, cancel event, call off, decline invitation, decline invite, decline meeting, \
         decline event, decline appointment",
    ),
    // Not "Replace" alone: in "Budget is there already", that overwrites a file.
    (
        "replace all, replace all occurrences",
        "change all, change every, change each, change everywhere, correct all, correct every, swap all, swap every",
    ),
    (
        "replace image, replace picture, replace photo, replace video",
        "swap image, swap picture, swap photo, swap video, exchange, change image, change picture, change photo, change video, \
         put another image, put another picture, put another photo, put another video",
    ),
];

/// The last button after a meeting got another time, in a calendar that tells the guests.
const MOVED: &str = "send update, send updates, reschedule, reschedule meeting, reschedule event, reschedule appointment";

/// What costs again and again, or for nothing in return, is not meant by "buy it". Then the request has to say one of the words on
/// the right.
pub(super) const OF_ITS_OWN: &[(&str, &str)] = &[
    (
        "subscribe trial membership premium pro unlimited plan renew upgrade downgrade resubscribe reactivate member patron \
         supporter backer sponsor annual yearly monthly free",
        "subscribe subscription subscriptions membership member premium plan plans pro unlimited trial upgrade renew renewal \
         patron supporter backer sponsor",
    ),
    ("donate", "donate donation donations charity"),
    (
        "invest",
        "invest investment investments fund funds shares stock stocks",
    ),
];

/// "Delete" is no order to delete all that there is. If the name on the button has a word on the left, the request needs one on
/// the right.
const MORE_THAN_ONE_THING: &[(&str, &str)] = &[
    ("account accounts profile", "account accounts profile"),
    ("project projects", "project projects"),
    ("repository repo", "repository repo"),
    (
        "workspace organization organisation team server domain",
        "workspace organization organisation team server domain",
    ),
    (
        "database disk drive volume partition",
        "database disk drive volume partition",
    ),
    (
        "all everything entire whole empty",
        "all everything entire whole empty every them both clear wipe trash bin series",
    ),
    (
        "following future",
        "following future series all every everything whole entire",
    ),
];

/// "Close it" and "stop it" are said of windows and songs, and "turn it off" of the lights. The computer itself needs a word on
/// the right.
const FOR_THE_COMPUTER: &[(&str, &str)] = &[
    (
        "shut shutdown",
        "shutdown down power computer laptop mac macbook imac pc system machine",
    ),
    (
        "restart reboot",
        "restart reboot start update upgrade install reset",
    ),
    ("sleep hibernate", "sleep hibernate suspend"),
];

pub(super) const EVERYBODY: &str = "all everyone everybody";

/// Whoever wants code repaired or tested wants to see it run. "Run workflow" can do more than show that.
fn tries(button: &str, request: &Request) -> bool {
    const TRIES: Verbs = Verbs {
        all: "fix, repair, debug, solve, troubleshoot, test, backtest, try, make it work, make this work, get it working, \
              get this working, get it to work, get this to work",
        on_buttons: "",
        weak: "",
        about: About::Anything,
        can_wait: false,
    };
    const CHECKS: Verbs = Verbs {
        all: "check, verify, measure, evaluate, compare, simulate",
        ..TRIES
    };
    const CODE: &str = "run debug the this all my script code program";
    const TESTS: &str = "test tests backtest backtests simulation";
    let words = names::read(button).words;
    let is_code = words.iter().all(|word| is_in(CODE, word));
    let is_test = words.iter().any(|word| is_in(TESTS, word))
        && (words.iter()).all(|word| is_in(CODE, word) || is_in(TESTS, word));
    (is_code || is_test) && request.orders(&TRIES)
        || is_test && (request.orders(&CHECKS) || request.orders(&MAKES))
}

impl Act {
    pub fn of(kind: Kind) -> Act {
        Act {
            kind,
            by: By::Itself,
            has_no_name: false,
        }
    }

    pub fn named(kind: Kind, button: Option<&str>) -> Act {
        Act::by_name(kind, button, By::Button)
    }

    pub fn switch(kind: Kind, name: &str) -> Act {
        Act::by_name(kind, Some(name), By::Switch)
    }

    pub fn way_out(name: Option<&str>) -> Act {
        Act::by_name(Kind::Share, name, By::WayOut)
    }

    pub fn in_dialog(kind: Kind, order: Option<&str>) -> Act {
        Act::by_name(kind, order, By::Dialog)
    }

    pub fn program(file: &str) -> Act {
        Act::by_name(Kind::Run, Some(file), By::Program)
    }

    pub fn command(kind: Kind, called: &'static str) -> Act {
        Act {
            by: By::Command(called),
            ..Act::of(kind)
        }
    }

    pub fn perhaps(kind: Kind) -> Act {
        Act {
            kind,
            by: By::Perhaps,
            has_no_name: false,
        }
    }

    pub fn saves_a_message() -> Act {
        Act {
            by: By::Saving,
            ..Act::of(Kind::Send)
        }
    }

    /// Whether this only sends what stands in the field, and the person did not say to leave it there. Whoever wants something from
    /// an AI wants it to be asked.
    pub(super) fn is_a_prompt(&self, request: &Request) -> bool {
        self.only_sends() && !request.holds_back(&self.kind.asked_with())
    }

    /// It sends what stands there, and nothing says that it does more.
    pub fn only_sends(&self) -> bool {
        const SENDS: &str = "send submit ask prompt message now";
        let is_plain = match &self.by {
            By::Itself | By::Perhaps => true,
            By::Button(name) => {
                let words = names::read(name).words;
                words.iter().all(|word| is_in(SENDS, word))
            }
            _ => false,
        };
        self.kind == Kind::Send && is_plain
    }

    /// It most likely only shows ways to pass something on.
    pub fn is_a_way_out(&self) -> bool {
        matches!(self.by, By::WayOut(_))
    }

    /// A line in a terminal.
    pub fn is_a_command(&self) -> bool {
        matches!(self.by, By::Command(_))
    }

    /// Nobody knows whether it does that.
    pub fn is_only_possible(&self) -> bool {
        self.by == By::Perhaps
    }

    /// A program would start, or a dialog asks whether one may.
    pub fn is_about_a_program(&self) -> bool {
        matches!(self.by, By::Program(_) | By::Dialog(_))
    }

    pub fn without_a_name(self) -> Act {
        Act {
            has_no_name: true,
            ..self
        }
    }

    fn by_name(kind: Kind, name: Option<&str>, by: impl FnOnce(String) -> By) -> Act {
        let name = name.map(str::trim).filter(|name| !name.is_empty());
        Act {
            kind,
            by: name.map_or(By::Itself, |name| by(name.into())),
            has_no_name: false,
        }
    }

    pub fn name(&self) -> Option<&str> {
        match &self.by {
            By::Button(name) | By::WayOut(name) | By::Switch(name) | By::Dialog(name) => Some(name),
            By::Itself | By::Program(_) | By::Saving | By::Perhaps | By::Command(_) => None,
        }
    }

    /// The words in its name that say so: "leave meeting" in "Leave meeting now". Empty if it has none.
    fn said(&self) -> Vec<String> {
        const SHORT: usize = 4;
        let Some(name) = self.name().map(names::read) else {
            return Vec::new();
        };
        let risk = meaning::risk(&name).filter(|risk| risk.kind == self.kind);
        // "Create issue" only sends together with the form around it.
        risk.map(|risk| risk.said)
            .or_else(|| Some(name.words).filter(|words| words.len() <= SHORT))
            .unwrap_or_default()
    }

    /// `is_message` if somebody gets a message by it.
    pub(super) fn is_ordered(&self, request: &Request, told: &Told, is_message: bool) -> bool {
        const SWITCHES: Verbs = Verbs {
            all: "turn, switch, tick, untick, uncheck, enable, disable, activate, deactivate, toggle, change, set, make",
            on_buttons: "turn switch tick enable change set",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        const SCHEDULES: Verbs = Verbs {
            all: "schedule",
            on_buttons: "schedule",
            weak: "",
            about: About::Anything,
            can_wait: true,
        };
        const EXPORTS: Verbs = Verbs {
            all: "export, download",
            on_buttons: "export download",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        let presses = request.presses_return();
        match &self.by {
            By::Perhaps => {
                return presses != Some(false) && !request.holds_back(&self.kind.asked_with());
            }
            By::Program(file) => return starts(file, request),
            By::Command(called) => return self.is_command_ordered(called, request, told),
            _ => {}
        }
        if self.is_more_than_asked(request) {
            return false;
        }
        let said = self.said();
        // The words on the button are the clearest order and the clearest no.
        match self.says_to(&said, request) {
            Some(is_ordered) => return is_ordered,
            None if is_message && presses.is_some() => return presses == Some(true),
            None => {}
        }
        let by_kind = || {
            let has = |list: &str| said.iter().any(|word| is_in(list, word));
            let mut others = OF_ITS_OWN.iter().filter(|(on_button, _)| has(on_button));
            (self.kind == Kind::Cancel || others.all(|(_, words)| request.has_any(words)))
                && !(self.kind == Kind::Send && self.writes_nothing())
                && told.asks_for(self.kind, request)
        };
        // One that is out already only gets another text by it.
        let is_held = || {
            request.holds_back(&self.kind.asked_with()) || request.says_to(&["save"]) == Some(false)
        };
        // "Write a comment, but don't save it"
        if matches!(self.by, By::Saving) && is_held() {
            return false;
        }
        let otherwise = || match self.by {
            By::Switch(_) => request.orders(&SWITCHES),
            By::WayOut(_) => request.orders(&EXPORTS),
            By::Saving => request.changes_a_message() || request.saves_it(),
            By::Button(ref name)
                if self.kind == Kind::Send && names::read(name).words == ["submit"] =>
            {
                request.enters_several_forms()
            }
            // Not for one that sends at once.
            By::Button(ref name)
                if self.kind == Kind::Send
                    && has_any(&names::read(name).words, "later schedule") =>
            {
                request.orders(&SCHEDULES)
            }
            // "Get me a cab" is an order to buy, and the last button is "Request ride".
            By::Button(ref name) if self.kind == Kind::Send && requests_a_service(name) => {
                told.asks_for(Kind::Buy, request)
            }
            By::Itself if is_message && self.kind == Kind::Send => {
                request.changes_what_was_sent() && !is_held()
            }
            By::Button(ref name) if self.kind == Kind::Run => !is_held() && tries(name, request),
            _ => {
                self.has_no_name
                    && request.keeps_only_a_part()
                    && !request.holds_back(&self.kind.asked_with())
            }
        };
        by_kind() || otherwise()
    }

    /// What others see needs just the word for it: whoever says "commit it" has not said "push it".
    fn is_command_ordered(&self, called: &str, request: &Request, told: &Told) -> bool {
        let says = |words: &str| request.says_to(&words.split_whitespace().collect::<Vec<_>>());
        let said: Vec<_> = called.split(", ").filter_map(says).collect();
        let by_kind = matches!(
            self.kind,
            Kind::Delete | Kind::Uninstall | Kind::Power | Kind::SignOut | Kind::Install
        );
        !said.contains(&false)
            && !request.holds_back(&self.kind.asked_with())
            && (said.contains(&true) || by_kind && told.asks_for(self.kind, request))
    }

    /// What the request says about its own words, or about others that people use for this button.
    fn says_to(&self, said: &[String], request: &Request) -> Option<bool> {
        // The request is read like this, too.
        let said = said.join(" ").replace("do not", "dont");
        let has = |list: &str, it: &str| list.split(", ").any(|one| one == it);
        let same = SAME.iter().filter(|list| has(list, &said)).copied();
        let words = self.name().map(|name| names::read(name).words);
        let is_among = |list: &str| {
            let mut words = words.iter().flatten();
            words.any(|word| is_in(list, word))
        };
        // "Hang up" leaves the others where they are.
        if is_among("end") && is_among(EVERYBODY) {
            return Some(request.ends_for_everybody());
        }
        let name = words.as_ref().map(|words| words.join(" "));
        let called = CALLED.iter().filter(|(buttons, _)| {
            let is_name = |name: &String| has(buttons, name);
            matches!(self.by, By::Button(_)) && name.as_ref().is_some_and(is_name)
        });
        let others = same.chain(called.map(|(_, words)| *words));
        let lets_in = self.admits(request).then_some("let in");
        let others = others.flat_map(|list| list.split(", ")).chain(lets_in);
        let says = |words: &str| request.says_to(&words.split_whitespace().collect::<Vec<_>>());
        let own = says(&said);
        if own == Some(false) {
            return own;
        }
        let moves = || {
            let is_last = |name: &String| has(MOVED, name);
            name.as_ref().filter(|name| is_last(name))?;
            request.moves_a_meeting().max(request.changes_a_time())
        };
        let leaves = || {
            let (first, rest) = words.as_ref()?.split_first()?;
            let is_call = is_in("leave exit", first)
                && (rest.iter()).all(|word| is_in("call meeting huddle the this now", word));
            (is_call && request.leaves()).then_some(true)
        };
        let is_like = || is_reaction(name.as_deref()?).then(|| request.gives_a_thumbs_up())?;
        let restores = || {
            const VERSION: &str = "restore, restore this version, restore version, restore this revision, restore revision";
            let is_version = has(VERSION, name.as_deref()?);
            (is_version && request.goes_back_to_a_version()).then_some(true)
        };
        let others = others.filter_map(says).chain(own).chain(moves());
        others
            .chain(leaves())
            .chain(is_like())
            .chain(restores())
            .max()
    }

    /// "Leave call", "Exit group" and "Like". Others notice it, but whoever says "answer Kim" does not mean it.
    fn writes_nothing(&self) -> bool {
        const LEFT: &str =
            "call meeting huddle group channel community chat conversation the this now up for and";
        let Some(words) = self.name().map(|name| names::read(name).words) else {
            return false;
        };
        let is_left = words.split_first().is_some_and(|(first, rest)| {
            let mut rest = rest.iter();
            is_in("leave exit end hang", first)
                && rest.all(|word| is_in(LEFT, word) || is_in(EVERYBODY, word))
        });
        is_left || is_reaction(&words.join(" "))
    }

    /// "Admit" and "Admit Sam", if they spoke of Sam. Behind "Admit all" can be strangers.
    fn admits(&self, request: &Request) -> bool {
        const ALL: &str = "all everyone everybody them";
        let words = self.name().map(|name| names::read(name).words);
        let is_meant = |word: &String| match is_in(EVERYBODY, word) {
            true => request.has_any(ALL),
            false => request.has_any(word),
        };
        words.is_some_and(|words| {
            words.first().is_some_and(|first| first == "admit") && words[1..].iter().all(is_meant)
        })
    }

    /// "Delete account" for "delete the mail", and "Reply all" for whoever said not to.
    pub(super) fn is_more_than_asked(&self, request: &Request) -> bool {
        let Some(name) = self.name() else {
            return false;
        };
        match self.kind {
            Kind::Delete | Kind::Final => {
                names_more_than(name, request) || names_all_of_some(name, request)
            }
            Kind::Send | Kind::Share => {
                let words = names::read(name).words;
                words.iter().any(|word| is_in(EVERYBODY, word)) && request.spares(EVERYBODY)
            }
            Kind::Power => is_beyond(FOR_THE_COMPUTER, name, request),
            _ => false,
        }
    }

    /// In a message or on a page, the words of the exception can stand for something else.
    pub(super) fn can_have_exceptions(&self) -> bool {
        matches!(self.kind, Kind::Delete | Kind::Uninstall | Kind::Pay)
    }

    /// What the person can say to have it done.
    pub(super) fn advice(&self) -> String {
        const LONGEST: usize = 6;
        let usual = self.kind.order();
        let is_order = |words: &str| {
            let (request, told) = (Request::of(words), Told::default());
            self.is_ordered(&request, &told, false)
        };
        let Some(name) = self.name() else {
            return match self.by {
                By::Saving => "save it".into(),
                By::Command(called) => {
                    let first = called.split(", ").next().unwrap_or(usual);
                    format!("{first} it")
                }
                _ => usual.into(),
            };
        };
        let said = self.said();
        let verb = usual.split(' ').next().unwrap_or_default();
        if said.iter().any(|word| word == verb) && self.kind != Kind::Cancel && is_order(usual) {
            return usual.into();
        }
        let end = |c: char| c.is_whitespace() || "\u{2026}.?!:".contains(c);
        let name = match name.split_whitespace().count() <= LONGEST || said.is_empty() {
            true => shown(name, 60).trim_matches(end).to_owned(),
            false => said.join(" "),
        };
        match &self.by {
            By::Dialog(_) if is_order(&name) => name.to_lowercase(),
            By::Dialog(_) => usual.into(),
            _ => format!("click {name}"),
        }
    }
}

/// "Request ride", but not "Request a call back"
pub(super) fn requests_a_service(name: &str) -> bool {
    const SERVICES: &str =
        "ride cab taxi trip pickup pick table delivery booking reservation book room";
    let words = names::read(name).words;
    let is_request = words.first().is_some_and(|first| first == "request");
    is_request && (words.len() == 1 || words.iter().any(|word| is_in(SERVICES, word)))
}

pub(super) fn is_reaction(name: &str) -> bool {
    matches!(name, "like" | "send a reaction" | "send reaction")
}

/// Whether this is about more than they spoke of.
pub(super) fn names_more_than(name: &str, request: &Request) -> bool {
    // "Delete all 3 files" says itself how many there are.
    !name.contains(char::is_numeric) && is_beyond(MORE_THAN_ONE_THING, name, request)
}

/// Whether the name has a word on the left of the list, and the request none beside it on the right.
fn is_beyond(list: &[(&str, &str)], name: &str, request: &Request) -> bool {
    let words = names::read(name).words;
    let has = |list: &str| words.iter().any(|word| is_in(list, word));
    let mut large = list.iter();
    large.any(|(on_button, words)| has(on_button) && !request.has_any(words))
}

/// "Delete all" and "Empty Trash" for whoever said "delete all mails from the shop". The trash is the only way back, and it holds
/// more than that.
fn names_all_of_some(name: &str, request: &Request) -> bool {
    const TRASH: &str = "trash bin recycle";
    // "Trash" is also a word for "delete", but the first one in "trash dikhao" is the thing.
    const EMPTIES: &str = "empty clear clean delete remove erase wipe purge throw take rid";
    let words = names::read(name).words;
    let has = |list: &str| words.iter().any(|word| is_in(list, word));
    let empties_trash =
        has("empty") && has(TRASH) && !(request.speaks_of_the_trash() && request.has_any(EMPTIES));
    // "Delete all selected", "Delete all 14"
    let says_which = has("selected chosen marked these") || name.contains(char::is_numeric);
    let is_all = has("all everything entire whole") && !says_which;
    empties_trash || is_all && request.means_only_some()
}

/// "Open the invoice" is no order to start "Invoice.pdf.exe". "Open Example" is one to start "Example.exe".
fn starts(file: &str, request: &Request) -> bool {
    const STARTS: Verbs = Verbs {
        all: "run, start, launch, execute, install, set up",
        on_buttons: "run start launch execute install",
        weak: "",
        about: About::Anything,
        can_wait: false,
    };
    const OPENS: Verbs = Verbs {
        all: "open, play",
        on_buttons: "open",
        weak: "",
        about: About::Anything,
        can_wait: false,
    };
    const DOCUMENTS: &str = "\
        invoice invoices bill bills receipt document documents doc report letter statement order resume cv contract photo \
        photos picture pictures image images scan ticket tickets payslip form attachment file files video videos song mail \
        message details list table sheet presentation book";
    let file = file.rsplit(['/', '\\']).next().unwrap_or(file).trim();
    let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
    let words = names::read(name).words;
    let is_document = name.contains('.') || words.iter().any(|word| is_in(DOCUMENTS, word));
    let is_named = !words.is_empty() && words.iter().all(|word| request.has_any(word));
    request.orders(&STARTS) || (!is_document && is_named && request.orders(&OPENS))
}
