//! Sums that openctrl works out alone: "8+3+7+6", "what is 18 percent of 2,450", "add 12 and 30".
//!
//! [`read`] says whether the whole sentence is a sum, and nothing else. [`Sum::answer`] works it out. In doubt there is no answer
//! and the AI gets the sentence: "3.5 - 4.0" can be two versions, "add 8+3 in the calculator" wants the calculator, and "2,450" is
//! two and a half or two thousand, depending on the country.

mod number;
mod read;
#[cfg(test)]
mod tests;

use number::{Fraction, Groups, Writing, Written};

pub(crate) use read::{parts_digits, read};

/// As it was said, with every number as the person wrote it.
#[derive(Clone, Debug, PartialEq)]
pub struct Sum {
    parts: Vec<Part>,
    words: Words,
}

/// What stands around the numbers. It helps to read them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Words {
    None,
    English,
    /// Of India, where everybody writes a point before the tenths.
    Indian,
}

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Number(Amount),
    Sign(Sign),
    Open,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
struct Amount {
    number: Written,
    money: Option<Money>,
}

/// Only its sign, as in "$5" and "5 €".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Money {
    sign: char,
    is_behind: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    Plus,
    Minus,
    Times,
    Over,
    PercentOf,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Value {
    number: Fraction,
    money: Option<Money>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wrong {
    ByZero,
    /// The signs do not fit, the money is not the same, or the numbers are too large.
    NoSum,
}

type Worked = Result<Value, Wrong>;

impl Sum {
    /// The sum and what comes out, such as "8 + 3 = 11". `language` is the one of the system, such as "en-IN". Nothing if the
    /// numbers can be read in two ways and nobody knows which one is meant.
    pub fn answer(&self, language: Option<&str>) -> Option<String> {
        let (value, writing) = match self.worked_out(language)? {
            (Ok(value), writing) => (value, writing),
            (Err(Wrong::ByZero), _) => return Some("Nothing can be divided by zero.".into()),
            (Err(Wrong::NoSum), _) => return None,
        };
        let places = value.money.map(|_| 2);
        let groups = self.groups(writing, language);
        let (digits, is_rounded) = value.number.show(writing, groups, places)?;
        let result = match value.money {
            Some(money) => money.beside(&digits),
            None => digits,
        };
        let minus = if value.number.is_negative() { "-" } else { "" };
        let rounded = if is_rounded { ", rounded" } else { "" };
        Some(format!("{} = {minus}{result}{rounded}", self.as_said()))
    }

    /// Most numbers can only be read in one way, whatever the country.
    fn worked_out(&self, language: Option<&str>) -> Option<(Worked, Writing)> {
        let of_system = language.and_then(number::of_language);
        let usual = match self.words {
            // So "2,45" is no number there.
            Words::Indian => return Some((self.value(Writing::Point), Writing::Point)),
            // Whoever says it in English may also write the number so, whatever the computer does.
            Words::English => of_system.filter(|it| *it == Writing::Point),
            Words::None => of_system,
        };
        let (point, comma) = (self.value(Writing::Point), self.value(Writing::Comma));
        match (point, comma) {
            (point, comma) if point == comma => Some((point, usual.unwrap_or(Writing::Point))),
            (point, Err(Wrong::NoSum)) => Some((point, Writing::Point)),
            (Err(Wrong::NoSum), comma) => Some((comma, Writing::Comma)),
            (point, comma) => usual.map(|it| match it {
                Writing::Point => (point, it),
                Writing::Comma => (comma, it),
            }),
        }
    }

    /// Whether it can be worked out at all, if only somebody knows how to read the numbers.
    fn is_one(&self) -> bool {
        [Writing::Point, Writing::Comma]
            .iter()
            .any(|writing| self.value(*writing) != Err(Wrong::NoSum))
    }

    /// As the person holds the digits together. If they do not, neither does the result.
    fn groups(&self, writing: Writing, language: Option<&str>) -> Option<Groups> {
        let written = self.parts.iter().filter_map(|part| match part {
            Part::Number(amount) => amount.number.groups(writing),
            _ => None,
        });
        let written: Vec<_> = written.collect();
        let certain = written.iter().copied().flatten().next();
        let usual = || match (self.words, language) {
            (Words::Indian, _) => Groups::Lakhs,
            (_, language) => language.map_or(Groups::Threes, number::groups_of),
        };
        (!written.is_empty()).then(|| certain.unwrap_or_else(usual))
    }

    fn as_said(&self) -> String {
        let mut said = String::new();
        // Before a number, a minus belongs to it: "-5 + 3".
        let mut is_after_number = false;
        for part in &self.parts {
            match part {
                Part::Number(Amount { number, money }) => match money {
                    Some(money) => said.push_str(&money.beside(&number.0)),
                    None => said.push_str(&number.0),
                },
                Part::Sign(Sign::Minus) if !is_after_number => said.push('-'),
                Part::Sign(Sign::PercentOf) => said.push_str("% of "),
                Part::Sign(sign) => {
                    let sign = match sign {
                        Sign::Plus => '+',
                        Sign::Times => '×',
                        Sign::Over => '÷',
                        Sign::Minus | Sign::PercentOf => '-',
                    };
                    said.extend([' ', sign, ' ']);
                }
                Part::Open => said.push('('),
                Part::Close => said.push(')'),
            }
            is_after_number = matches!(part, Part::Number(_) | Part::Close);
        }
        said
    }

    fn value(&self, writing: Writing) -> Worked {
        let mut rest = Rest {
            parts: &self.parts,
            writing,
        };
        let value = rest.sum()?;
        rest.parts.is_empty().then_some(value).ok_or(Wrong::NoSum)
    }
}

/// What is not worked out yet. As in school: first brackets, then times and over, then plus and minus.
struct Rest<'a> {
    parts: &'a [Part],
    writing: Writing,
}

impl Rest<'_> {
    fn next_sign(&mut self, of: &[Sign]) -> Option<Sign> {
        let (Part::Sign(sign), rest) = self.parts.split_first()? else {
            return None;
        };
        of.contains(sign).then(|| {
            self.parts = rest;
            *sign
        })
    }

    fn sum(&mut self) -> Worked {
        let mut all = self.product()?;
        while let Some(sign) = self.next_sign(&[Sign::Plus, Sign::Minus]) {
            all = all.with(sign, self.product()?)?;
        }
        Ok(all)
    }

    fn product(&mut self) -> Worked {
        let mut all = self.one()?;
        while let Some(sign) = self.next_sign(&[Sign::Times, Sign::Over, Sign::PercentOf]) {
            all = all.with(sign, self.one()?)?;
        }
        Ok(all)
    }

    fn one(&mut self) -> Worked {
        let (first, rest) = self.parts.split_first().ok_or(Wrong::NoSum)?;
        self.parts = rest;
        match first {
            Part::Number(Amount { number, money }) => Ok(Value {
                number: number.value(self.writing).ok_or(Wrong::NoSum)?,
                money: *money,
            }),
            Part::Sign(Sign::Minus) => {
                let value = self.one()?;
                Ok(Value {
                    number: value.number.negative(),
                    ..value
                })
            }
            Part::Open => {
                let value = self.sum()?;
                match self.parts.split_first() {
                    Some((Part::Close, rest)) => self.parts = rest,
                    _ => return Err(Wrong::NoSum),
                }
                Ok(value)
            }
            Part::Sign(_) | Part::Close => Err(Wrong::NoSum),
        }
    }
}

impl Value {
    fn with(self, sign: Sign, other: Value) -> Worked {
        let (a, b) = (self.number, other.number);
        let number = match sign {
            Sign::Plus => a.plus(b),
            Sign::Minus => a.plus(b.negative()),
            Sign::Times => a.times(b),
            Sign::Over if b.is_zero() => return Err(Wrong::ByZero),
            Sign::Over => a.over(b),
            Sign::PercentOf => a.percent().and_then(|it| it.times(b)),
        };
        let is_same = self.money.map(|it| it.sign) == other.money.map(|it| it.sign);
        let money = match (sign, self.money, other.money) {
            (Sign::Plus | Sign::Minus, money, _) if is_same => money,
            // Three times five dollars, and a part of it.
            (Sign::Times | Sign::PercentOf, None, money) => money,
            (Sign::Times | Sign::Over, money, None) => money,
            // How often it fits.
            (Sign::Over, Some(_), Some(_)) if is_same => None,
            _ => return Err(Wrong::NoSum),
        };
        let number = number.ok_or(Wrong::NoSum)?;
        Ok(Value { number, money })
    }
}

impl Money {
    fn beside(self, digits: &str) -> String {
        match self {
            Money {
                sign,
                is_behind: true,
            } => format!("{digits} {sign}"),
            Money { sign, .. } => format!("{sign}{digits}"),
        }
    }
}
