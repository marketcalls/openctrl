//! Which questions safe mode puts before the person. There are four kinds: it sends, it pays, it deletes, or it changes who may
//! see or do something. Everything else goes as in YOLO mode, because whoever is asked about everything says yes without reading.

mod around;
mod cost;
mod same;
mod wording;

#[cfg(test)]
mod clicks;
#[cfg(test)]
mod tests;

use super::judge::Judge;
use super::meaning::Kind;
use super::names;
use super::ordered::is_in;
use super::unasked::{Act, Unasked};
use super::{Question, Rules, Told, Verdict};
use crate::action::Action;
use crate::screen::Role;
pub(crate) use same::Agreed;
pub use wording::Wording;

/// What makes a click one that safe mode asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sensitive {
    /// Somebody gets something: a message, a post, a file, a call.
    Sends,
    /// It costs something, orders something or moves money.
    Pays,
    /// Something is gone afterwards, also if it lies in the trash.
    Deletes,
    /// Who may see or do something, also a program.
    ChangesAccess,
}

impl Question {
    /// Nothing if safe mode does not ask about it. What the person said makes nothing less of it.
    pub fn sensitive(&self) -> Option<Sensitive> {
        self.sensitive_for(&Told::default())
    }

    /// Only one thing depends on what they said: what goes to an AI that they want to use is a question to it, and no message.
    pub(crate) fn sensitive_for(&self, told: &Told) -> Option<Sensitive> {
        let rules = Rules::default();
        let judge = self.judged_by(&rules, told);
        let needs = &self.needs;
        if needs.acts.iter().any(|act| act.kind == Kind::Upload) {
            return Some(Sensitive::Sends);
        }
        let their_ai = needs.prompts.is_some() || judge.their_ai().is_some();
        let prompts = |act: &&Act| their_ai && act.only_sends();
        let acts = needs.acts.iter().filter(|act| !prompts(act));
        let found = acts.filter_map(|act| judge.sensitive_act(act));
        let found = found.chain(needs.counts_as);
        let found = found.min_by_key(|kind| kind.seriousness()).or_else(|| {
            let says_it = !needs.acts.is_empty() || needs.only_opens;
            (!says_it).then(|| judge.what_is_around(self)).flatten()
        })?;
        match judge.takes_money() {
            true => Some(Sensitive::Pays),
            false => Some(found),
        }
    }

    fn judged_by<'a>(&'a self, rules: &'a Rules, told: &'a Told) -> Judge<'a> {
        Judge {
            rules,
            action: &self.pending.action,
            target: &self.pending.target,
            told,
        }
    }

    /// What becomes of the step in this mode. Nothing if the person has to be asked. `asks` is for safe mode.
    pub(crate) fn settled(&self, asks: bool, told: &Told) -> Option<Unasked> {
        match asks && self.sensitive_for(told).is_some() {
            true => None,
            false => Some(self.unasked(told)),
        }
    }
}

/// In safe mode an order is what the question is about, and not the answer to it. So this judges once more without the order.
pub(crate) fn asked_anyway(judge: impl Fn(&Told) -> Verdict, told: &Told) -> Option<Question> {
    match judge(&told.without_the_order()) {
        Verdict::Ask(question) => Some(question).filter(|it| it.settled(true, told).is_none()),
        _ => None,
    }
}

impl Told {
    /// As if the person had said nothing. That is not the same as a coding agent, for which every site asks. What they said yes to
    /// still counts.
    pub(crate) fn without_the_order(&self) -> Told {
        Told {
            words: Some(String::new()),
            agreed_sites: self.agreed_sites.clone(),
            agreed_keys: self.agreed_keys.clone(),
            around_a_sheet: self.around_a_sheet,
            agreed_to_delete: self.agreed_to_delete.clone(),
            canvas: self.canvas(),
            painted: self.painted.clone(),
            written_there: self.written_there.clone(),
            ..Told::default()
        }
    }
}

impl Sensitive {
    /// The lowest one names a step that does more than one of them.
    fn seriousness(self) -> u8 {
        match self {
            Sensitive::Pays => 0,
            Sensitive::Deletes => 1,
            Sensitive::ChangesAccess => 2,
            Sensitive::Sends => 3,
        }
    }
}

impl Judge<'_> {
    pub(super) fn sensitive_act(&self, act: &Act) -> Option<Sensitive> {
        use Sensitive::{ChangesAccess, Deletes, Pays, Sends};
        let name = act.name().map(names::read).unwrap_or_default();
        let words = name.words.as_slice();
        match act.kind {
            // The page that it opens has the last step.
            Kind::Pay | Kind::Buy if self.only_goes_to_the_checkout(words) => None,
            Kind::Buy
                if self
                    .target
                    .control
                    .as_ref()
                    .is_some_and(|it| self.is_a_fare(it)) =>
            {
                None
            }
            Kind::Pay | Kind::Buy => Some(Pays),
            Kind::Discard if self.leaves_a_call(words) => None,
            // "Remove access" shuts somebody out.
            Kind::Delete if has(words, "access permission permissions") => Some(ChangesAccess),
            // "Open garage" lets somebody in, and nothing is gone.
            Kind::Final if has(words, "garage gate door doors alarm") => Some(ChangesAccess),
            Kind::Delete | Kind::Uninstall | Kind::Discard | Kind::Cancel | Kind::Final => {
                Some(Deletes)
            }
            Kind::Replace => (!self.keeps_what_was_there(words)).then_some(Deletes),
            // The list that it opens has the last step.
            Kind::Share if act.is_a_way_out() && !self.in_dialog() => None,
            Kind::Share | Kind::Send | Kind::Sign if self.only_opens_a_dialog() => None,
            // To the people in the room. In a call everybody there sees the screen.
            Kind::Share if words == ["present"] && !self.is_in_a_call() => None,
            Kind::Share | Kind::Upload | Kind::Sign => Some(Sends),
            // It shows others nothing.
            Kind::Allow if words.starts_with(&["start".into(), "recording".into()]) => None,
            Kind::Allow | Kind::Install | Kind::Inside | Kind::SignOut => Some(ChangesAccess),
            // "Run" in an editor is what the person works on. A file that starts something can be from anybody.
            Kind::Run
                if has(
                    words,
                    "trade order swap transfer payment payments bid payroll",
                ) =>
            {
                Some(Pays)
            }
            Kind::Run if has(words, "administrator admin root elevated") => Some(ChangesAccess),
            Kind::Run => act.is_about_a_program().then_some(ChangesAccess),
            Kind::Power if words.starts_with(&["log".into(), "out".into()]) => Some(ChangesAccess),
            Kind::Power => self.ends_by_force(words).then_some(Deletes),
            Kind::Send => self.sensitive_message(act, words),
        }
    }

    fn sensitive_message(&self, act: &Act, words: &[String]) -> Option<Sensitive> {
        /// Also of somebody else
        const ACCOUNTS: &str = "signup register create ban kick block";
        let first = words.first().map(String::as_str).unwrap_or_default();
        match () {
            _ if self.leaves_a_call(words) || self.only_opens_an_answer(words) => None,
            // A field there takes the name of a file or a folder.
            _ if words.is_empty() && self.in_files() => None,
            // The Return key in a text. Among messages it sends, elsewhere it most likely begins a line.
            _ if act.is_only_possible() => self.among_messages().then_some(Sensitive::Sends),
            _ if is_in(ACCOUNTS, first) || words.starts_with(&["sign".into(), "up".into()]) => {
                Some(Sensitive::ChangesAccess)
            }
            _ => Some(Sensitive::Sends),
        }
    }

    /// "Proceed to checkout", and "Checkout" below the basket. Where a card is named already, the same button may take the money.
    fn only_goes_to_the_checkout(&self, words: &[String]) -> bool {
        const THERE: &str = "checkout check out payment to the my secure now";
        const TAKES_IT: [&str; 7] = [
            "card number",
            "card ending",
            "cvv",
            "cvc",
            "by placing",
            "by paying",
            "will be charged",
        ];
        let goes = |words: &[String]| match words {
            [first, to, ..] => is_in("go proceed continue", first) && to == "to",
            _ => false,
        };
        let title = self.target.window.as_ref().map(|it| it.title.as_str());
        let texts = || self.target.around.iter().map(String::as_str).chain(title);
        let in_the_basket =
            || texts().any(|it| has(&names::read(it).words, "basket cart bag trolley"));
        let way = match goes(words) {
            true => &words[1..],
            false if in_the_basket() => words,
            false => return false,
        };
        let takes_it = |text: &str| {
            let text = text.to_lowercase();
            TAKES_IT.iter().any(|it| text.contains(it))
        };
        way.iter().all(|word| is_in(THERE, word)) && !texts().any(takes_it)
    }

    /// A menu item with dots behind it asks for more before it does anything. That it deletes is asked about all the same, because
    /// some apps do that at once.
    fn only_opens_a_dialog(&self) -> bool {
        let item = self.target.control.as_ref();
        let item = item.filter(|it| it.role == Role::MenuItem);
        let name = match self.action {
            Action::Menu(path) => path.last().map(String::as_str),
            Action::Key(..) => self.target.menu_item.last().map(String::as_str),
            _ => item.map(|it| it.name.as_str()),
        };
        name.is_some_and(|it| {
            let it = it.trim_end();
            it.ends_with('\u{2026}') || it.ends_with("...")
        })
    }

    fn is_in_a_call(&self) -> bool {
        const CALLS: &str = "call calls meeting leave participants";
        let window = self.target.window.iter().map(|it| it.title.as_str());
        let around = self.target.around.iter().map(String::as_str);
        let app = std::iter::once(self.target.app.name.as_str());
        let mut texts = around.chain(window).chain(app);
        texts.any(|it| has(&names::read(it).words, CALLS))
    }

    /// Hanging up and answering reach nobody who is not there already.
    fn leaves_a_call(&self, words: &[String]) -> bool {
        const ALONE: [&str; 10] = [
            "hang up",
            "hangup",
            "end call",
            "leave call",
            "leave meeting",
            "answer",
            "answer call",
            "accept call",
            "decline call",
            "reject call",
        ];
        const IN_A_CALL: [&str; 5] = ["leave", "end", "accept", "decline", "reject"];
        const CALLS: &str = "call calls calling meeting ringing incoming";
        let name = words.join(" ");
        if ALONE.contains(&name.as_str()) {
            return true;
        }
        let button = self.target.control.iter().map(|it| it.name.as_str());
        let window = self.target.window.iter().map(|it| it.title.as_str());
        let around = self.target.around.iter().map(String::as_str);
        let around: Vec<_> = around
            .chain(window)
            .filter(|text| !button.clone().any(|name| name == *text))
            .collect();
        let speaks_of = |list: &str| {
            let words = around.iter().flat_map(|text| names::read(text).words);
            words.into_iter().any(|word| is_in(list, &word))
        };
        IN_A_CALL.contains(&name.as_str())
            && speaks_of(CALLS)
            && !speaks_of("everyone everybody all changes unsaved saved lose invitation invite")
    }

    /// "Reply" while nothing is written yet.
    fn only_opens_an_answer(&self, words: &[String]) -> bool {
        const OPENS: [&str; 7] = [
            "reply",
            "reply all",
            "forward",
            "comment",
            "add comment",
            "respond",
            "chat",
        ];
        OPENS.contains(&words.join(" ").as_str()) && self.target.complete && !self.is_written()
    }

    /// Words in a text, which can be taken back, and what comes out of the trash again. What replaces a file is something else.
    fn keeps_what_was_there(&self, words: &[String]) -> bool {
        const TEXT: &str = "replace all occurrences next this and find";
        const TRASH: &str = "trash bin deleted";
        let speaks_of = |list: &str, texts: &[&str]| {
            let words = texts.iter().flat_map(|text| names::read(text).words);
            words.into_iter().any(|word| is_in(list, &word))
        };
        let fields: Vec<_> = self
            .target
            .fields
            .iter()
            .map(|it| it.name.as_str())
            .collect();
        let around: Vec<_> = self.target.around.iter().map(String::as_str).collect();
        let title = self.target.window.as_ref().map(|it| it.title.as_str());
        let title: Vec<_> = title.into_iter().collect();
        let in_a_text = words.iter().all(|word| is_in(TEXT, word))
            && (words.len() > 1 || speaks_of("find replace search", &fields))
            && !speaks_of("exists already", &around);
        let out_of_the_trash = words.first().is_some_and(|first| first == "restore")
            && speaks_of(TRASH, &title)
            && !self.in_dialog();
        in_a_text || out_of_the_trash
    }

    /// Without asking the app, so what is not saved there is lost. A menu item with dots behind it only shows a list.
    fn ends_by_force(&self, words: &[String]) -> bool {
        const FORCES: &str = "force kill terminate";
        let menu = match self.action {
            Action::Menu(path) => path.last(),
            _ => None,
        };
        let shows_a_list = menu.is_some_and(|it| it.trim_end().ends_with(['\u{2026}', '.']));
        let ends = words.first().is_some_and(|first| first == "end") && words.len() > 1;
        matches!(self.action, Action::EndApp(_))
            || !shows_a_list && (ends || words.iter().any(|word| is_in(FORCES, word)))
    }
}

fn has(words: &[String], list: &str) -> bool {
    words.iter().any(|word| is_in(list, word))
}
