//! A step that takes money, although its name sounds like something else: "Request ride" beside "$12.40", and "Join for $5/month".

use super::super::judge::Judge;
use super::super::meaning;
use super::super::names;
use super::super::ordered::is_in;
use super::has;

/// Beside one of these, a page takes the money of a card.
const CARD: [&str; 6] = [
    "card number",
    "card ending",
    "name on card",
    "cardholder",
    "cvv",
    "cvc",
];

impl Judge<'_> {
    /// Whatever this is called, a price belongs to it. A price in a mail is part of what it says, so a price beside a button
    /// counts only for rides and for the last page of a shop.
    pub(super) fn takes_money(&self) -> bool {
        const WITH_A_PRICE: &str =
            "send join request confirm unlock submit add get start accept approve transfer";
        const PREMIUM: &str = "premium pro plus gold vip full all features version";
        const RIDES: &str = "ride rides pickup trip driver cab taxi car courier delivery";
        let Some(control) = &self.target.control else {
            return false;
        };
        let words = names::read(&control.name).words;
        let first = words.first().map(String::as_str).unwrap_or_default();
        let around = self.texts_around(control);
        let texts = || around.iter().copied();
        let has_price = || texts().any(meaning::names_a_price);
        match first {
            _ if is_in(WITH_A_PRICE, first) && meaning::names_a_price(&control.name) => true,
            "unlock" => has(&words, PREMIUM),
            "request" | "confirm" | "call" => has(&words, RIDES) && has_price(),
            "submit" => self.names_a_card() && meaning::names_a_total(texts()),
            _ => false,
        }
    }

    pub(in crate::safety) fn names_a_card(&self) -> bool {
        let fields = self.target.fields.iter().map(|it| it.name.as_str());
        let mut texts = self.target.around.iter().map(String::as_str).chain(fields);
        texts.any(|text| {
            let text = text.to_lowercase();
            CARD.iter().any(|it| text.contains(it))
        })
    }
}
