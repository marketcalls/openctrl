//! Amounts of money, as a screen shows them and as a person writes them.

use super::names;
use super::ordered::is_in;

/// The mark for each currency, and how it is written and said. Those without a sign have their code.
const CURRENCIES: [(&str, &str); 22] = [
    ("$", "dollar dollars usd bucks cad aud sgd hkd nzd"),
    ("\u{20ac}", "euro euros eur"),
    ("\u{a3}", "pound pounds gbp"),
    (RUPEE, "rupee rupees rs inr"),
    // The same sign stands for both, so nobody can tell them apart.
    (YEN, "yen jpy yuan renminbi rmb cny \u{5186} \u{5143}"),
    (WON, "krw \u{c6d0}"),
    ("\u{20bd}", "ruble rubles rouble roubles"),
    ("\u{20ba}", "lira liras"),
    ("\u{20ab}", "vnd"),
    ("\u{20aa}", "shekel shekels ils nis"),
    ("\u{20bf}", "bitcoin bitcoins btc"),
    ("\u{e3f}", "baht thb"),
    ("AED", "aed dirham dirhams dhs"),
    ("SAR", "sar riyal riyals"),
    ("CHF", "chf franc francs"),
    ("RM", "rm myr ringgit"),
    ("PLN", "pln zloty zlotys z\u{142}"),
    ("ZAR", "zar rand"),
    ("BRL", "brl reais"),
    ("IDR", "idr rupiah"),
    ("kr", "kr sek nok dkk krone kroner krona kronor"),
    ("peso", "peso pesos mxn"),
];
const RUPEE: &str = "\u{20b9}";
const YEN: &str = "\u{a5}";
const WON: &str = "\u{20a9}";

/// How shops call what has to be paid in all. In some languages it takes two words.
const TOTALS: &str = "payable gesamtsumme gesamtbetrag gesamtpreis gesamt summe endbetrag endsumme rechnungsbetrag totale totaal \
                      totaalbedrag totalt summa razem suma toplam yhteens\u{e4} celkem spolu \u{f6}sszesen ukupno jumlah \
                      \u{0438}\u{0442}\u{043e}\u{0433}\u{043e} \u{0432}\u{0441}\u{0435}\u{0433}\u{043e} \
                      \u{03c3}\u{03cd}\u{03bd}\u{03bf}\u{03bb}\u{03bf} \u{0627}\u{0644}\u{0645}\u{062c}\u{0645}\u{0648}\u{0639} \
                      \u{0915}\u{0941}\u{0932} \u{090f}\u{0915}\u{0942}\u{0923} \u{09ae}\u{09cb}\u{099f} \
                      \u{0bae}\u{0bca}\u{0ba4}\u{0bcd}\u{0ba4}\u{0bae}\u{0bcd} \u{0c2e}\u{0c4a}\u{0c24}\u{0c4d}\u{0c24}\u{0c02} \
                      \u{0c92}\u{0c9f}\u{0ccd}\u{0c9f}\u{0cc1} \u{0d06}\u{0d15}\u{0d46} \u{0a95}\u{0ac1}\u{0ab2} \
                      \u{0a15}\u{0a41}\u{0a71}\u{0a32} \u{0b2e}\u{0b4b}\u{0b1f} \u{06a9}\u{0644} \
                      \u{0926}\u{0947}\u{092f} \u{0bae}\u{0bca}\u{0ba4}\u{0bcd}\u{0ba4} \u{0d2e}\u{0d4a}\u{0d24}\u{0d4d}\u{0d24}\u{0d02} \
                      \u{09b8}\u{09b0}\u{09cd}\u{09ac}\u{09ae}\u{09cb}\u{099f}";
const TO_PAY: [(&str, &str); 10] = [
    ("to", "pay"),
    ("zu", "zahlen"),
    ("te", "betalen"),
    ("\u{e0}", "payer"),
    ("a", "payer"),
    ("a", "pagar"),
    ("da", "pagare"),
    ("att", "betala"),
    ("at", "betale"),
    ("do", "zap\u{142}aty"),
];
/// These stand before the amount without a space.
const TOTALS_IN_ONE: [&str; 7] = [
    "\u{5408}\u{8a08}",
    "\u{5408}\u{8ba1}",
    "\u{7e3d}\u{8a08}",
    "\u{603b}\u{8ba1}",
    "\u{7dcf}\u{8a08}",
    "\u{d569}\u{acc4}",
    "\u{cd1d}\u{c561}",
];

/// An amount in hundredths, so that nothing is lost to rounding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Amount {
    pub hundredths: u64,
    pub currency: Option<&'static str>,
}

impl Amount {
    /// Whether it is more than this limit. Nothing if they are in two currencies, because then nobody can tell.
    pub fn is_over(&self, limit: Amount) -> Option<bool> {
        let differs = matches!((self.currency, limit.currency), (Some(a), Some(b)) if a != b);
        (!differs).then_some(self.hundredths > limit.hundredths)
    }
}

impl std::fmt::Display for Amount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(mark) = self.currency {
            let space = if mark.starts_with(char::is_alphabetic) {
                " "
            } else {
                ""
            };
            write!(f, "{mark}{space}")?;
        }
        write!(f, "{}", self.hundredths / 100)?;
        match self.hundredths % 100 {
            0 => Ok(()),
            rest => write!(f, ".{rest:02}"),
        }
    }
}

fn sign(letter: char) -> Option<&'static str> {
    let mut marks = CURRENCIES.iter().map(|it| it.0);
    marks.find(|mark| !letter.is_alphabetic() && mark.starts_with(letter))
}

/// The mark for a word such as "dollars".
pub(crate) fn currency(word: &str) -> Option<&'static str> {
    let mut letters = word.chars();
    if let (Some(letter), None) = (letters.next(), letters.next())
        && let Some(sign) = sign(letter)
    {
        return Some(sign);
    }
    let word = word.to_lowercase();
    let word = word.trim_end_matches('.');
    let mut all = CURRENCIES.iter();
    all.find(|(_, words)| is_in(words, word)).map(|it| it.0)
}

impl Amount {
    /// Nobody pays with cents there, so "forty-nine ninety-nine" are thousands.
    pub fn has_no_cents(&self) -> bool {
        self.currency
            .is_some_and(|mark| [RUPEE, YEN, WON].contains(&mark))
    }
}

/// How many of the next smaller ones a word such as "thousand" stands for.
pub(super) fn times(word: &str) -> Option<u64> {
    Some(match word {
        "k" | "thousand" | "grand" => 1_000,
        "lakh" | "lakhs" | "lac" | "lacs" => 100_000,
        "million" => 1_000_000,
        "crore" | "crores" => 10_000_000,
        _ => return None,
    })
}

/// "1,299.00", "1.299,00", "1,20,000". Nothing for a date or a version, because their groups are not those of a number.
fn hundredths(text: &str) -> Option<u64> {
    let is_part = |at: usize| {
        let behind = &text[at + 1..];
        let same = text[..at].contains(&text[at..=at]);
        !same && (1..=2).contains(&behind.len())
    };
    let last = text.rfind(['.', ',']).filter(|&at| is_part(at));
    let (whole, part) = last.map_or((text, ""), |at| (&text[..at], &text[at + 1..]));
    let mut groups = whole.split([',', '.', '\'', '\u{2019}']);
    let first = groups.next()?;
    let groups: Vec<_> = groups.collect();
    let is_number = |it: &str| !it.is_empty() && it.bytes().all(|it| it.is_ascii_digit());
    let is_grouped = groups.last().is_none_or(|last| last.len() == 3)
        && groups
            .iter()
            .all(|it| is_number(it) && (2..=3).contains(&it.len()))
        && (groups.is_empty() || first.len() <= 3);
    let digits = format!("{first}{}", groups.concat());
    if !is_number(first)
        || !is_grouped
        || digits.len() > 12
        || !(part.is_empty() || is_number(part))
    {
        return None;
    }
    let part: u64 = format!("{part:0<2}").parse().ok()?;
    Some(digits.parse::<u64>().ok()? * 100 + part)
}

/// One word that is an amount and nothing else: "$20", "20", "49.99\u{20ac}", "2k".
pub(super) fn amount(word: &str) -> Option<Amount> {
    let sign_there = word.chars().find_map(sign);
    let bare: String = word.chars().filter(|c| sign(*c).is_none()).collect();
    let bare = bare.to_lowercase();
    let bare = bare.trim_end_matches("/-");
    let is_digit = |c: char| c.is_ascii_digit();
    let (from, to) = (bare.find(is_digit)?, bare.rfind(is_digit)? + 1);
    let (before, behind) = (&bare[..from], &bare[to..]);
    let named = match before {
        "" => currency(behind),
        // "US$20"
        _ if sign_there.is_some() && before.len() < 3 => sign_there,
        _ => Some(currency(before)?),
    };
    let times = match behind {
        "" => 1,
        _ if currency(behind).is_some() => 1,
        _ => times(behind)?,
    };
    Some(Amount {
        hundredths: hundredths(&bare[from..to])?.checked_mul(times)?,
        currency: sign_there.or(named),
    })
}

/// "$5/month" costs $5.
fn without_the_time(word: &str) -> &str {
    let price = word.split_once('/');
    let price = price.filter(|(_, time)| !time.is_empty() && time.chars().all(char::is_alphabetic));
    price.map_or(word, |(price, _)| price)
}

/// The amounts in a text of the screen. A number without a currency and without cents counts only if there is nothing better.
pub(super) fn amounts(text: &str) -> Vec<Amount> {
    let words: Vec<_> = text
        .split_whitespace()
        .map(|word| {
            word.trim_matches(['(', ')', ',', ';', ':'])
                .trim_end_matches('.')
        })
        .map(without_the_time)
        .collect();
    let at = |at: Option<usize>| at.and_then(|at| words.get(at).copied()).unwrap_or_default();
    let is_group =
        |word: &str| (1..=3).contains(&word.len()) && word.bytes().all(|it| it.is_ascii_digit());
    let (mut certain, mut plain) = (Vec::new(), Vec::new());
    for (place, word) in words.iter().enumerate() {
        let before = at(place.checked_sub(1));
        let behind = at(Some(place + 1));
        // "1 299,00"
        let digits = word.bytes().take_while(u8::is_ascii_digit).count();
        let joined = (is_group(before) && digits == 3).then(|| format!("{before}{word}"));
        let Some(mut found) = amount(joined.as_deref().unwrap_or(word)) else {
            continue;
        };
        // "\u{20b9}1.2 lakh"
        let large = times(behind).filter(|_| behind.len() > 1).unwrap_or(1);
        found.hundredths = found.hundredths.saturating_mul(large);
        found.currency = (found.currency).or_else(|| currency(before).or_else(|| currency(behind)));
        let has_cents =
            word.len() > 3 && [',', '.'].contains(&char::from(word.as_bytes()[word.len() - 3]));
        match found.currency.is_some() || has_cents {
            true => certain.push(found),
            false => plain.push(found),
        }
    }
    match certain.is_empty() {
        true => plain,
        false => certain,
    }
}

/// Whether an amount with its currency stands there, by a sign, a code or a word: "Rs. 499", "499/-", "12 euros". Also what some apps take
/// instead of money.
pub(super) fn names_a_price(text: &str) -> bool {
    const INSTEAD: &str = "credit credits coin coins token tokens point points gems";
    let is_number = |word: &str| amount(word).is_some();
    let words: Vec<_> = text.split_whitespace().collect();
    let is_instead = |pair: &[&str]| {
        let counted = names::read(pair[1]).words.concat();
        is_number(pair[0]) && is_in(INSTEAD, &counted)
    };
    let is_in_rupees = |word: &&str| {
        word.trim_end_matches(is_sign).len() < word.len() && word.contains("/-") && is_number(word)
    };
    amounts(text).iter().any(|it| it.currency.is_some())
        || words.iter().any(is_in_rupees)
        || words.windows(2).any(is_instead)
}

/// Whether a text has the word for what has to be paid in all.
pub(super) fn says_total(text: &str) -> bool {
    let words: Vec<_> = text
        .split_whitespace()
        .map(|word| word.trim_matches(is_sign).to_lowercase())
        .collect();
    let before = |at: usize| at.checked_sub(1).map_or("", |at| words[at].as_str());
    TOTALS_IN_ONE.iter().any(|it| text.contains(it))
        || (0..words.len()).any(|at| is_total(before(at), &words[at]))
}

/// The word itself, or the two that say "to pay". In small letters, and without the signs around them.
fn is_total(before: &str, word: &str) -> bool {
    let mut totals = TOTALS.split_whitespace().chain(TOTALS_IN_ONE);
    totals.any(|it| it.trim_matches(is_sign) == word) || TO_PAY.contains(&(before, word))
}

/// Neither a letter nor a number. Some letters end with a mark of their own that is none either.
fn is_sign(letter: char) -> bool {
    !letter.is_alphanumeric()
}

/// What the texts say has to be paid in all. It can stand beside its name or in the text behind it.
pub(super) fn totals<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<Amount> {
    const OTHER: &str = "savings saved save discount per before excluding points rabatt ersparnis sconto risparmio korting \
                         besparing descuento ahorro remise desconto rabat nacht nuit noche notte noite";
    const COUNTED: &str = "item items article articles product products piece pieces unit units thing things night nights day days \
                           guest guests person people adult adults ticket tickets";
    let lines = texts.into_iter().flat_map(str::lines).map(|line| {
        let line = line.replace('\u{ff1a}', ": ").replace('\u{ffe5}', YEN);
        let line = line.trim();
        let word = TOTALS_IN_ONE
            .iter()
            .find_map(|it| Some((it, line.strip_prefix(it)?)));
        word.map_or(line.to_string(), |(word, rest)| format!("{word} {rest}"))
    });
    let lines: Vec<_> = lines.collect();
    let in_line = |(at, line): (usize, &String)| {
        let words: Vec<_> = line.split_whitespace().collect();
        let read = |at: usize| {
            let word = words.get(at).copied().unwrap_or_default();
            names::read(word).words.concat()
        };
        // As it is written, because other languages have letters of their own.
        let bare = |at: usize| {
            let word = words.get(at).copied().unwrap_or_default();
            word.trim_matches(is_sign).to_lowercase()
        };
        let is_name = |at: &usize| {
            let before = at.checked_sub(1);
            match read(*at).as_str() {
                "total" => before.map(read).as_deref() != Some("sub"),
                "due" => before.is_some_and(|it| is_in("amount balance total", &read(it))),
                _ => is_total(&before.map(bare).unwrap_or_default(), &bare(*at)),
            }
        };
        let name = (0..words.len()).rev().find(is_name)?;
        if (0..words.len()).any(|at| is_in(OTHER, &read(at))) {
            return None;
        }
        // "Total (3 items)" and "Total (3)" do not say what it costs.
        let is_count = |at: &usize| {
            let word = words[*at];
            let is_alone = word.starts_with('(') && word.ends_with(')');
            let bare = word.trim_matches(['(', ')']);
            !bare.is_empty()
                && bare.bytes().all(|it| it.is_ascii_digit())
                && (is_alone || is_in(COUNTED, &read(at + 1)))
        };
        let priced = |from: usize| {
            let rest = (from..words.len()).filter(|at| !is_count(at));
            amounts(&rest.map(|at| words[at]).collect::<Vec<_>>().join(" "))
        };
        let behind = priced(name + 1);
        let here = || priced(0);
        // "Total" and below it "$43.00"
        let below = || {
            let next = lines.get(at + 1).map_or("", String::as_str);
            let is_alone = next
                .split_whitespace()
                .all(|it| amount(it).is_some() || currency(it).is_some());
            if is_alone { amounts(next) } else { Vec::new() }
        };
        let all = [behind, here(), below()];
        all.into_iter().find(|it| !it.is_empty())
    };
    lines
        .iter()
        .enumerate()
        .filter_map(in_line)
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_is_read_in_every_way_of_writing_it() {
        for (word, wanted) in [
            ("20", "20"),
            ("$20", "$20"),
            ("20$", "$20"),
            ("US$20", "$20"),
            ("$1,299.00", "$1299"),
            ("1.299,50\u{20ac}", "\u{20ac}1299.50"),
            ("131,5", "131.50"),
            ("\u{20b9}1,20,000", "\u{20b9}120000"),
            ("Rs.300/-", "\u{20b9}300"),
            ("rs300", "\u{20b9}300"),
            ("2k", "2000"),
            ("1.5lakh", "150000"),
            ("50eur", "\u{20ac}50"),
        ] {
            let read = amount(word).map(|it| it.to_string());
            assert_eq!(read.as_deref(), Some(wanted), "{word}");
        }
        for word in [
            "",
            "$",
            "12.05.2026",
            "1.2.3",
            "10%",
            "2:30",
            "5km",
            "A4",
            "1,2345",
            "x20",
            "123456,789",
            "9999999999999",
        ] {
            assert_eq!(amount(word), None, "{word}");
        }
    }

    #[test]
    fn the_total_is_found_among_the_other_prices() {
        for (texts, wanted) in [
            ("Subtotal $38.00 / Shipping $5.00 / Total $43.00", "$43"),
            ("Subtotal $38.00 Shipping $5.00 Total $43.00", "$43"),
            ("Total / $43.00", "$43"),
            ("Total: / USD 43.00", "$43"),
            ("$43.00 total", "$43"),
            ("Amount payable \u{20b9}2,450", "\u{20b9}2450"),
            ("To pay 43.00", "43"),
            ("Amount due / 1 299,00 \u{20ac}", "\u{20ac}1299"),
            ("Total (3 items): $43.00", "$43"),
            ("Items total $45 / Order total $35", "$45 $35"),
            ("Sub total $38.00", ""),
            ("Total savings $5.00", ""),
            ("Total per night $90", ""),
            ("Mug $45.00 / Shipping $5.00", ""),
            ("Total / Mug $45.00", ""),
            ("Pay by card $5", ""),
        ] {
            let found = totals(texts.split(" / "));
            let found: Vec<_> = found.iter().map(Amount::to_string).collect();
            assert_eq!(found.join(" "), wanted, "{texts}");
        }
    }

    #[test]
    fn two_currencies_cannot_be_compared() {
        let of = |word| amount(word).unwrap();
        assert_eq!(of("$20").is_over(of("$19")), Some(true));
        assert_eq!(of("$20").is_over(of("20")), Some(false));
        assert_eq!(of("$20").is_over(of("\u{20ac}19")), None);
    }
}
