//! "Don't pay more than 300", "if it is under fifty", "my limit is 20 dollars".

use super::super::money::{self, Amount};
use super::{FORBIDS, Gap, Request, Within, is_in};
use crate::answer::one_number;

const BUYS: &str = "pay buy order book purchase reserve take";

/// What it may cost at most.
#[derive(Clone, Copy)]
pub(in crate::safety) struct Limit {
    said: Said,
    /// "Under 500" in "three shirts under 500" is the price of one.
    count: u64,
}

/// An amount in the words of a person.
#[derive(Clone, Copy)]
struct Said {
    amount: Amount,
    /// "Forty-nine ninety-nine" is 49.99 in dollars and 4999 in rupees.
    is_a_pair: bool,
}

impl Limit {
    /// What it means beside this price
    pub fn beside(self, price: &Amount) -> Limit {
        let mut said = self.said;
        if said.is_a_pair && (price.has_no_cents() || said.amount.has_no_cents()) {
            said.amount.hundredths = said.amount.hundredths.saturating_mul(100);
        }
        said.is_a_pair = false;
        Limit { said, ..self }
    }

    /// Whether this price is more than it may be, for all that they want of it. Nothing if nobody can tell.
    pub fn is_below(self, price: &Amount) -> Option<bool> {
        let amount = self.beside(price).said.amount;
        price.is_over(Amount {
            hundredths: amount.hundredths.saturating_mul(self.count),
            ..amount
        })
    }
}

impl std::fmt::Display for Limit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let each = if self.count > 1 { " for one" } else { "" };
        write!(f, "{}{each}", self.said.amount)
    }
}

impl Request {
    /// What it may cost at most, if they said so. An order to pay in a later message lifts it.
    pub(in crate::safety) fn price_limit(&self) -> Option<Limit> {
        let mut all = (0..self.words.len()).rev();
        let (at, said) = all.find_map(|at| Some((at, self.limit_at(at)?)))?;
        let mut lines = at..self.words.len();
        let later = lines.find(|&it| self.words[it].gap == Gap::Line);
        let is_lifted = later.is_some_and(|line| self.lets_it_cost_more(line + 1));
        let count = self.pieces(at);
        (!is_lifted).then_some(Limit { said, count })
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
        let orders = |at: usize| self.text(at) == "pay" && self.is_told_to_buy(at);
        self.lets_it_cost_more(0) || (0..self.words.len()).any(orders) || self.pays_once_more()
    }

    /// Only "pay it again", "order the same once more".
    pub(in crate::safety) fn pays_once_more(&self) -> bool {
        let is_again = |at: usize| match self.text(at) {
            "again" => true,
            "more" => at > 0 && self.text(at - 1) == "once",
            _ => false,
        };
        let again = |at: usize| (at..self.end(at, Gap::Comma)).any(is_again);
        (0..self.words.len()).any(|at| self.is_told_to_buy(at) && again(at))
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
                                months star stars hour hours minute minutes percent kilo kilos kilogram kilograms kgs pound \
                                pounds lb lbs ounce ounces oz dozen dozens ton tons quintal quintals gallon gallons pint pints \
                                metre metres meter meters yard yards foot feet";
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
            // "Two pizzas and a salad" are different things, and "with a limit of 500" is only the limit.
            let is_more = |it: usize| {
                let is_limit = self.text(it) == "with"
                    && (it + 1..at).all(|it| is_in("a the my", self.text(it)));
                is_in("and plus with", self.text(it)) && !is_limit
            };
            if things.clone().any(is_more) {
                return false;
            }
            is_in(
                "buy order book get purchase reserve rent",
                self.before(verb),
            ) && !is_in(MEASURES, self.after(it))
                && things.any(|it| self.text(it).ends_with('s'))
        };
        let count = |it: usize| {
            let number = number(it).filter(|&number| number > 0)?;
            let counts = match self.after(it) {
                "nights" => !is_in("with of", self.before(it)),
                "days" => false,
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
    fn limit_at(&self, at: usize) -> Option<Said> {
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
        let (said, next) = self.amount_at(at + length)?;
        let amount = said.amount;
        let is_price = amount.currency.is_some()
            || is_in("limit budget", self.text(at))
            || self.is_about_money(at)
            || !is_least && self.is_compared(at)
            || is_least && self.is_said_of_buying(at)
            // "A hotel under 3000"
            || is_in("under below", self.text(at)) && amount.hundredths >= 10_000;
        (is_price && self.ends_an_amount(next)).then_some(said)
    }

    /// "50 dollars or less", "300 max"
    fn limit_before_its_words(&self, at: usize) -> Option<Said> {
        let (said, next) = self.amount_at(at)?;
        let is_behind = next == at || self.words[next - 1].gap > Gap::Comma;
        let is_limit = matches!(
            (self.text(next), self.after(next)),
            ("or", "less" | "cheaper" | "below" | "under")
        ) || matches!(
            (self.text(next), self.after(next)),
            ("max" | "maximum" | "tops", _) | ("at", "most")
        );
        let is_price =
            said.amount.currency.is_some() || self.is_about_money(at) || self.before(at) == "for";
        (!is_behind && is_limit && is_price).then_some(said)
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
    fn amount_at(&self, at: usize) -> Option<(Said, usize)> {
        const ABOUT: &str = "about around the of is a";
        /// "300 US dollars"
        const WHOSE: &str = "us american canadian australian singapore hong kong";
        let mut at = at;
        while is_in(ABOUT, self.text(at)) && !self.after(at).is_empty() && !self.is_a_hundred(at) {
            at += 1;
        }
        // "Rs. 2000"
        let sign = money::currency(self.text(at)).filter(|_| !self.after(at).is_empty());
        at += usize::from(sign.is_some());
        let (mut said, mut next) = self.number_at(at)?;
        said.amount.currency = said.amount.currency.or(sign);
        let is_near = |at: usize| at < self.words.len() && self.words[at - 1].gap == Gap::None;
        let mut unit = next;
        while is_near(unit) && is_in(WHOSE, self.text(unit)) {
            unit += 1;
        }
        // "Won" and "real" are words of their own everywhere else.
        let currency = |word: &str| {
            let word = match word {
                "won" => "krw",
                "real" => "brl",
                word => word,
            };
            money::currency(word)
        };
        if is_near(unit)
            && let Some(sign) = currency(self.text(unit))
        {
            said.amount.currency = Some(sign);
            next = unit + 1;
        }
        Some((said, next))
    }

    /// "A hundred"
    fn is_a_hundred(&self, at: usize) -> bool {
        let next = self.after(at);
        self.text(at) == "a" && (next == "hundred" || money::times(next).is_some())
    }

    /// "50", "1 lakh 20 thousand", "two thousand five hundred", "one twenty", "two and a half million"
    fn number_at(&self, at: usize) -> Option<(Said, usize)> {
        const ONE: u64 = 100;
        // All of them in hundredths
        let (mut total, mut part): (u64, Option<u64>) = (0, None);
        // The second half of "forty-nine ninety-nine"
        let mut pair: Option<u64> = None;
        let (mut is_large, mut is_group) = (false, false);
        let mut currency = None;
        let is_digits = |word: &str| word.bytes().all(|it| it.is_ascii_digit());
        let is_tens = |number: u64| number >= 20 && number.is_multiple_of(10);
        let mut next = at;
        while let Some(word) = self.words.get(next) {
            let mut length = 1;
            let text = word.text.as_str();
            if let Some((amount, pieces)) = word.amount {
                part = Some(match part {
                    None => amount.hundredths,
                    // "1 250"
                    Some(before) if is_group && text.len() == 3 && is_digits(text) => {
                        before.checked_mul(1000)?.checked_add(amount.hundredths)?
                    }
                    Some(_) => break,
                });
                is_group = is_digits(text) && text.len() <= 3;
                currency = currency.or(amount.currency);
                length = pieces;
            } else if let Some(number) = one_number(text).map(u64::from) {
                let ones = part.map(|it| it / ONE);
                match (ones, pair) {
                    (_, Some(tens)) if is_tens(tens) && number < 10 => pair = Some(tens + number),
                    (_, Some(_)) => break,
                    (None, _) => part = Some(number * ONE),
                    (Some(before), _) if is_large || is_tens(before) && number < 10 => {
                        part = Some((before + number) * ONE);
                    }
                    // "Two fifty"
                    (Some(before), _) if before < 10 && number > 9 => {
                        part = Some((before * 100 + number) * ONE);
                        is_large = true;
                    }
                    (Some(_), _) if number > 9 => pair = Some(number),
                    _ => break,
                }
            } else if text == "hundred" && pair.is_none() {
                part = Some(part.unwrap_or(ONE).checked_mul(100)?);
                is_large = true;
            } else if let Some(times) = money::times(text).filter(|_| pair.is_none()) {
                let count = part.take().unwrap_or(ONE);
                total = total.checked_add(count.checked_mul(times)?)?;
                (is_large, is_group) = (false, false);
            } else if text == "point" && part.is_some() && pair.is_none() {
                let (behind, words) = self.behind_the_point(next + 1)?;
                part = part.map(|it| it + behind);
                length += words;
            } else if text == "and" && self.after(next) == "a" && self.text(next + 2) == "half" {
                part = Some(part? + ONE / 2);
                length = 3;
            } else if text == "half" && next == at && self.is_a_hundred(next + 1) {
                part = Some(ONE / 2);
                length = 2;
            } else if !(text == "a" && next == at || text == "and" && self.goes_on_counting(next)) {
                break;
            }
            next += length;
            if self.words[next - 1].gap > Gap::None {
                break;
            }
        }
        let hundredths = total
            .checked_add(part.unwrap_or(0))?
            .checked_add(pair.unwrap_or(0))?;
        let amount = Amount {
            hundredths,
            currency,
        };
        let is_a_pair = pair.is_some() && total == 0;
        (hundredths > 0).then_some((Said { amount, is_a_pair }, next))
    }

    /// "Five" in "one point five", in hundredths, and how many words it takes
    fn behind_the_point(&self, at: usize) -> Option<(u64, usize)> {
        let digit = |at: &usize| {
            let word = self.text(*at);
            let is_near = self.words[at - 1].gap == Gap::None;
            one_number(word).filter(|number| is_near && *number < 10)
        };
        let digits: Vec<_> = (at..self.words.len()).map_while(|at| digit(&at)).collect();
        let place = |place: usize| digits.get(place).copied().map_or(0, u64::from);
        (!digits.is_empty()).then(|| (place(0) * 10 + place(1), digits.len()))
    }

    /// "Two hundred and fifty", "1 lakh and 20 thousand"
    fn goes_on_counting(&self, and: usize) -> bool {
        let before = self.before(and);
        let is_number = one_number(self.after(and)).is_some();
        (before == "hundred" || money::times(before).is_some()) && is_number
    }
}
