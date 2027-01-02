//! What a person picks or opens, although its name sounds like an order: "Economy ₹4,500" and "Report 2024.pdf".
//!
//! Whoever wants to be asked still is. For everybody else their words have to say that they want to pick or see it.

use super::judge::Judge;
use super::known;
use super::meaning::{self, Kind, Risk};
use super::names::{self, Name};
use super::ordered::{About, Verbs, is_in};
use super::question::has_ending;
use super::unasked::costs_again;
use crate::screen::{Control, Role};

const MONEY: &str = "$\u{a3}\u{20ac}\u{a5}\u{20b9}\u{20a9}\u{20bd}\u{20ba}\u{20ab}\u{20aa}\u{20bf}";

impl Judge<'_> {
    /// A seat, a day or a size with its price beside it. Something else takes the money afterwards.
    pub(super) fn only_chooses(&self, control: &Control) -> bool {
        const CHOOSES: Verbs = Verbs {
            all: "choose, select, pick, take, switch, fly, travel",
            on_buttons: "choose select",
            weak: "",
            about: About::Anything,
            can_wait: true,
        };
        let rest = without_price(&control.name);
        let words = names::read(&rest).words;
        let texts = || self.target.around.iter().map(String::as_str);
        let is_named = || {
            !rest.contains(char::is_numeric)
                && !costs_again(&words)
                && self.told.names(&rest)
                && self.told.request().orders(&CHOOSES)
        };
        let is_choice = control.role == Role::RadioButton
            || !words.is_empty()
                && (goes_into_the_cart(&words)
                    || is_seat(&rest)
                    || known::is_date(&rest, texts())
                    || known::is_time(&rest)
                    || known::is_choice_of_a_thing(&rest)
                    || is_named());
        is_choice && !meaning::hint(texts()).is_some_and(|hint| hint.warns)
    }

    /// One of several trains, rooms or plans, or a tip. What has to be paid in all stands on another page, with the card. Only for
    /// safe mode: in YOLO mode a price still needs an order.
    pub(super) fn is_a_fare(&self, control: &Control) -> bool {
        const FARES: &str = "fare fares ticket tickets train trains flight flights bus buses ferry departure departures seat seats plan \
                             plans tip tips room rooms hotel hotels night economy";
        let window = self.target.window.as_ref();
        let address = window.and_then(|it| it.address.as_ref()?.as_ref().ok());
        let window = window.map(|it| it.title.as_str());
        let window = window.into_iter().chain(address.map(String::as_str));
        let around = self.texts_around(control);
        let texts = || around.iter().copied();
        let mut all = texts().chain(window).chain([control.name.as_str()]);
        let speaks_of_it = all.any(|it| names::read(it).words.iter().any(|it| is_in(FARES, it)));
        let orders = meaning::risk(&names::read(&control.name)).is_some();
        meaning::names_a_price(&control.name)
            && speaks_of_it
            && !orders
            && !self.names_a_card()
            && !meaning::names_a_total(texts())
    }

    /// The report that they want to read, and no way to report somebody.
    pub(super) fn only_opens(&self, control: &Control, name: &Name, risk: &Risk) -> bool {
        const LOOKS: [&str; 9] = [
            "open", "show", "read", "find", "look", "see", "check", "view", "move",
        ];
        /// "Call with Sam", but not "Call Sam"
        const IS_A_THING: &str = "with of on about";
        /// "Submit for approval" and "Order with 1 click" are no things.
        const CAN_BE_ONE: &str = "call report request message purchase";
        /// "Order from Example Kitchen" orders something.
        const FROM_SOMEBODY: &str = "from for";
        if !matches!(risk.kind, Kind::Send | Kind::Buy) || !risk.leads {
            return false;
        }
        let next = name.words.get(risk.said.len()).map(String::as_str);
        let next = next.unwrap_or_default();
        let said: Vec<_> = risk.said.iter().map(String::as_str).collect();
        let is_thing = matches!(said[..], [word] if is_in(CAN_BE_ONE, word))
            && (is_in(IS_A_THING, next) || (risk.kind == Kind::Send && is_in(FROM_SOMEBODY, next)));
        let fits = match control.role {
            Role::Row | Role::Cell => self.in_browser() || self.in_files(),
            Role::Link => is_thing || has_ending(control.name.trim()) || is_numbered(control, risk),
            Role::Button => is_thing,
            _ => false,
        };
        let request = self.told.request();
        let wants = |verb: &&str| {
            let said = said.iter().copied();
            let phrase: Vec<_> = std::iter::once(*verb).chain(said).collect();
            request.says_to(&phrase) == Some(true)
        };
        fits && LOOKS.iter().any(wants) && request.says_to(&said) != Some(false)
    }
}

/// "Order #4711"
fn is_numbered(control: &Control, risk: &Risk) -> bool {
    const SHORTEST: usize = 4;
    let words = names::read(&control.name).words;
    let rest: String = words.iter().skip(risk.said.len()).cloned().collect();
    rest.len() >= SHORTEST && rest.bytes().all(|it| it.is_ascii_digit())
}

fn goes_into_the_cart(words: &[String]) -> bool {
    match words {
        [add, to, cart] => add == "add" && to == "to" && is_in("cart basket bag trolley", cart),
        [choose] => is_in("select choose", choose),
        _ => false,
    }
}

/// "12A, window" or "Select seat"
fn is_seat(text: &str) -> bool {
    const BESIDE: &str = "seat window aisle middle selected available select choose";
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    let is_code = |word: &str| {
        let row = word.strip_suffix(|c: char| c.is_ascii_lowercase());
        row.is_some_and(|row| {
            (1..=2).contains(&row.len()) && row.bytes().all(|it| it.is_ascii_digit())
        })
    };
    words
        .iter()
        .all(|word| is_code(word) || is_in(BESIDE, word))
        && words.iter().any(|word| is_code(word) || *word == "seat")
}

/// "Economy" for "Economy ₹4,500", also if a space stands between the sign and the number.
fn without_price(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    let has_sign = |at: usize| words[at].contains(|c: char| MONEY.contains(c));
    let has_number = |at: usize| words[at].contains(|c: char| c.is_ascii_digit());
    let is_sign = |at: usize| has_sign(at) && !has_number(at);
    let is_price = |at: usize| {
        let behind_a_sign = || at > 0 && is_sign(at - 1);
        // "4500 ₹", but not the seat in "12A ₹ 350"
        let before_a_sign = || {
            let is_after = at + 2 < words.len() && has_number(at + 2);
            at + 1 < words.len() && is_sign(at + 1) && !is_after
        };
        has_sign(at) || (has_number(at) && (behind_a_sign() || before_a_sign()))
    };
    let kept = (0..words.len()).filter(|&at| !is_price(at));
    let kept = kept.map(|at| words[at].trim_matches([',', ';', '|', '(', ')', '\u{b7}']));
    kept.filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_price_is_left_out_of_a_name() {
        for (text, rest) in [
            ("Economy ₹4,500", "Economy"),
            ("12A, window, ₹350", "12A window"),
            ("12A ₹ 350", "12A"),
            ("Small 5 €", "Small"),
            ("$20 (10:30 AM)", "10:30 AM"),
            ("March 15, $200", "March 15"),
            ("₹499", ""),
            ("₹ 499", ""),
        ] {
            assert_eq!(without_price(text), rest, "{text}");
        }
    }

    #[test]
    fn a_seat_has_a_row_and_a_letter() {
        for seat in ["12A", "7c window", "Seat 7C", "Select seat", "Window seat"] {
            assert!(is_seat(seat), "{seat}");
        }
        for other in [
            "",
            "100 coins",
            "Window",
            "Select",
            "123A",
            "12",
            "Seat plan",
            "A1",
        ] {
            assert!(!is_seat(other), "{other}");
        }
    }
}
