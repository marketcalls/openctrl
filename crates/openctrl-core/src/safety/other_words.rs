//! A button in another language. The lists of such words say what it does, and the question says it in English, with its name below
//! for whoever reads that language.

use super::decision::{self, Decision, ask, counts_as};
use super::foreign::{self, Found};
use super::judge::Judge;
use super::meaning::{self, Kind, Shape};
use super::names::{self, capital, shown};
use super::question::needs_yes;
use super::unasked::Act;
use crate::screen::Role;

impl Judge<'_> {
    pub fn not_english(&self, name: &str) -> Decision {
        let button = self.target.control.as_ref();
        let button = button.filter(|it| it.name == name);
        let shape = match button.map(|it| it.role) {
            Some(Role::Link) => Shape::Link,
            Some(
                Role::Row
                | Role::Cell
                | Role::Text
                | Role::Heading
                | Role::List
                | Role::Table
                | Role::Tab,
            ) => Shape::Title,
            _ => Shape::Button,
        };
        let around = self.around_it();
        let refuses = self.says_no_in_their_language(name);
        let asked = || {
            let why = "openctrl only understands English for certain.";
            let title = format!("Press \u{201c}{}\u{201d}?", shown(name, 40));
            ask(title, format!("{why}\n{}", self.about()), "Press", false)
        };
        match meaning::in_other_words(name, shape) {
            // Whoever says no gets nothing of what the dialog asks for, except that what is not saved is lost.
            _ if refuses
                && foreign::is_plain_no(name)
                && meaning::asks_to_save(around.iter().copied()) =>
            {
                self.does(Kind::Discard, None)
            }
            _ if refuses || self.is_the_cart(name) => asked(),
            Some(found) => self.if_warned(around, self.in_other_words(&found, name)),
            None => self.if_warned(around, asked()),
        }
    }

    fn around_it(&self) -> Vec<&str> {
        let button = self.target.control.as_ref();
        button.map_or_else(Vec::new, |it| self.texts_around(it))
    }

    /// "Nein" and "\u{930}\u{926}\u{94d}\u{926} \u{915}\u{930}\u{947}\u{902}", and "Blockieren" beside "Zulassen", because a site asks for a permission there.
    pub fn says_no_in_their_language(&self, name: &str) -> bool {
        let around = self.around_it();
        let sentences = around.iter().flat_map(|text| foreign::sentences(text));
        let found = foreign::find(&names::read(name));
        let blocks = found.is_some_and(|it| it.english == Some("block"));
        let allows = |text: &&str| {
            let name = names::read(text);
            let kind = foreign::find(&name).filter(|it| it.is_most_of(text));
            let kind = kind.and_then(|it| it.kind);
            kind.or_else(|| Some(meaning::risk(&name)?.kind)) == Some(Kind::Allow)
        };
        foreign::says_no(name, sentences.filter(|it| foreign::asks(it)))
            || blocks && self.asks_something() && around.iter().any(allows)
    }

    /// In Russian, the cart of a shop and the bin have one name.
    fn is_the_cart(&self, name: &str) -> bool {
        let is_here = foreign::puts_into_the_cart(name);
        let has_a_price = || {
            let mut texts = self.target.around.iter();
            texts.any(|text| meaning::names_a_price(text))
        };
        is_here
            && !self.among_messages()
            && self.target.selected.is_empty()
            && (self.in_browser() || has_a_price())
    }

    /// The list of such words says what it does.
    fn in_other_words(&self, found: &Found, name: &str) -> Decision {
        let Some(kind) = found.kind else {
            return Decision::Go;
        };
        let called = format!("The button is called \u{201c}{}\u{201d}.", shown(name, 40));
        let written = match kind {
            Kind::Send => self.goes_out(None),
            _ => Vec::new(),
        };
        let about = match written.is_empty() {
            true => self.about(),
            false => self.place(&written.join("\n")),
        };
        let about = format!("{about}\n{called}");
        let Some(english) = found.english else {
            let (title, verb, danger) = kind.plainly();
            let title = match written.is_empty() {
                true => title,
                false => "Send this message?",
            };
            let asked = ask(title.into(), about, verb, danger);
            return self.unless_they_said_so(found, Act::of(kind), asked);
        };
        let act = Act::named(kind, Some(english));
        let asked = needs_yes(act.clone(), Some(&capital(english)), None, about);
        self.unless_they_said_so(found, act, asked)
    }

    /// Only some orders are known in the languages of India, see `indian/orders.rs`. For the rest the request is read like the
    /// name of a button: "इसे ब्लॉक करो" orders "ब्लॉक करें". Then YOLO mode does it, and safe mode asks all the same.
    fn unless_they_said_so(&self, found: &Found, act: Act, asked: Decision) -> Decision {
        let own = self.told.words.as_deref();
        let own = own.filter(|_| self.told.english.is_none() && !found.is_in_a_list());
        match own.is_some_and(|words| found.is_ordered_by(words)) {
            true => {
                let kind = self.sensitive_act(&act);
                let asked = decision::orders_nothing(asked);
                kind.map_or(Decision::Go, |kind| counts_as(kind, asked))
            }
            false => decision::does(act, asked),
        }
    }
}
