//! Whether a sentence is a sum and nothing else.

use super::{Amount, Money, Part, Sign, Sum, Words, Written};
use crate::answer::one_number;
use crate::everyday::fits;
use crate::indian;
use crate::privacy::digit;

/// Whether two digits belong to a sum or to a broken number, as in "1 + 1" and "3.5". Whoever looks for the number of something and
/// reads only the words would find 11 and 35.
pub(crate) fn parts_digits(text: &str) -> bool {
    let all: Vec<char> = text.chars().collect();
    let has_digit = |c: Option<&char>| c.is_some_and(|it| it.is_numeric());
    let is_it = |(at, c): (usize, &char)| {
        let (before, after) = (&all[..at], &all[at + 1..]);
        if *c == '.' {
            return has_digit(before.last()) && has_digit(after.first());
        }
        let is_sign = ['+', '-', '−', '–', '*', '×', '/', '÷'].contains(c);
        let is_part = |c: &&char| !c.is_whitespace();
        is_sign
            && has_digit(before.iter().rev().find(is_part))
            && has_digit(after.iter().find(is_part))
    };
    all.iter().enumerate().any(is_it)
}

/// A number, a word or a sign of the sentence.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Number(Amount),
    /// Without capitals and apostrophes.
    Word(String),
    Sign(Sign, Look),
    Open,
    Close,
    Percent,
    Comma,
    Equals,
    Money(char),
}

/// How a sign was written. It tells a sum from a date.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    /// "Plus"
    Word,
    /// "*", which nobody writes between two numbers for anything else.
    Star,
    /// "12-30"
    Close,
    /// "12 - 30"
    Apart,
}

/// How clearly they want to know what comes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd)]
enum Asked {
    Not,
    /// "What is" can also ask what a name means: "what is 24/7".
    Perhaps,
    Surely,
}

/// Nobody says a longer one in one breath.
const MOST_PIECES: usize = 60;

/// Nothing if there is a word more in it, or if it can be a date, a range, a size or anything else.
pub(crate) fn read(text: &str) -> Option<Sum> {
    let has_number = text.chars().any(char::is_numeric) || in_words(text);
    has_number.then_some(())?;
    let pieces = pieces(text)?;
    (pieces.len() <= MOST_PIECES).then_some(())?;
    let has_words = pieces.iter().any(|it| {
        matches!(
            it,
            Piece::Word(_) | Piece::Percent | Piece::Sign(_, Look::Word)
        )
    });
    let words = match has_words {
        true => Words::English,
        false => Words::None,
    };
    let english = || sum(&with_numbers(&pieces), ENGLISH, added, words);
    let indian = || {
        let pieces = in_indian(&pieces)?;
        sum(&pieces, INDIAN, added_in_indian, Words::Indian)
    };
    english().or_else(indian).filter(Sum::is_one)
}

fn in_words(text: &str) -> bool {
    let mut words = text.split(|c: char| !c.is_alphanumeric());
    words.any(|word| one_number(&word.to_lowercase()).is_some())
}

/// What the numbers of a sentence have to do with each other. The first one counts as 0.
struct Shape {
    patterns: &'static [&'static str],
    first: usize,
    sign: Sign,
    second: Second,
}

enum Second {
    The(usize),
    Is(&'static str),
}

const fn shape(
    patterns: &'static [&'static str],
    first: usize,
    sign: Sign,
    second: Second,
) -> Shape {
    Shape {
        patterns,
        first,
        sign,
        second,
    }
}

/// `#` is a number. The rest is as in the lists of everyday words.
const ENGLISH: &[Shape] = &[
    shape(&["# % of #"], 0, Sign::PercentOf, Second::The(1)),
    shape(&["half of #"], 0, Sign::Over, Second::Is("2")),
    shape(&["third of #"], 0, Sign::Over, Second::Is("3")),
    shape(&["quarter of #"], 0, Sign::Over, Second::Is("4")),
    shape(
        &[
            "subtract # from #",
            "take # [away] from #",
            "take away # from #",
        ],
        1,
        Sign::Minus,
        Second::The(0),
    ),
    shape(
        &["multiply # by|with|and #", "product of # and #"],
        0,
        Sign::Times,
        Second::The(1),
    ),
    shape(&["divide # by #"], 0, Sign::Over, Second::The(1)),
];

/// The words are those of [`indian::sums`], where each language says them in its own way.
const INDIAN: &[Shape] = &[
    shape(
        &["# of|at # %", "# of|at # % of"],
        1,
        Sign::PercentOf,
        Second::The(0),
    ),
    shape(&["# % # of"], 0, Sign::PercentOf, Second::The(1)),
    shape(&["# of|at half"], 0, Sign::Over, Second::Is("2")),
    shape(&["# from|by # subtract"], 0, Sign::Minus, Second::The(1)),
    shape(&["# to|and # by multiply"], 0, Sign::Times, Second::The(1)),
    shape(&["# to # by divide"], 0, Sign::Over, Second::The(1)),
];

type Added = fn(&[Piece]) -> Option<Vec<Part>>;

fn sum(pieces: &[Piece], shapes: &[Shape], added: Added, words: Words) -> Option<Sum> {
    let (pieces, asked) = without_asking(pieces);
    let parts = with_signs(&pieces, asked)
        .or_else(|| added(&pieces))
        .or_else(|| of_shape(&pieces, shapes))?;
    Some(Sum { parts, words })
}

fn of_shape(pieces: &[Piece], shapes: &[Shape]) -> Option<Vec<Part>> {
    let said: Option<Vec<_>> = pieces.iter().map(Piece::name).collect();
    let said = said?;
    let is_it = |shape: &&Shape| shape.patterns.iter().any(|it| fits(it, &said));
    let shape = shapes.iter().find(is_it)?;
    let numbers: Vec<_> = pieces.iter().filter_map(Piece::number).collect();
    let number = |place: usize| Some(Part::Number((*numbers.get(place)?).clone()));
    let second = match shape.second {
        Second::The(place) => number(place)?,
        Second::Is(digits) => Part::Number(Amount {
            number: Written(digits.into()),
            money: None,
        }),
    };
    Some(vec![number(shape.first)?, Part::Sign(shape.sign), second])
}

/// "Add 12 and 30", "add up 3, 4 and 5" and "the total of 1310 745 2280 and 95".
fn added(pieces: &[Piece]) -> Option<Vec<Part>> {
    let list = match pieces {
        [Piece::Word(add), list @ ..] if add == "add" => list,
        [Piece::Word(sum), Piece::Word(of), list @ ..]
            if ["sum", "total"].contains(&sum.as_str()) && of == "of" =>
        {
            list
        }
        _ => return None,
    };
    // "Add 12 to 30", but not "add 3 and 4 to 5".
    if let [Piece::Number(one), Piece::Word(to), Piece::Number(two)] = list
        && to == "to"
    {
        let (one, two) = (Part::Number(one.clone()), Part::Number(two.clone()));
        return Some(vec![one, Part::Sign(Sign::Plus), two]);
    }
    all_of(list).or_else(|| with_signs(list, Asked::Surely))
}

fn added_in_indian(pieces: &[Piece]) -> Option<Vec<Part>> {
    let (Piece::Word(add), list) = pieces.split_last()? else {
        return None;
    };
    (add == "add").then_some(())?;
    // "12 और 30 का जोड़"
    let list = match list {
        [list @ .., Piece::Word(of)] if of == "of" => list,
        list => list,
    };
    // "12 में 30 जोड़ो"
    if let [Piece::Number(one), Piece::Word(into), Piece::Number(two)] = list
        && ["at", "to"].contains(&into.as_str())
    {
        let (one, two) = (Part::Number(one.clone()), Part::Number(two.clone()));
        return Some(vec![one, Part::Sign(Sign::Plus), two]);
    }
    // In Tamil, "and" stands behind each of them.
    let list = match list {
        [list @ .., Piece::Word(and)] if and == "and" => list,
        list => list,
    };
    all_of(list).or_else(|| with_signs(list, Asked::Surely))
}

/// Numbers one after the other, with a comma or "and" between them, or nothing.
fn all_of(list: &[Piece]) -> Option<Vec<Part>> {
    let is_between = |piece: &Piece| match piece {
        Piece::Comma => true,
        Piece::Word(word) => word == "and",
        _ => false,
    };
    let mut parts = Vec::new();
    let mut last: Option<&Amount> = None;
    let mut is_parted = false;
    for piece in list {
        match piece {
            Piece::Number(amount) => {
                if let Some(last) = last {
                    // "12 450" can be one number.
                    let is_one = last.number.0.len() <= 3 && amount.number.0.len() == 3;
                    (is_parted || !is_one).then_some(())?;
                    parts.push(Part::Sign(Sign::Plus));
                }
                parts.push(Part::Number(amount.clone()));
                (last, is_parted) = (Some(amount), false);
            }
            piece if is_between(piece) && last.is_some() => is_parted = true,
            _ => return None,
        }
    }
    let is_over = !is_parted && parts.len() > 1;
    is_over.then_some(parts)
}

/// Only numbers, signs and brackets.
fn with_signs(pieces: &[Piece], asked: Asked) -> Option<Vec<Part>> {
    is_meant(pieces, asked).then_some(())?;
    let part = |piece: &Piece| {
        Some(match piece {
            Piece::Number(amount) => Part::Number(amount.clone()),
            Piece::Sign(sign, _) => Part::Sign(*sign),
            Piece::Open => Part::Open,
            Piece::Close => Part::Close,
            _ => return None,
        })
    };
    pieces.iter().map(part).collect()
}

/// "12-30" can be a range, "3.5 - 4.0" two versions, "1/2" a day, "4 x 4" a size and "9-5" the time at work.
fn is_meant(pieces: &[Piece], asked: Asked) -> bool {
    let signs = pieces.iter().enumerate().filter_map(|(at, piece)| {
        let Piece::Sign(sign, look) = piece else {
            return None;
        };
        let before = at.checked_sub(1).map(|it| &pieces[it]);
        let is_between = matches!(before, Some(Piece::Number(_) | Piece::Close));
        // The one of "-5" belongs to the number.
        (is_between || *sign != Sign::Minus).then_some((*sign, *look))
    });
    let signs: Vec<_> = signs.collect();
    let has = |of: &[Sign]| signs.iter().any(|(sign, _)| of.contains(sign));
    let has_look = |look: Look| signs.iter().any(|(_, it)| *it == look);
    // Nobody hears where the brackets are: "2 plus 3 times 4".
    let is_mixed = has(&[Sign::Plus, Sign::Minus]) && has(&[Sign::Times, Sign::Over]);
    if signs.is_empty() || is_mixed && has_look(Look::Word) {
        return false;
    }
    if asked == Asked::Surely {
        return true;
    }
    let is_date = |pair: &[(Sign, Look)]| {
        matches!(pair, [(Sign::Over, Look::Close), (Sign::Over, Look::Close)])
    };
    // "555-1234 + 1" is a telephone number and something more.
    if has_look(Look::Close) && has_look(Look::Apart) || signs.windows(2).any(is_date) {
        return false;
    }
    let is_certain = |(sign, look): &(Sign, Look)| {
        matches!(look, Look::Word | Look::Star) || *sign == Sign::Plus
    };
    if signs.iter().any(is_certain) {
        return true;
    }
    asked == Asked::Perhaps && !has_look(Look::Close)
}

/// What is said around a sum. The longer ones first.
const ASKS: [(&[&str], Asked); 15] = [
    (&["how", "much", "does"], Asked::Surely),
    (&["how", "much", "do"], Asked::Surely),
    (&["how", "much", "is"], Asked::Surely),
    (&["how", "much", "are"], Asked::Surely),
    (&["work", "out"], Asked::Surely),
    (&["calculate"], Asked::Surely),
    (&["compute"], Asked::Surely),
    (&["solve"], Asked::Surely),
    (&["what", "does"], Asked::Perhaps),
    (&["what", "do"], Asked::Perhaps),
    (&["what", "is"], Asked::Perhaps),
    (&["what", "are"], Asked::Perhaps),
    (&["whats"], Asked::Perhaps),
    (&["tell", "me"], Asked::Perhaps),
    (&["do", "you", "know"], Asked::Perhaps),
];
const ASKS_AT_THE_END: [(&[&str], Asked); 11] = [
    (&["is", "equal", "to"], Asked::Surely),
    (&["is", "how", "much"], Asked::Surely),
    (&["how", "much", "is"], Asked::Surely),
    (&["how", "much"], Asked::Surely),
    (&["equals"], Asked::Surely),
    (&["equal"], Asked::Surely),
    (&["make"], Asked::Perhaps),
    (&["is", "what"], Asked::Surely),
    (&["in", "total"], Asked::Surely),
    (&["altogether"], Asked::Surely),
    // What the words for it in the languages of India become.
    (&["asks"], Asked::Surely),
];

fn without_asking(pieces: &[Piece]) -> (Vec<Piece>, Asked) {
    let is = |piece: &Piece, word: &str| matches!(piece, Piece::Word(it) if it == word);
    let all_are = |pieces: &[Piece], words: &[&str]| {
        pieces.len() == words.len() && pieces.iter().zip(words).all(|(it, word)| is(it, word))
    };
    let says_nothing = |piece: &Piece| ["the", "a", "an", "up"].iter().any(|it| is(piece, it));
    let mut rest: Vec<Piece> = pieces
        .iter()
        .filter(|it| !says_nothing(it))
        .cloned()
        .collect();
    let mut asked = Asked::Not;
    let more = |one: Asked, other: Asked| if other > one { other } else { one };
    while let Some((words, how)) = ASKS
        .iter()
        .find(|(words, _)| rest.get(..words.len()).is_some_and(|it| all_are(it, words)))
    {
        rest.drain(..words.len());
        asked = more(asked, *how);
    }
    loop {
        if rest.last() == Some(&Piece::Equals) {
            rest.pop();
            asked = Asked::Surely;
            continue;
        }
        let ends = |words: &&[&str]| {
            let begin = rest.len().checked_sub(words.len());
            begin.is_some_and(|begin| all_are(&rest[begin..], words))
        };
        let Some((words, how)) = ASKS_AT_THE_END.iter().find(|(words, _)| ends(words)) else {
            return (rest, asked);
        };
        rest.truncate(rest.len() - words.len());
        asked = more(asked, *how);
    }
}

impl Piece {
    fn number(&self) -> Option<&Amount> {
        match self {
            Piece::Number(amount) => Some(amount),
            _ => None,
        }
    }

    /// As in the patterns. Signs are for [`with_signs`] only.
    fn name(&self) -> Option<&str> {
        match self {
            Piece::Number(_) => Some("#"),
            Piece::Percent => Some("%"),
            Piece::Word(word) => Some(word),
            _ => None,
        }
    }
}

/// With "twenty five" as 25, and the words for signs as signs.
fn with_numbers(pieces: &[Piece]) -> Vec<Piece> {
    let mut all = Vec::with_capacity(pieces.len());
    let mut rest = pieces;
    while let Some(first) = rest.first() {
        let word = |piece: &Piece| match piece {
            Piece::Word(word) => Some(word.clone()),
            _ => None,
        };
        let words: Vec<_> = rest.iter().take(3).map_while(word).collect();
        let (piece, length) = named(&words).unwrap_or((first.clone(), 1));
        all.push(piece);
        rest = &rest[length..];
    }
    all
}

/// What the first words say, and how many they are.
fn named(words: &[String]) -> Option<(Piece, usize)> {
    const SIGNS: [(&[&str], Sign); 5] = [
        (&["plus"], Sign::Plus),
        (&["minus"], Sign::Minus),
        (&["times"], Sign::Times),
        (&["multiplied", "by"], Sign::Times),
        (&["divided", "by"], Sign::Over),
    ];
    let begins = |of: &[&str]| words.len() >= of.len() && of.iter().zip(words).all(|(a, b)| a == b);
    if begins(&["percent"]) {
        return Some((Piece::Percent, 1));
    }
    if begins(&["per", "cent"]) {
        return Some((Piece::Percent, 2));
    }
    if let Some((of, sign)) = SIGNS.iter().find(|(of, _)| begins(of)) {
        return Some((Piece::Sign(*sign, Look::Word), of.len()));
    }
    let first = one_number(words.first()?)?;
    let one = words.get(1).and_then(|word| one_number(word));
    let (number, length) = match one {
        Some(one @ 1..=9) if first >= 20 && first % 10 == 0 => (first + one, 2),
        _ => (first, 1),
    };
    let number = Written(number.to_string());
    let money = None;
    Some((Piece::Number(Amount { number, money }), length))
}

/// With the words that [`indian::sums`] knows. Nothing if there is another one, or none of them.
fn in_indian(pieces: &[Piece]) -> Option<Vec<Piece>> {
    let mut all = Vec::with_capacity(pieces.len());
    let mut has_indian = false;
    let mut rest = pieces;
    while let Some(first) = rest.first() {
        let Piece::Word(_) = first else {
            all.push(first.clone());
            rest = &rest[1..];
            continue;
        };
        let words: Vec<_> = rest
            .iter()
            .map_while(|piece| match piece {
                Piece::Word(word) => Some(word.as_str()),
                _ => None,
            })
            .collect();
        let (said, length) = indian::sums::first_of(&words)?;
        has_indian |= !words[0].is_ascii() || !["plus", "minus", "percent"].contains(&words[0]);
        all.push(match said {
            "%" => Piece::Percent,
            "+" => Piece::Sign(Sign::Plus, Look::Word),
            "-" => Piece::Sign(Sign::Minus, Look::Word),
            "*" => Piece::Sign(Sign::Times, Look::Word),
            word => Piece::Word(word.into()),
        });
        rest = &rest[length..];
    }
    has_indian.then_some(all)
}

/// Nothing if there is a sign in it that no sum has.
fn pieces(text: &str) -> Option<Vec<Piece>> {
    let text = text.trim_end().trim_end_matches(['.', '!', '?', '।', ' ']);
    let letters: Vec<char> = text
        .chars()
        .filter(|c| !('\u{200b}'..='\u{200d}').contains(c))
        .collect();
    let mut all: Vec<Piece> = Vec::new();
    let mut at = 0;
    while let Some(&c) = letters.get(at) {
        let next = letters.get(at + 1).copied().unwrap_or(' ');
        let before = at.checked_sub(1).map_or(' ', |it| letters[it]);
        let look = match before.is_whitespace() && next.is_whitespace() {
            true => Look::Apart,
            false => Look::Close,
        };
        if as_digit(c).is_some() {
            let (number, length) = number(&letters[at..]);
            let money = None;
            all.push(Piece::Number(Amount { number, money }));
            at += length;
            continue;
        }
        if is_letter(c) {
            let word = letters[at..].iter();
            let word: String = word
                .take_while(|c| is_letter(**c) || ['\'', '\u{2019}'].contains(*c))
                .collect();
            at += word.chars().count();
            // "Rs." stands before the number.
            let is_rupees = word.eq_ignore_ascii_case("rs");
            at += usize::from(is_rupees && letters.get(at) == Some(&'.'));
            let word = word.to_lowercase().replace(['\'', '\u{2019}'], "");
            all.push(match &word[..] {
                "rs" => Piece::Money('₹'),
                // "4 x 4" is written, and nobody says it so. "4x4" is also a kind of car.
                "x" => Piece::Sign(Sign::Times, look),
                _ => Piece::Word(word),
            });
            continue;
        }
        at += 1;
        all.push(match c {
            c if c.is_whitespace() => continue,
            '+' => Piece::Sign(Sign::Plus, look),
            // "Twenty-five" and "2450-ல்"
            '-' if is_letter(before) || is_letter(next) => continue,
            '-' | '−' | '–' => Piece::Sign(Sign::Minus, look),
            '*' => Piece::Sign(Sign::Times, Look::Star),
            '×' => Piece::Sign(Sign::Times, look),
            '/' | '÷' => Piece::Sign(Sign::Over, look),
            '(' => Piece::Open,
            ')' => Piece::Close,
            '%' => Piece::Percent,
            ',' => Piece::Comma,
            '=' => Piece::Equals,
            '$' | '€' | '£' | '¥' | '₹' => Piece::Money(c),
            _ => return None,
        });
    }
    with_money(all)
}

/// Letters, and the signs for vowels in the scripts of India, which count as no letters elsewhere.
fn is_letter(c: char) -> bool {
    c.is_alphabetic() || ('\u{0900}'..='\u{0dff}').contains(&c) && as_digit(c).is_none()
}

fn as_digit(c: char) -> Option<char> {
    if c.is_ascii_digit() {
        Some(c)
    } else {
        digit(c)
    }
}

/// The number at the beginning, and how long it is. A point or a comma belongs to it if a digit follows at once.
fn number(letters: &[char]) -> (Written, usize) {
    let mut written = String::new();
    for (at, c) in letters.iter().enumerate() {
        let next = letters.get(at + 1).copied().and_then(as_digit);
        match as_digit(*c) {
            Some(digit) => written.push(digit),
            None if ['.', ','].contains(c) && next.is_some() => written.push(*c),
            None => return (Written(written), at),
        }
    }
    (Written(written), letters.len())
}

/// "$5" and "5 €" as one number with its money. Nothing if a sign of money stands alone.
fn with_money(pieces: Vec<Piece>) -> Option<Vec<Piece>> {
    let mut all: Vec<Piece> = Vec::with_capacity(pieces.len());
    let mut before = None;
    for piece in pieces {
        match (piece, before.take(), all.last_mut()) {
            (Piece::Number(amount), Some(sign), _) => all.push(Piece::Number(Amount {
                money: Some(Money {
                    sign,
                    is_behind: false,
                }),
                ..amount
            })),
            (_, Some(_), _) => return None,
            (Piece::Money(sign), None, Some(Piece::Number(amount))) if amount.money.is_none() => {
                amount.money = Some(Money {
                    sign,
                    is_behind: true,
                });
            }
            (Piece::Money(sign), None, _) => before = Some(sign),
            (piece, None, _) => all.push(piece),
        }
    }
    before.is_none().then_some(all)
}
