//! Amounts of money, as a screen shows them and as a person writes them.

use super::names;
use super::ordered::is_in;

const SIGNS: &str = "$\u{a3}\u{20ac}\u{a5}\u{20b9}\u{20a9}\u{20bd}\u{20ba}\u{20ab}\u{20aa}\u{20bf}";

/// An amount in hundredths, so that nothing is lost to rounding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Amount {
    pub hundredths: u64,
    pub currency: Option<char>,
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
        if let Some(sign) = self.currency {
            write!(f, "{sign}")?;
        }
        write!(f, "{}", self.hundredths / 100)?;
        match self.hundredths % 100 {
            0 => Ok(()),
            rest => write!(f, ".{rest:02}"),
        }
    }
}

/// The sign for a word such as "dollars".
pub(super) fn currency(word: &str) -> Option<char> {
    let mut letters = word.chars();
    if let (Some(sign), None) = (letters.next(), letters.next())
        && SIGNS.contains(sign)
    {
        return Some(sign);
    }
    let word = word.to_lowercase();
    Some(match word.trim_end_matches('.') {
        "dollar" | "dollars" | "usd" | "bucks" => '$',
        "euro" | "euros" | "eur" => '\u{20ac}',
        "pound" | "pounds" | "gbp" => '\u{a3}',
        "rupee" | "rupees" | "rs" | "inr" => '\u{20b9}',
        "yen" | "jpy" => '\u{a5}',
        _ => return None,
    })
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
    let sign = word.chars().find(|c| SIGNS.contains(*c));
    let bare: String = word.chars().filter(|c| !SIGNS.contains(*c)).collect();
    let bare = bare.to_lowercase();
    let bare = bare.trim_end_matches("/-");
    let is_digit = |c: char| c.is_ascii_digit();
    let (from, to) = (bare.find(is_digit)?, bare.rfind(is_digit)? + 1);
    let (before, behind) = (&bare[..from], &bare[to..]);
    let named = match before {
        "" => currency(behind),
        // "US$20"
        _ if sign.is_some() && before.len() < 3 => sign,
        _ => Some(currency(before)?),
    };
    let times = match behind {
        "" => 1,
        _ if currency(behind).is_some() => 1,
        _ => times(behind)?,
    };
    Some(Amount {
        hundredths: hundredths(&bare[from..to])?.checked_mul(times)?,
        currency: sign.or(named),
    })
}

/// The amounts in a text of the screen. A number without a currency and without cents counts only if there is nothing better.
pub(super) fn amounts(text: &str) -> Vec<Amount> {
    let words: Vec<_> = text
        .split_whitespace()
        .map(|word| {
            word.trim_matches(['(', ')', ',', ';', ':'])
                .trim_end_matches('.')
        })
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

/// What the texts say has to be paid in all. It can stand beside its name or in the text behind it.
pub(super) fn totals<'a>(texts: impl IntoIterator<Item = &'a str>) -> Vec<Amount> {
    const OTHER: &str = "savings saved save discount per before excluding points";
    const COUNTED: &str = "item items article articles product products piece pieces unit units thing things night nights day days \
                           guest guests person people adult adults ticket tickets";
    let lines: Vec<_> = texts.into_iter().flat_map(str::lines).collect();
    let in_line = |(at, line): (usize, &&str)| {
        let words: Vec<_> = line.split_whitespace().collect();
        let read = |at: usize| {
            let word = words.get(at).copied().unwrap_or_default();
            names::read(word).words.concat()
        };
        let is_total = |at: &usize| {
            let before = at.checked_sub(1).map(read).unwrap_or_default();
            match read(*at).as_str() {
                "total" => before != "sub",
                "payable" => true,
                "pay" => before == "to",
                "due" => is_in("amount balance total", &before),
                _ => false,
            }
        };
        let name = (0..words.len()).rev().find(is_total)?;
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
            let next = lines.get(at + 1).copied().unwrap_or_default();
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
