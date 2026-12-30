//! "Don't pay more than 300", "if it is under fifty", "my limit is 20 dollars".

use super::super::money::{self, Amount};
use super::{FORBIDS, Gap, Request, Within, is_in};
use crate::answer::one_number;

const BUYS: &str = "pay buy order book purchase reserve take";

/// What it may cost at most.
#[derive(Clone, Copy)]
pub(in crate::safety) struct Limit {
    amount: Amount,
    /// "Under 500" in "three shirts under 500" is the price of one.
    count: u64,
}

impl Limit {
    /// For all that they want of it
    pub fn whole(&self) -> Amount {
        Amount {
            hundredths: self.amount.hundredths.saturating_mul(self.count),
            ..self.amount
        }
    }
}

impl std::fmt::Display for Limit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let each = if self.count > 1 { " for one" } else { "" };
        write!(f, "{}{each}", self.amount)
    }
}

impl Request {
    /// What it may cost at most, if they said so. An order to pay in a later message lifts it.
    pub(in crate::safety) fn price_limit(&self) -> Option<Limit> {
        let mut all = (0..self.words.len()).rev();
        let (at, amount) = all.find_map(|at| Some((at, self.limit_at(at)?)))?;
        let mut lines = at..self.words.len();
        let later = lines.find(|&it| self.words[it].gap == Gap::Line);
        let is_lifted = later.is_some_and(|line| self.lets_it_cost_more(line + 1));
        let count = self.pieces(at);
        (!is_lifted).then_some(Limit { amount, count })
    }

    /// "Pay it anyway", from this place on. "Take the black ones" only chooses.
    pub(in crate::safety) fn lets_it_cost_more(&self, from: usize) -> bool {
        const SMALL: &str = "it this that them now then please anyway the bill total price amount";
        let is_small = |at: usize| {
            let word = &self.words[at];
            is_in(SMALL, &word.text) || word.amount.is_some() || self.is_money(at)
        };
        let mut later = from..self.words.len();
        later.any(|at| {
            let is_alone = || (at + 1..self.end(at, Gap::Comma)).all(is_small);
            self.is_told_to_buy(at) && is_alone()
                || is_in("anyway anyways regardless", self.text(at))
        })
    }

    /// "Pay the electricity bill" and "order it again" order a payment, also after one that may have gone out already.
    pub(in crate::safety) fn pays_again(&self) -> bool {
        let orders = |at: usize| {
            let mut behind = at..self.end(at, Gap::Comma);
            self.text(at) == "pay" || behind.any(|it| self.text(it) == "again")
        };
        self.lets_it_cost_more(0)
            || (0..self.words.len()).any(|at| self.is_told_to_buy(at) && orders(at))
    }

    fn is_told_to_buy(&self, at: usize) -> bool {
        is_in(BUYS, self.text(at)) && self.is_told(at) == Some(true)
    }

    /// How many they want, if the limit at this place is for one of them: "a hotel under 3000 for three nights", "10 shares with a
    /// limit of 1500".
    fn pieces(&self, at: usize) -> u64 {
        const WHOLE: &str =
            "pay paying spend spending cost costs budget all total altogether overall together";
        const MEASURES: &str = "inch inches cm mm gram grams g kg ml liter liters litre litres gb tb watt watts year years month \
                                months star stars hour hours minute minutes percent";
        const MOST: u64 = 10;
        let sentence = self.start(at, Gap::Stop)..self.end(at, Gap::Stop);
        let is_for_one = match self.text(at) {
            "under" | "below" => !is_in("for is its be stays", self.before(at)),
            "limit" => self.after(at) != "is",
            _ => false,
        };
        if !is_for_one || sentence.clone().any(|it| is_in(WHOLE, self.text(it))) {
            return 1;
        }
        let number = |it: usize| {
            let word = self.text(it);
            one_number(word)
                .map(u64::from)
                .or_else(|| word.parse().ok())
        };
        let is_bought = |it: usize| {
            let mut verb = it;
            while is_in("me us the", self.before(verb)) {
                verb -= 1;
            }
            let mut things = it + 1..at.max(it + 1);
            is_in(
                "buy order book get purchase reserve rent",
                self.before(verb),
            ) && !is_in(MEASURES, self.after(it))
                && things.any(|it| self.text(it).ends_with('s'))
        };
        let count = |it: usize| {
            let number = number(it).filter(|&number| number > 0)?;
            let counts = match self.after(it) {
                "nights" | "days" => is_in("for the", self.before(it)),
                "shares" | "stocks" => true,
                _ => number <= MOST && is_bought(it),
            };
            counts.then_some(number)
        };
        sentence.filter_map(count).fold(1, u64::saturating_mul)
    }

    /// "If it costs more than 300, don't book it" and "don't book it if it costs more than 300" say no only to a higher price. `no`
    /// is the place of the "don't".
    pub(super) fn is_no_to_a_price(&self, no: usize) -> bool {
        const MORE: &str = "more higher over above beyond exceed exceeds";
        let sentence = self.start(no, Gap::Stop)..self.end(no, Gap::Stop);
        let Some(when) = sentence.clone().find(|&it| is_in("if when", self.text(it))) else {
            return false;
        };
        let mut limits = when..sentence.end;
        limits.any(|at| is_in(MORE, self.text(at)) && self.limit_at(at).is_some())
    }

    /// The limit whose words begin here.
    fn limit_at(&self, at: usize) -> Option<Amount> {
        let start = self.start(at, Gap::Comma);
        let has = |from: usize, list: &str| (from..at).any(|it| is_in(list, self.text(it)));
        // "Is it under 50?" sets no limit, "buy it if it is under 50" does.
        let counts = match self.words[at].within {
            Within::Request => true,
            Within::Question => has(self.start(at, Gap::Stop), "if when long only unless"),
            Within::Message | Within::Quote => false,
        };
        if !counts {
            return None;
        }
        let is_no = || {
            const NO: &str = "no nothing none doesnt isnt wont cant cannot unless arent";
            has(start, FORBIDS) || has(start, NO)
        };
        // "If it costs more than 300, don't book it" and "if it costs more than 300 leave it"
        let is_condition = || {
            const STOPS: &str = "leave skip stop forget";
            let mut then = at + 2..self.end(at, Gap::Stop);
            has(start, "if when")
                && then.any(|it| is_in(FORBIDS, self.text(it)) || is_in(STOPS, self.text(it)))
        };
        let (length, is_least) = match (self.text(at), self.after(at)) {
            ("more" | "higher", "than") => (2, true),
            ("over" | "above" | "beyond" | "exceed" | "exceeding" | "exceeds", _) => (1, true),
            ("less" | "cheaper" | "lower", "than") | ("at", "most" | "max") | ("up", "to") => {
                (2, false)
            }
            ("under" | "below" | "within" | "maximum" | "max", _) => (1, false),
            ("limit" | "budget", "is" | "of") => (2, false),
            ("limit" | "budget", _) => (1, false),
            // "50 dollars or less"
            _ => return self.limit_before_its_words(at),
        };
        if is_least && !is_no() && !is_condition() {
            return None;
        }
        // "It should not be under 50", but not "don't buy it unless it is under 50"
        if !is_least && is_no() && !has(start, "unless") {
            return None;
        }
        let (amount, next) = self.amount_at(at + length)?;
        let is_price = amount.currency.is_some()
            || is_in("limit budget", self.text(at))
            || self.is_about_money(at)
            || !is_least && self.is_compared(at)
            || is_least && self.is_said_of_buying(at)
            // "A hotel under 3000"
            || is_in("under below", self.text(at)) && amount.hundredths >= 10_000;
        (is_price && self.ends_an_amount(next)).then_some(amount)
    }

    /// "50 dollars or less", "300 max"
    fn limit_before_its_words(&self, at: usize) -> Option<Amount> {
        let (amount, next) = self.amount_at(at)?;
        let is_behind = next == at || self.words[next - 1].gap > Gap::Comma;
        let is_limit = matches!(
            (self.text(next), self.after(next)),
            ("or", "less" | "cheaper" | "below" | "under")
        ) || matches!(
            (self.text(next), self.after(next)),
            ("max" | "maximum" | "tops", _) | ("at", "most")
        );
        let is_price =
            amount.currency.is_some() || self.is_about_money(at) || self.before(at) == "for";
        (!is_behind && is_limit && is_price).then_some(amount)
    }

    /// Something in this sentence before it speaks of paying.
    fn is_about_money(&self, at: usize) -> bool {
        const MONEY: &str = "pay paying pays spend spending cost costs costing price prices priced fare charge charges charged \
                             budget worth";
        (self.start(at, Gap::Stop)..at).any(|it| is_in(MONEY, self.text(it)))
    }

    /// "Buy it, but not above 50"
    fn is_said_of_buying(&self, at: usize) -> bool {
        let no = self.before(at);
        let is_no = is_in("not never", no) || no == "case" && self.before(at - 1) == "no";
        let mut before = self.start(at, Gap::Stop)..at;
        is_no && before.any(|it| is_in("buy order book purchase", self.text(it)))
    }

    /// "If it is under fifty", "for less than 50"
    fn is_compared(&self, at: usize) -> bool {
        let start = self.start(at, Gap::Stop);
        let has_if = || (start..at).any(|it| is_in("if long when only provided", self.text(it)));
        match self.before(at) {
            "is" | "its" | "are" | "theyre" | "be" | "stays" => has_if(),
            "for" => !matches!(self.text(at), "up" | "at" | "within"),
            _ => false,
        }
    }

    /// Whether nothing behind it makes something else of it: "up to 6 people", "under 5 km", "300 per night".
    fn ends_an_amount(&self, next: usize) -> bool {
        const GOES_ON: &str = "for in on total altogether overall all including incl with and but or then today now please if \
                               when to max maximum tops unless because so otherwise else anyway though leave skip stop dont";
        self.words[next - 1].gap > Gap::None
            || next >= self.words.len()
            || is_in(GOES_ON, self.text(next))
    }

    /// The amount that begins here, and the place behind it with its currency.
    fn amount_at(&self, at: usize) -> Option<(Amount, usize)> {
        const ABOUT: &str = "about around the of is a";
        let mut at = at;
        while is_in(ABOUT, self.text(at)) && !self.after(at).is_empty() && !self.is_a_hundred(at) {
            at += 1;
        }
        // "Rs. 2000"
        let sign = money::currency(self.text(at)).filter(|_| !self.after(at).is_empty());
        at += usize::from(sign.is_some());
        let (mut amount, mut next) = match self.words.get(at)?.amount {
            Some((amount, pieces)) => (amount, at + pieces),
            None => self.spoken_amount(at)?,
        };
        let is_near =
            |next: usize| next < self.words.len() && self.words[next - 1].gap == Gap::None;
        if self.words[at].amount.is_some()
            && is_near(next)
            && let Some(times) = money::times(self.text(next))
        {
            amount.hundredths = amount.hundredths.checked_mul(times)?;
            next += 1;
        }
        amount.currency = amount.currency.or(sign);
        if is_near(next)
            && let Some(sign) = money::currency(self.text(next))
        {
            amount.currency = Some(sign);
            next += 1;
        }
        Some((amount, next))
    }

    /// "A hundred"
    fn is_a_hundred(&self, at: usize) -> bool {
        let next = self.after(at);
        self.text(at) == "a" && (next == "hundred" || money::times(next).is_some())
    }

    /// "Fifty", "two thousand five hundred", "one twenty"
    fn spoken_amount(&self, at: usize) -> Option<(Amount, usize)> {
        let (mut total, mut part): (u64, Option<u64>) = (0, None);
        let mut next = at;
        while next < self.words.len() {
            let word = self.text(next);
            if let Some(number) = one_number(word).map(u64::from) {
                part = Some(match part {
                    // "Two fifty"
                    Some(before) if before < 10 && number > 9 => before * 100 + number,
                    Some(before) => before + number,
                    None => number,
                });
            } else if word == "hundred" {
                part = Some(part.unwrap_or(1) * 100);
            } else if let Some(times) = money::times(word) {
                total += part.take().unwrap_or(1).checked_mul(times)?;
            } else if !(word == "a" && next == at || word == "and" && self.goes_on_counting(next)) {
                break;
            }
            next += 1;
            if self.words[next - 1].gap > Gap::None {
                break;
            }
        }
        let all = total.checked_add(part.unwrap_or(0))?.checked_mul(100)?;
        let amount = Amount {
            hundredths: all,
            currency: None,
        };
        (all > 0).then_some((amount, next))
    }

    /// "Two hundred and fifty"
    fn goes_on_counting(&self, and: usize) -> bool {
        is_in("hundred thousand", self.before(and)) && one_number(self.after(and)).is_some()
    }
}
