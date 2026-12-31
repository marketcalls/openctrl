//! For a person who wants no questions. Their own words are the yes then. What sends, deletes or costs something happens if they
//! asked for it. If they did not, the AI got them wrong, or a text that it read has talked it into it. So that is left out, and
//! they are told how to order it.

use super::made::what_was_made;
use super::making::MAKES;
use super::meaning::{self, Kind};
use super::money::{self, Amount};
use super::names::{self, shown};
use super::ordered::{About, Limit, Request, Verbs, WEEKDAYS, is_in};
use super::{Gave, Question, Told};
use crate::action::Action;
use crate::indian::orders;
use crate::screen::{Field, Role, Target};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq)]
pub(crate) enum Unasked {
    Goes,
    /// Why, for the person and for the AI.
    LeftOut(String),
}

/// So many answers without an agreement, and the person should hear how far it is.
const MOST_MESSAGES: u32 = 10;

/// Why a message is no part of the conversation that the person asked for.
enum Leaves {
    TooLong,
    ToAnother,
    Promises(Amount),
}

impl fmt::Display for Leaves {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Leaves::TooLong => write!(f, "{MOST_MESSAGES} messages went out already"),
            Leaves::ToAnother => f.write_str("this is not the chat in which it began"),
            Leaves::Promises(sum) => write!(f, "it says {sum} and you did not name that sum"),
        }
    }
}

const THE_FIRST_ONE: &str = "The conversation is only with the one whom the person named. Open the first one again if you are to go on.";
const NO_SUM: &str = "Write it without the sum, and say that you have to ask first.";

/// A step that was done without a question, with everything that stood around it. Boxes are no texts, so they stand for themselves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Deed {
    title: String,
    about: String,
    boxes: [Vec<String>; 3],
    /// It pays or buys something.
    pub pays: bool,
}

/// Whether these words order to pay something, also a second time.
pub(crate) fn orders_to_pay(words: &str) -> bool {
    Request::of(&orders::in_english(words)).pays_again()
}

/// Whether one of these words stands for something that nobody can take back, whatever is said about it. What starts a program is
/// left out except for "run": "play" and "start" mostly mean something else.
pub(crate) fn names_something_for_good(words: &str) -> bool {
    const ALL: [Kind; 15] = [
        Kind::Pay,
        Kind::Buy,
        Kind::Delete,
        Kind::Uninstall,
        Kind::Discard,
        Kind::Replace,
        Kind::Cancel,
        Kind::Share,
        Kind::Upload,
        Kind::Allow,
        Kind::Install,
        Kind::Power,
        Kind::SignOut,
        Kind::Send,
        Kind::Sign,
    ];
    let words = words_of(&orders::in_english(words));
    // "Turn it off" has something between.
    let says = |verb: &str| {
        let mut rest = words.iter();
        verb.split_whitespace()
            .all(|part| rest.any(|word| word == part))
    };
    let mut verbs = ALL
        .iter()
        .flat_map(|kind| kind.asked_with().all.split(", "));
    says("run") || says("execute") || verbs.any(says)
}

/// What a question needs from a person who is not asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Needs {
    /// Everything that it does and that they have to order.
    pub acts: Vec<Act>,
    /// A yes could give something private to whoever wrote a text that was read.
    pub gives_away: bool,
    /// A text that was read may have asked for this change.
    pub led: bool,
    /// Sends what stands in a message window.
    pub is_message: bool,
    /// Every line of the text would be a message.
    pub is_line_by_line: bool,
    /// Only a text that nobody sent makes room for another one.
    pub is_draft: bool,
    /// The AI that the person wants to use gets it there, and nobody else.
    pub prompts: Option<String>,
    /// A line for a terminal, after a text from somebody else was read, and the person spoke of nothing like it.
    pub is_command: bool,
}

impl Needs {
    /// Those of both questions, because one yes answers both.
    pub fn with(mut self, others: Needs) -> Needs {
        self.acts.extend(others.acts);
        Needs {
            acts: self.acts,
            gives_away: self.gives_away || others.gives_away,
            led: self.led || others.led,
            is_message: self.is_message || others.is_message,
            is_line_by_line: self.is_line_by_line || others.is_line_by_line,
            is_draft: self.is_draft || others.is_draft,
            prompts: self.prompts.or(others.prompts),
            is_command: self.is_command || others.is_command,
        }
    }
}

/// Something that a step does and that needs an order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Act {
    pub kind: Kind,
    by: By,
    /// It is about what is selected, and nothing says what that is. It can be a part of a video.
    has_no_name: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum By {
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

/// "Cancel the meeting" deletes it from a calendar. The mail about an order is not deleted by "cancel the order".
const CANCELLED: &str = "cancel meeting, cancel appointment, cancel event, cancel reminder, cancel alarm, cancel invitation, call off";

/// What costs again and again, or for nothing in return, is not meant by "buy it". Then the request has to say one of the words on
/// the right.
const OF_ITS_OWN: &[(&str, &str)] = &[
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

const EVERYBODY: &str = "all everyone everybody";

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

/// "Premium" and "Annual plan"
pub(super) fn costs_again(words: &[String]) -> bool {
    let mut lists = OF_ITS_OWN.iter().map(|(on_button, _)| on_button);
    lists.any(|list| words.iter().any(|word| is_in(list, word)))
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
    fn is_a_prompt(&self, request: &Request) -> bool {
        const SENDS: &str = "send submit ask prompt message now";
        let is_plain = match &self.by {
            By::Itself | By::Perhaps => true,
            By::Button(name) => {
                let words = names::read(name).words;
                words.iter().all(|word| is_in(SENDS, word))
            }
            _ => false,
        };
        self.kind == Kind::Send && is_plain && !request.holds_back(&self.kind.asked_with())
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

    fn name(&self) -> Option<&str> {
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
    fn is_ordered(&self, request: &Request, told: &Told, is_message: bool) -> bool {
        const SWITCHES: Verbs = Verbs {
            all: "turn, switch, tick, untick, uncheck, enable, disable, activate, deactivate, toggle, change, set, make",
            on_buttons: "turn switch tick enable change set",
            weak: "",
            about: About::Anything,
            can_wait: false,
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
    fn is_more_than_asked(&self, request: &Request) -> bool {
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
            _ => false,
        }
    }

    /// In a message or on a page, the words of the exception can stand for something else.
    fn can_have_exceptions(&self) -> bool {
        matches!(self.kind, Kind::Delete | Kind::Uninstall | Kind::Pay)
    }

    /// What the person can say to have it done.
    fn advice(&self) -> String {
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
fn requests_a_service(name: &str) -> bool {
    const SERVICES: &str =
        "ride cab taxi trip pickup pick table delivery booking reservation book room";
    let words = names::read(name).words;
    let is_request = words.first().is_some_and(|first| first == "request");
    is_request && (words.len() == 1 || words.iter().any(|word| is_in(SERVICES, word)))
}

fn is_reaction(name: &str) -> bool {
    matches!(name, "like" | "send a reaction" | "send reaction")
}

/// Whether this is about more than they spoke of.
fn names_more_than(name: &str, request: &Request) -> bool {
    let words = names::read(name).words;
    let has = |list: &str| words.iter().any(|word| is_in(list, word));
    let mut large = MORE_THAN_ONE_THING.iter();
    // "Delete all 3 files" says itself how many there are.
    !name.contains(char::is_numeric)
        && large.any(|(on_button, words)| has(on_button) && !request.has_any(words))
}

/// "Delete all" and "Empty Trash" for whoever said "delete all mails from the shop". The trash is the only way back, and it holds
/// more than that.
fn names_all_of_some(name: &str, request: &Request) -> bool {
    const TRASH: &str = "trash bin recycle";
    let words = names::read(name).words;
    let has = |list: &str| words.iter().any(|word| is_in(list, word));
    let empties_trash = has("empty") && has(TRASH) && !request.speaks_of_the_trash();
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

/// Without it, the AI would go on with the old file of this name, and perhaps send it.
const ANOTHER_NAME: &str = "The old file stays, and nothing new was saved or copied. If there is a button that keeps both, press \
                            it. Otherwise press Cancel, choose a name that is not taken yet, such as with a 2 behind it, use that \
                            file from now on, and say its name at the end.";
const ONE_OF_SEVERAL: &str = "If only this one is meant, press it first, so that nothing else is selected, and then the key. If \
                              all that are selected are meant, name the list instead of the entry.";

/// A shop has chosen something in advance that costs more or goes on.
const WITHOUT_IT: &str =
    "Take this choice out first, or choose the one without it, and then press the button again.";

const IN_ONE_MESSAGE: &str = "In a chat, a line break sends. Type the first line, press shift+return, type the next one, and so \
                              on. Press return once at the end.";
const NOT_TO_EVERYBODY: &str = "Somebody who is not to get it still stands in To, Cc or Bcc. Take that person out first, and \
                                then send it. If that does not work, do not send it, and say so.";

/// What shops add in advance: the words on the choice, and the words of a person who wants it.
const EXTRAS: &[(&str, &str)] = &[
    (
        "subscribe subscription autorenew recurring",
        "subscribe subscription every each monthly weekly month week months weeks regularly recurring auto autorenew automatically",
    ),
    ("membership trial", "membership member trial join"),
    ("donate donation", "donate donation charity"),
    (
        "insurance insure warranty protection protect",
        "insurance insure insured warranty protection protect",
    ),
    ("tip gratuity", "tip gratuity"),
];

/// Which of them this choice adds.
fn extra(choice: &str) -> Option<&'static (&'static str, &'static str)> {
    const NOT_IT: &str = "no not without none dont decline skip onetime agree accept terms policy read included newsletter \
                          newsletters email emails sms offers news updates size";
    const TIMES: &str = "days week weeks month months";
    /// "Sun protection cream" is something to buy.
    const PROTECTS: &str = "cream lotion spray glass film foil case cover gloves glasses mask";
    /// "Add a tip", "driver tip", but not "marker, fine tip"
    const TIPS: &str = "add leave give a your driver courier rider delivery";
    let words = names::read(choice).words;
    let is_product = |at: usize| {
        let next = words.get(at + 1).map_or("", String::as_str);
        let before = at.checked_sub(1).map(|at| words[at].as_str());
        match words[at].as_str() {
            "protection" => is_in(PROTECTS, next),
            "tip" => {
                let is_sum = |word: &str| money::amount(word).is_some();
                let is_tip = |word: &str| is_in(TIPS, word) || is_sum(word);
                before.is_some_and(|word| !is_tip(word)) && !is_in("the for", next) && !is_sum(next)
            }
            _ => false,
        }
    };
    let has = |list: &str| words.iter().any(|word| is_in(list, word));
    let follow = |first: &str, second: &str| {
        let mut pairs = words.windows(2);
        pairs.any(|two| is_in(first, &two[0]) && is_in(second, &two[1]))
    };
    if has(NOT_IT) || follow("one", "time") {
        return None;
    }
    let again = has("every") && has(TIMES)
        || follow("auto", "renew renewal")
        || follow("monthly weekly", "delivery deliveries");
    let adds = |list: &str| {
        let mut places = 0..words.len();
        places.any(|at| is_in(list, &words[at]) && !is_product(at))
    };
    let mut all = EXTRAS.iter();
    all.find(|(names, _)| adds(names))
        .or(EXTRAS.first().filter(|_| again))
}

/// Whether a field with this name says who gets a mail.
pub(crate) fn is_for_people(field: &str) -> bool {
    // Also as some other languages call them
    const NAMES: &str =
        "to cc bcc recipient recipients an aan para till til kopie copia copie blindkopie cco cci";
    let words = names::read(field).words;
    words.first().is_some_and(|word| is_in(NAMES, word))
        && (words[1..].iter()).all(|word| is_in("recipient recipients", word))
}

/// The words of a name, however it is written.
pub(crate) fn words_of(name: &str) -> Vec<String> {
    names::read(name).words
}

/// Whoever gets a mail that is being written, as the fields for them say it.
pub(crate) fn recipients(target: &Target) -> Vec<&str> {
    let fields = target.fields.iter().filter(|it| is_for_people(&it.name));
    let all = fields.flat_map(|field| field.content.split([',', ';', '\n']));
    all.map(str::trim).filter(|it| !it.is_empty()).collect()
}

/// "Ravi" and "Ravi Kumar", but not "Ravi Shah" and "Ravi Kumar"
pub(super) fn is_same_person(said: &[&str], there: &[String]) -> bool {
    !there.is_empty()
        && (said.iter().all(|word| there.iter().any(|it| it == word))
            || there.iter().all(|word| said.contains(&word.as_str())))
}

fn has_any(words: &[String], list: &str) -> bool {
    words.iter().any(|word| is_in(list, word))
}

/// The form of a bank has a field for the day of the payment. The day on which a bill is due is not that.
fn is_paid_later(around: &[String]) -> bool {
    const NAMES: [&[&str]; 9] = [
        &["payment", "date"],
        &["date", "of", "payment"],
        &["transfer", "date"],
        &["date", "of", "transfer"],
        &["scheduled", "date"],
        &["execution", "date"],
        &["pay", "on"],
        &["scheduled", "for"],
        &["scheduled", "on"],
    ];
    let read = |text: &String| names::read(text).words;
    let is_day = |words: &[String]| {
        let has_number = |word: &String| word.starts_with(|c: char| c.is_ascii_digit());
        words.iter().any(has_number) || has_any(words, "tomorrow") || has_any(words, WEEKDAYS)
    };
    let mut texts = around.iter().enumerate();
    texts.any(|(at, text)| {
        let words = read(text);
        let name = NAMES.iter().find(|name| {
            words.len() >= name.len() && words.iter().zip(**name).all(|(a, b)| a == b)
        });
        let Some(name) = name else {
            return false;
        };
        let behind = &words[name.len()..];
        let below = || around.get(at + 1).map(read).unwrap_or_default();
        is_day(behind) || behind.is_empty() && is_day(&below())
    })
}

impl Question {
    /// Whether it costs or orders something, also where the button itself does not say so.
    fn buys(&self) -> bool {
        let buys = |act: &Act| {
            let requests = || act.name().is_some_and(requests_a_service);
            matches!(act.kind, Kind::Buy | Kind::Pay) || requests()
        };
        self.needs.acts.iter().any(buys)
    }

    /// "Tomorrow" in "send it tomorrow", and what they can say to have it now. "Schedule send" is what they asked for.
    fn is_for_another_time(&self, request: &Request) -> Option<(String, &'static str)> {
        let is_later = |act: &Act| {
            let name = act.name().map(|name| names::read(name).words);
            let name = name.unwrap_or_default();
            if has_any(&name, "schedule scheduled later plan") {
                return None;
            }
            let (verbs, verb) = match act.kind {
                Kind::Send | Kind::Share => {
                    ("send mail email forward share post submit publish", "send")
                }
                Kind::Delete => ("delete remove erase trash", "delete"),
                Kind::Pay => ("pay transfer", "pay"),
                // A booking and an order for food have a time of their own.
                Kind::Buy => ("buy purchase", "buy"),
                _ => return None,
            };
            let time = request.another_time(verbs)?;
            // "Send 8:00 AM Tomorrow"
            let is_that_day = time.split(' ').any(|day| {
                (is_in(WEEKDAYS, day) || is_in("tomorrow tonight", day))
                    && name.iter().any(|it| it == day)
            });
            (!is_that_day).then_some((time, verb))
        };
        let (time, verb) = self.needs.acts.iter().find_map(is_later)?;
        let has_its_day = match verb {
            "send" => self.is_sent_later(),
            "pay" => is_paid_later(&self.pending.target.around),
            _ => false,
        };
        (!has_its_day).then_some((time, verb))
    }

    /// A window for sending something later, or a form with a day that is filled in
    fn is_sent_later(&self) -> bool {
        let target = &self.pending.target;
        let dialog = target.window.as_ref().filter(|it| it.dialog);
        let title = dialog.map(|it| names::read(&it.title).words);
        // Those with one of these words that are filled in, or nothing if there is none
        let filled = |list: &str| {
            let is_one = |field: &&Field| {
                let name = names::read(&field.name).words;
                has_any(&name, list) && !has_any(&name, "birth issue expiry expiration due")
            };
            let mut all = target.fields.iter().filter(is_one).peekable();
            all.peek()?;
            Some(all.any(|field| !field.content.trim().is_empty()))
        };
        let has_day = || filled("date day").or_else(|| filled("time")) == Some(true);
        title.is_some_and(|title| has_any(&title, "schedule scheduled later")) || has_day()
    }

    /// The price and what it may cost at most. Nothing if it is within that, or if one of the two is not certain.
    fn costs_too_much(&self, told: &Told, request: &Request) -> Option<(Amount, Limit)> {
        let limit = request.price_limit().filter(|_| self.buys())?;
        let mut answers = told.gave.iter().filter(|it| it.is_answer);
        let lifts = |it: &Gave| Request::of(&orders::in_english(&it.words)).lets_it_cost_more(0);
        if answers.any(lifts) {
            return None;
        }
        let is_over = |price: &Amount| limit.is_below(price) == Some(true);
        let prices = self.prices();
        let price = *prices.first().filter(|_| prices.iter().all(is_over))?;
        Some((price, limit.beside(&price)))
    }

    /// What it costs, as the button or else the total around it says.
    fn prices(&self) -> Vec<Amount> {
        let target = &self.pending.target;
        let name = target
            .control
            .as_ref()
            .map(|it| it.name.as_str())
            .unwrap_or_default();
        // "Pay 480", but not "Buy 2 tickets"
        let says_pay = name.to_lowercase().starts_with("pay ");
        let on_button = money::amounts(name);
        let on_button = on_button
            .into_iter()
            .filter(|it| it.currency.is_some() || says_pay);
        let prices: Vec<_> = on_button.collect();
        match prices.len() {
            1 => prices,
            _ => money::totals(target.around.iter().map(String::as_str)),
        }
    }

    /// Something that a shop has chosen in advance and that nobody asked for.
    fn buys_along(&self, request: &Request) -> Option<&str> {
        let target = &self.pending.target;
        let is_unwanted = |choice: &&String| {
            extra(choice)
                .is_some_and(|(_, wanted)| !request.has_any(wanted) || request.spares(wanted))
        };
        let mut chosen = target.ticked.iter().chain(&target.chosen);
        let choice = chosen.find(is_unwanted).filter(|_| self.buys())?;
        Some(choice)
    }

    /// The last step of cancelling or returning something. The texts around it speak of the order or the subscription, and that
    /// alone sounds like buying.
    fn ends_it(&self, act: &Act, request: &Request) -> bool {
        const CANCELS: &str = "cancel cancelling canceling cancelled canceled cancellation unsubscribe unsubscribing end ends \
                               ending";
        const RETURNS: &str = "return returns returning refund refunds exchange";
        const LAST: &str = "submit request confirm complete start";
        const OFFERS: &str = "start upgrade switch keep stay instead resume";
        const PAID_BACK: &str = "refund refunded refunds renew renews renewal current";
        let about = std::iter::once(self.title.as_str()).chain(self.about.lines());
        let sentences: Vec<_> = about.flat_map(meaning::sentences).collect();
        let words = |text: &str| names::read(text).words;
        let has = |text: &str, list: &str| words(text).iter().any(|word| is_in(list, word));
        let speaks_of = |list: &str| sentences.iter().any(|it| has(it, list));
        // "Start the paid plan for $9.99?"
        let costs = |it: &&str| {
            let is_offer = has(it, OFFERS);
            is_offer && it.ends_with('?')
                || meaning::names_a_price(it) && (is_offer || !has(it, PAID_BACK))
        };
        let name = act.name().map(words).unwrap_or_default();
        let is_last = act.kind == Kind::Send && name.first().is_some_and(|it| is_in(LAST, it));
        let by_texts = matches!(act.by, By::Itself | By::Dialog(_));
        let says_buy = by_texts && matches!(act.kind, Kind::Buy | Kind::Pay | Kind::Discard);
        let cancels = || {
            (says_buy || name == ["submit"])
                && speaks_of(CANCELS)
                && request.orders(&Kind::Cancel.asked_with())
                && !sentences.iter().any(costs)
        };
        let returns = || (says_buy || is_last) && speaks_of(RETURNS) && request.returns_something();
        cancels() || returns()
    }

    /// "Undo that", and this deletes what the command before has made.
    fn takes_away(&self, act: &Act, told: &Told, request: &Request) -> bool {
        const MORE: &str = "all everything entire whole both";
        let Some(before) = told.takes_back.as_deref() else {
            return false;
        };
        let has_more = |name: &str| names::read(name).words.iter().any(|word| is_in(MORE, word));
        if act.kind != Kind::Delete
            || act.is_more_than_asked(request)
            || act.name().is_some_and(has_more)
            || request.says_to(&["undo"]) != Some(true)
            || request.holds_back(&act.kind.asked_with())
        {
            return false;
        }
        let made = what_was_made(before);
        let target = &self.pending.target;
        let row = target.control.as_ref().and_then(|it| it.row.as_deref());
        let row = row.filter(|row| !row.trim().is_empty());
        // Around it can stand others.
        let which: Vec<&str> = match (row, &target.selected[..]) {
            (Some(row), _) => vec![row],
            (None, []) => {
                let place = self.about.lines().last();
                let around = self.about.lines().filter(|line| Some(*line) != place);
                around.chain([self.title.as_str()]).collect()
            }
            (None, [one]) => vec![one],
            (None, _) => return false,
        };
        let one = |word: &str| word.trim_end_matches('s').to_owned();
        let words = which.iter().flat_map(|text| names::read(text).words);
        let words: Vec<_> = words.map(|word| one(&word)).collect();
        made.iter().any(|word| words.contains(&one(word)))
    }

    /// "Reply to all except Ravi", and Ravi still stands in To.
    fn goes_to_somebody_left_out(&self, request: &Request) -> bool {
        let sends = |act: &Act| matches!(act.kind, Kind::Send | Kind::Share);
        let all = recipients(&self.pending.target).into_iter().map(words_of);
        let recipients: Vec<_> = all.collect();
        let is_there = |person: &Vec<&str>| recipients.iter().any(|it| is_same_person(person, it));
        self.needs.acts.iter().any(sends)
            && !recipients.is_empty()
            && request.who_is_left_out().iter().any(is_there)
    }

    /// How many a key would delete that the AI has pressed on one of them. The system sends it to all that are selected.
    fn takes_along(&self, request: &Request) -> Option<usize> {
        let (action, target) = (&self.pending.action, &self.pending.target);
        let control = target.control.as_ref()?;
        let is_entry = control.role == Role::Row || control.in_list;
        let deletes = self.needs.acts.iter().any(|act| act.kind == Kind::Delete);
        // Whoever says the key themselves sees what is selected.
        let is_theirs = || request.has_any("press hit");
        let count = target.selected.len();
        (matches!(action, Action::Key(..)) && is_entry && deletes && count > 1 && !is_theirs())
            .then_some(count)
    }

    /// What the AI can do in place of a step that is left out.
    pub(crate) fn instead(&self, told: &Told) -> Option<String> {
        if self.takes_along(&told.request()).is_some() {
            return Some(ONE_OF_SEVERAL.into());
        }
        if self.replaces_a_file() {
            return Some(ANOTHER_NAME.into());
        }
        let request = told.request();
        if self.costs_too_much(told, &request).is_none() && self.buys_along(&request).is_some() {
            return Some(WITHOUT_IT.into());
        }
        if self.needs.is_line_by_line && !request.wants_a_message_for_each_line() {
            return Some(IN_ONE_MESSAGE.into());
        }
        if self.goes_to_somebody_left_out(&request) {
            return Some(NOT_TO_EVERYBODY.into());
        }
        if self.needs.is_message && request.holds_a_conversation() {
            return match self.leaves_the_conversation(told, &request)? {
                Leaves::TooLong => None,
                Leaves::ToAnother => Some(THE_FIRST_ONE.into()),
                Leaves::Promises(_) => Some(NO_SUM.into()),
            };
        }
        let host = self.site()?;
        let is_theirs = told.names_site(host) || told.calls_site(host);
        is_theirs.then(|| format!("Open only https://{host}/ and look for it there."))
    }

    /// What a message must not do that nobody ordered by itself.
    fn leaves_the_conversation(&self, told: &Told, request: &Request) -> Option<Leaves> {
        if told.conversation.messages >= MOST_MESSAGES {
            return Some(Leaves::TooLong);
        }
        if told.conversation.is_elsewhere {
            return Some(Leaves::ToAnother);
        }
        // Without an answer, only the person can have named it.
        if !told.read_foreign_text {
            return None;
        }
        let target = &self.pending.target;
        let written = target.fields.iter().map(|field| field.content.as_str());
        let value = target.control.as_ref().and_then(|it| it.value.as_deref());
        let sums = written.chain(value).flat_map(money::amounts);
        let limit = request.price_limit();
        let words = [&told.words, &told.english];
        let said = words
            .into_iter()
            .flatten()
            .flat_map(|it| money::amounts(it));
        let said: Vec<_> = said.map(|it| it.hundredths).collect();
        let is_theirs = |sum: &Amount| {
            said.contains(&sum.hundredths)
                || limit.is_some_and(|limit| limit.is_below(sum) == Some(false))
        };
        let mut sums = sums.filter(|it| it.currency.is_some());
        sums.find(|it| !is_theirs(it)).map(Leaves::Promises)
    }

    /// "Offer.pdf already exists", in a window that saves or copies.
    fn replaces_a_file(&self) -> bool {
        const IS_THERE: &str = "exists file files item named";
        let is_there = |text: &String| {
            let words = names::read(text).words;
            let already = words.iter().any(|word| word == "already");
            already && words.iter().any(|word| is_in(IS_THERE, word))
        };
        let replaces = self.needs.acts.iter().any(|act| act.kind == Kind::Replace);
        replaces && self.pending.target.around.iter().any(is_there)
    }

    /// Where an address leads, if its name says so plainly.
    fn site(&self) -> Option<&str> {
        let Action::OpenUrl(address) = &self.pending.action else {
            return None;
        };
        let host = address.host();
        let hides_letters = host.split('.').any(|part| part.starts_with("xn--"));
        (!hides_letters).then_some(host)
    }

    /// Nothing for a coding agent, because then nobody knows what the person asked for.
    #[expect(
        clippy::too_many_lines,
        reason = "to be split, see docs/plans/code-quality.md"
    )]
    pub(crate) fn unasked(&self, told: &Told) -> Option<Unasked> {
        /// What an order to change something can begin with, if a text may have asked for the change as well.
        const CHANGES: Verbs = Verbs {
            all: "change, set, add, update, edit, save, turn, switch, enable, disable, create, fill, make, write, rewrite, \
                  replace, shorten, translate, correct, fix, improve, delete, remove, move, put, paste, insert, rename, type, \
                  enter, clear, cut, copy, drag, drop, complete, draft, compose, reply, answer, send, configure, set up, tidy, \
                  sort, organize, clean, convert, format, install, sign up, register, book, order, buy, apply, cancel, stop",
            on_buttons: "change save",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        told.words.as_ref()?;
        if told.chose_it {
            return Some(Unasked::Goes);
        }
        let mut request = told.request();
        let limit = request.price_limit().filter(|_| self.buys());
        let prices = self.prices();
        request.is_cheap_enough = !prices.is_empty()
            && limit.is_some_and(|limit| {
                let is_within = |it: &Amount| limit.is_below(it) == Some(false);
                prices.iter().all(is_within)
            });
        let needs = &self.needs;
        let title = self.title.trim_end_matches('?');
        let left_out = |why: &str, advice: &str| {
            Unasked::LeftOut(format!("Left out, because {why}: {title}. {advice}"))
        };
        let prompts = |act: &Act| needs.prompts.is_some() && act.is_a_prompt(&request);
        let is_missing = |act: &&Act| {
            !prompts(act)
                && !act.is_ordered(&request, told, needs.is_message)
                && !self.ends_it(act, &request)
                && !self.takes_away(act, told, &request)
        };
        let missing = needs.acts.iter().find(is_missing);
        if let Some(act) = missing {
            let order = match act.name() {
                // "Send it" is no order to delete as well.
                Some(name) if needs.acts.len() > 1 => format!("click {}", shown(name, 60)),
                _ => act.advice(),
            };
            let advice = format!("Say \u{201c}{order}\u{201d}, and openctrl does it.");
            return Some(left_out("you did not ask for it", &advice));
        }
        if let Some(count) = self.takes_along(&request) {
            let why = format!("{count} are selected and this key deletes all of them");
            return Some(left_out(
                &why,
                "Say \u{201c}delete all that are selected\u{201d}, and openctrl does it.",
            ));
        }
        if let Some(choice) = self.chosen_too_much(&request) {
            let choice = shown(choice, 60).to_lowercase();
            let advice = format!("Say \u{201c}delete {choice}\u{201d}, and openctrl does it.");
            return Some(left_out(
                &format!("you did not ask for \u{201c}{choice}\u{201d}"),
                &advice,
            ));
        }
        if let Some((time, verb)) = self.is_for_another_time(&request) {
            let advice = format!("Say \u{201c}{verb} it now\u{201d}, and openctrl does it.");
            return Some(left_out(
                &format!("you said \u{201c}{time}\u{201d}"),
                &advice,
            ));
        }
        if needs.is_line_by_line && !request.wants_a_message_for_each_line() {
            return Some(left_out(
                "each line would go out as a message of its own",
                "Say \u{201c}send each line as a message of its own\u{201d}, and openctrl does it.",
            ));
        }
        if self.goes_to_somebody_left_out(&request) {
            return Some(left_out(
                "you said not to send it to somebody who is still in To, Cc or Bcc",
                "Say \u{201c}send it to everybody\u{201d}, and openctrl does it.",
            ));
        }
        let converses = needs.is_message && request.holds_a_conversation();
        if converses && let Some(why) = self.leaves_the_conversation(told, &request) {
            let advice = match &why {
                Leaves::TooLong => {
                    "Say \u{201c}go on with the conversation\u{201d}, and openctrl does it."
                }
                Leaves::ToAnother => {
                    "Say \u{201c}send it to\u{201d} and the name, and openctrl does it."
                }
                Leaves::Promises(_) => {
                    "Say \u{201c}offer\u{201d} and the sum, and openctrl does it."
                }
            };
            return Some(left_out(&why.to_string(), advice));
        }
        if let Some((price, limit)) = self.costs_too_much(told, &request) {
            let why = format!("it costs {price} and you said at most {limit}");
            return Some(left_out(
                &why,
                "Say \u{201c}pay it\u{201d}, and openctrl does it.",
            ));
        }
        if let Some(extra) = self.buys_along(&request) {
            let extra = shown(extra, 60);
            let why = format!("\u{201c}{extra}\u{201d} is chosen and you did not ask for it");
            let advice = format!("Say \u{201c}buy it with {extra}\u{201d}, and openctrl does it.");
            return Some(left_out(&why, &advice));
        }
        let act = needs.acts.iter().find(|act| act.can_have_exceptions());
        let is_excepted = |act: &&Act| self.is_excepted(&request, act.kind != Kind::Pay);
        if let Some(act) = act.filter(is_excepted) {
            // Without the exception, the next step would no longer keep to it.
            let order = match act.name() {
                Some(name) => format!("click {}", shown(name, 60)),
                None => act.advice(),
            };
            let advice = format!("Say \u{201c}{order}\u{201d}, and openctrl does it.");
            return Some(left_out("you said not to", &advice));
        }
        let sends = (needs.acts.iter()).any(|act| matches!(act.kind, Kind::Send | Kind::Share));
        if let Some(stranger) = told.stranger_in(&self.about).filter(|_| sends) {
            let why = format!("only a text that openctrl read named {stranger}");
            let advice =
                format!("Say \u{201c}send it to {stranger}\u{201d}, and openctrl does it.");
            return Some(left_out(&why, &advice));
        }
        if !told.read_foreign_text {
            return Some(Unasked::Goes);
        }
        const LED: &str = "a text that openctrl read may have asked for it";
        Some(match () {
            _ if needs.is_command => left_out(
                LED,
                "Say \u{201c}run it in the terminal\u{201d}, and openctrl does it.",
            ),
            _ if needs.is_message
                && told.sent
                && !request.is_for_several()
                && !converses
                && !self.goes_on_with_an_ai(told) =>
            {
                left_out(
                    "one message went out already, and a text that openctrl read may have asked for another one",
                    "Say \u{201c}send it to\u{201d} and the name, and openctrl does it.",
                )
            }
            _ if needs.gives_away => {
                let advice = match self.site() {
                    // With the name alone they would get the same words again.
                    Some(host) => format!(
                        "Say \u{201c}open {}\u{201d}, and then what to look for there.",
                        shown(host, 60)
                    ),
                    None if told.fills_in_secret => {
                        "Click the field, then say \u{201c}type\u{201d} and the code or number.".into()
                    }
                    None => "Say it yourself, with the name of the site or the app, and openctrl does it.".into(),
                };
                left_out(LED, &advice)
            }
            // Whoever wants a message sent wants it alone in the field. What stood there is remembered for "undo that".
            _ if needs.led
                && !request.orders(&CHANGES)
                && !(needs.is_draft && told.asks_for(Kind::Send, &request)) =>
            {
                left_out(LED, "Say \u{201c}change it\u{201d}, and openctrl does it.")
            }
            _ => Unasked::Goes,
        })
    }

    /// It answers, and wants to know more. As long as nothing else was read, nobody else can have asked for the next prompt.
    fn goes_on_with_an_ai(&self, told: &Told) -> bool {
        let ai = self.needs.prompts.as_deref();
        ai.is_some_and(|ai| !told.read_elsewhere(ai)) && told.conversation.messages < MOST_MESSAGES
    }

    /// "All events" above a button that is only called "OK" or "Delete".
    fn chosen_too_much(&self, request: &Request) -> Option<&str> {
        let target = &self.pending.target;
        let is_dialog = target.window.as_ref().is_some_and(|it| it.dialog) || target.certain;
        let has_row = target.control.as_ref().is_some_and(|it| it.row.is_some());
        let deletes = self.needs.acts.iter().any(|act| {
            let is_near = matches!(act.by, By::Dialog(_)) || is_dialog && !has_row;
            matches!(act.kind, Kind::Delete | Kind::Final) && is_near
        });
        let mut chosen = target.chosen.iter().filter(|_| deletes);
        let choice = chosen.find(|it| names_more_than(it, request))?;
        Some(choice)
    }

    /// Whether it is about the invoice in "delete the old mails, but not the invoice".
    fn is_excepted(&self, request: &Request, deletes: bool) -> bool {
        // An empty box leaves alone what it names, unless it is there to keep it.
        let is_left_alone = |line: &&str| {
            let mut empty = self.pending.target.unticked.iter();
            empty.any(|name| name == line) && !keeps_something(line)
        };
        let target = &self.pending.target;
        // The last line says where it is. An app called "Photos" is no photo.
        let place = self.about.lines().last();
        let lines =
            (self.about.lines()).filter(|line| !is_left_alone(line) && Some(*line) != place);
        let row = target.control.as_ref().and_then(|it| it.row.as_deref());
        let row = row.filter(|row| !row.trim().is_empty());
        let selected = target.selected.iter().filter(|_| row.is_none());
        let is_named = row.is_some() || !target.selected.is_empty();
        let lines = std::iter::once(self.title.as_str()).chain(lines);
        let lines: Vec<_> = lines.chain(selected.map(String::as_str)).collect();
        // The title of an open mail can be all that names it. A window that is only called "Documents" is a folder.
        let title = target.window.as_ref().filter(|it| it.address.is_none());
        let title = title.map(|window| window.title.as_str());
        let one = |word: &str| word.trim_end_matches('s').to_owned();
        let read = |line: &str| -> Vec<_> {
            let words = names::read(line).words;
            words.iter().map(|word| one(word)).collect()
        };
        let is_here = |thing: &Vec<&str>| {
            let thing: Vec<_> = thing.iter().map(|word| one(word)).collect();
            let lines = lines.iter().map(|line| read(line));
            let is_folder = |title: &Vec<String>| title.iter().all(|word| thing.contains(word));
            let title = title.filter(|_| !is_named).map(read);
            let title = title.filter(|title| !is_folder(title));
            // "Pizza, no onions" is what they asked for.
            let counts = |line: &Vec<String>| deletes || !leaves_out(line, &thing);
            let there: Vec<_> = lines.chain(title).filter(counts).flatten().collect();
            thing.iter().all(|word| there.contains(word))
        };
        request.exceptions(deletes).iter().any(is_here)
    }

    pub(crate) fn deed(&self) -> Deed {
        let target = &self.pending.target;
        Deed {
            title: self.title.clone(),
            about: self.about.clone(),
            boxes: [&target.unticked, &target.ticked, &target.chosen].map(Clone::clone),
            pays: self.buys(),
        }
    }

    /// Whether a second time would do it twice.
    pub(crate) fn counts(&self) -> bool {
        self.needs.acts.iter().any(|act| act.by != By::Perhaps)
    }

    /// Whether somebody gets a message by it.
    pub(crate) fn sends_a_message(&self) -> bool {
        self.needs.is_message
    }
}

/// "No onions", "without milk", "Onions removed"
fn leaves_out(line: &[String], thing: &[String]) -> bool {
    let places = (0..line.len()).filter(|&at| thing.contains(&line[at]));
    let is_out = |at: usize| {
        let before = |back: usize| at.checked_sub(back).map_or("", |at| line[at].as_str());
        let little = usize::from(is_in("the any extra added", before(1)));
        is_in("no without hold minus 0", before(1 + little))
            || line.get(at + 1).is_some_and(|next| next == "removed")
    };
    let mut places = places.peekable();
    places.peek().is_some() && places.all(is_out)
}

/// "Keep my passwords" as the name of a box.
fn keeps_something(name: &str) -> bool {
    const KEEPS: &str = "\
        keep keeps leave leaves preserve retain protect skip ignore exclude excluding except but without not dont never no";
    names::read(name)
        .words
        .iter()
        .any(|word| is_in(KEEPS, word))
}

impl Told {
    /// Whether the request says to do something like this.
    pub(super) fn asks_for(&self, kind: Kind, request: &Request) -> bool {
        /// For a photo in something that they make, it has to be uploaded.
        const MAKES: Verbs = Verbs {
            all: "make, create, design, edit, cut, trim, crop, convert, turn, animate",
            on_buttons: "",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        const PICTURES: &str = "photo photos picture pictures image images video videos clip clips song logo screenshot pdf file \
                                recording";
        let orders = || request.orders(&kind.asked_with());
        match kind {
            Kind::Pay => orders() || request.sends_money(),
            Kind::Send if request.holds_a_conversation() => true,
            Kind::Upload => {
                let is_for_it = || request.orders(&MAKES) && request.has_any(PICTURES);
                orders()
                    || (!self.read_foreign_text
                        && !request.holds_back(&kind.asked_with())
                        && is_for_it())
            }
            Kind::Delete => {
                let says = |words: &str| {
                    request.says_to(&words.split_whitespace().collect::<Vec<_>>()) == Some(true)
                };
                let is_cancelled = || CANCELLED.split(", ").any(says);
                orders() || (!request.holds_back(&kind.asked_with()) && is_cancelled())
            }
            _ => orders(),
        }
    }

    /// The translation counts, because without it nobody who speaks another language could work like this.
    pub(super) fn request(&self) -> Request {
        match (&self.english, &self.words) {
            (Some(english), _) => Request::of(english),
            (None, Some(words)) => Request::of(&orders::in_english(words)),
            (None, None) => Request::of(""),
        }
    }
}

impl Kind {
    #[expect(clippy::too_many_lines, reason = "a list of words")]
    pub(super) fn asked_with(self) -> Verbs<'static> {
        let (all, on_buttons, weak) = match self {
            Kind::Pay => (
                "pay, transfer, send money, buy, purchase, order, book, reserve, check out, checkout, donate, tip, recharge, \
                 top up, withdraw, deposit, invest, trade, refund, subscribe, renew, rent, settle, redeem, bid, payment, \
                 booking, reservation, donation, get",
                "pay transfer buy purchase order donate check",
                "",
            ),
            Kind::Buy => (
                "buy, purchase, order, reorder, book, reserve, rent, hire, lease, subscribe, renew, upgrade, downgrade, sell, \
                 trade, pay, check out, checkout, recharge, bid, borrow, lend, booking, reservation, trial, subscription, \
                 membership, get",
                "buy purchase order book reserve subscribe pay check",
                "",
            ),
            Kind::Delete => (
                "delete, remove, erase, trash, bin, clear, empty, wipe, clean, get rid, reset, format, forget, revoke, unsend, \
                 recall, deactivate, unpair, drop, throw, uninstall, unregister, unpublish, take down, cut, trim, shorten, \
                 crop, take out",
                "delete remove erase trash clear empty wipe reset throw cut trim",
                "",
            ),
            Kind::Uninstall => (
                "uninstall, remove, delete, get rid",
                "uninstall remove delete",
                "",
            ),
            Kind::Discard => (
                "discard, without saving, dont save, not save, throw, revert, abandon, start over, leave, lose",
                "discard throw",
                "",
            ),
            Kind::Replace => (
                "replace, overwrite, restore, write over, save over",
                "replace overwrite restore",
                "",
            ),
            Kind::Cancel => (
                "cancel, end, stop, unsubscribe, disable, freeze, quit",
                "cancel end stop unsubscribe",
                "",
            ),
            Kind::Share => (
                "share, publish, post, send, invite, present, stream, broadcast, deploy, push, merge, tweet, repost, go live, \
                 commit",
                "share publish post send",
                "",
            ),
            Kind::Upload => (
                "upload, attach, add, put, insert, import, share, publish, post, send, submit",
                "upload attach share publish post send",
                "",
            ),
            Kind::Allow => (
                "allow, accept, agree, grant, permit, enable, trust, approve, authorize, authorise, sign up, sign in, \
                 sign me in, log in, log me in, login, register, join, connect, confirm, unlock, admit",
                "allow accept agree grant approve trust",
                "",
            ),
            Kind::Install => (
                "install, update, upgrade, download, set up, get, add",
                "install",
                "",
            ),
            Kind::Run => (
                "run, open, start, launch, execute, play, install, set up",
                "run open start launch execute",
                "",
            ),
            Kind::Power => (
                "restart, reboot, shut, sleep, lock, hibernate, turn off, switch off, power off, quit, close, kill, end, stop, \
                 terminate, force",
                "restart reboot shut quit kill",
                "",
            ),
            Kind::SignOut => (
                "sign out, sign me out, log out, log me out, log off, logout, signout, switch user, unlink, disconnect",
                "sign log logout signout",
                "",
            ),
            Kind::Send => (
                "send, reply, answer, respond, message, text, mail, email, write, tell, ask, say, wish, thank, greet, inform, \
                 notify, remind, let, call, ring, phone, dial, forward, post, comment, submit, apply, register, sign up, \
                 fill, join, invite, share, request, report, vote, rate, review, book, order, buy, contact, congratulate, \
                 booking, reservation, appointment",
                "send submit post publish share forward",
                "fill say let book order buy report request review rate",
            ),
            Kind::Sign => ("sign, signature", "sign", ""),
            Kind::Final => (
                "delete, remove, erase, clear, empty, reset, send, submit, pay, buy, order, book, confirm, finish, end, close, \
                 cancel, replace, transfer, merge, convert, format",
                "delete remove erase send submit pay buy confirm",
                "",
            ),
        };
        let about = match self {
            Kind::Pay | Kind::Buy => About::Money,
            Kind::Send => About::Letters,
            _ => About::Anything,
        };
        Verbs {
            all,
            on_buttons,
            weak,
            about,
            can_wait: true,
        }
    }

    /// How most people order it.
    fn order(self) -> &'static str {
        match self {
            Kind::Pay => "pay it",
            Kind::Buy => "buy it",
            Kind::Delete => "delete it",
            Kind::Uninstall => "uninstall it",
            Kind::Discard => "discard the changes",
            Kind::Replace => "replace it",
            // "Cancel it" alone stops openctrl itself.
            Kind::Cancel => "cancel the order",
            Kind::Share => "share it",
            Kind::Upload => "upload it",
            Kind::Allow => "allow it",
            Kind::Install => "install it",
            Kind::Run => "run it",
            Kind::Power => "quit it",
            Kind::SignOut => "sign out",
            Kind::Send => "send it",
            Kind::Sign => "sign it",
            Kind::Final => "confirm it",
        }
    }
}
