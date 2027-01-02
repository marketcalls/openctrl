//! Numbers as people write them, and reckoning with them exactly. A number of the computer would say that 0.1 and 0.2 are
//! 0.30000000000000004, so every value here is a fraction of two whole numbers.

/// Which sign stands before the tenths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Writing {
    /// "2,450.5"
    Point,
    /// "2.450,5"
    Comma,
}

/// How the digits of a large number stand together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Groups {
    /// "1,000,000"
    Threes,
    /// "10,00,000", as in India.
    Lakhs,
}

/// Nothing if people there write in both ways, or if nobody here knows.
pub(super) fn of_language(code: &str) -> Option<Writing> {
    const POINT: &str = "hi mr ta te kn ml bn gu pa ne or as ur sa si ja zh ko th he";
    const COMMA: &str = "de fr it pt nl ru uk pl cs sk hu ro bg el tr da nb no nn sv fi et lv lt sl hr sr bs mk sq id vi ca eu gl is be kk az ka hy";
    // English and Spanish are spoken in countries that write in different ways.
    const ENGLISH: &str = "US GB IN AU CA NZ IE SG MY PH HK PK LK NG KE IL";
    const SPANISH_POINT: &str = "MX US PR DO GT HN NI PA PE SV";
    const SPANISH_COMMA: &str = "ES AR CL CO UY PY VE EC BO CR CU";
    let mut parts = code.split(['-', '_']);
    let language = parts.next()?.to_lowercase();
    // "zh-Hans-CN" also names the letters.
    let region = parts.next_back().filter(|it| it.len() <= 3);
    let has = |all: &str, one: &str| all.split(' ').any(|it| it == one);
    let is_in = |all: &str| region.is_some_and(|it| has(all, it));
    match language.as_str() {
        "en" if region.is_none() || is_in(ENGLISH) => Some(Writing::Point),
        "es" if is_in(SPANISH_POINT) => Some(Writing::Point),
        "es" if is_in(SPANISH_COMMA) => Some(Writing::Comma),
        "en" | "es" => None,
        // In Switzerland it depends on the city and on what is counted.
        _ if is_in("CH LI") => None,
        language if has(POINT, language) => Some(Writing::Point),
        language if has(COMMA, language) => Some(Writing::Comma),
        _ => None,
    }
}

pub(super) fn groups_of(code: &str) -> Groups {
    let region = code.rsplit(['-', '_']).next().unwrap_or_default();
    match region {
        "IN" | "PK" | "BD" | "NP" => Groups::Lakhs,
        _ => Groups::Threes,
    }
}

/// A number as it was written, in the digits 0 to 9.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Written(pub String);

impl Written {
    /// Nothing if nobody writes a number so, such as "1,23" where the comma holds thousands apart, or "007".
    pub fn value(&self, writing: Writing) -> Option<Fraction> {
        const MOST_DIGITS: usize = 18;
        let (between, point) = writing.signs();
        let (whole, part) = self.0.split_once(point).unwrap_or((&self.0, ""));
        let groups: Vec<_> = whole.split(between).collect();
        let is_plain = part.bytes().all(|it| it.is_ascii_digit());
        let digits = groups.concat() + part;
        let begins_well = groups[0].len() == 1 || !groups[0].starts_with('0');
        if !is_plain || !begins_well || digits.len() > MOST_DIGITS {
            return None;
        }
        if groups.len() > 1 && !is_in_threes(&groups) && !is_in_lakhs(&groups) {
            return None;
        }
        let below = 10_i128.checked_pow(u32::try_from(part.len()).ok()?)?;
        Fraction::new(digits.parse().ok()?, below)
    }

    /// How it holds the digits together, and whether only one way fits.
    pub fn groups(&self, writing: Writing) -> Option<Option<Groups>> {
        let (between, point) = writing.signs();
        let whole = self.0.split(point).next()?;
        let groups: Vec<_> = whole.split(between).collect();
        if groups.len() < 2 {
            return None;
        }
        Some(match (is_in_threes(&groups), is_in_lakhs(&groups)) {
            (true, false) => Some(Groups::Threes),
            (false, true) => Some(Groups::Lakhs),
            _ => None,
        })
    }
}

fn is_in_threes(groups: &[&str]) -> bool {
    groups[0].len() <= 3 && groups[1..].iter().all(|it| it.len() == 3)
}

fn is_in_lakhs(groups: &[&str]) -> bool {
    let (Some(last), between) = (groups.last(), &groups[1..groups.len() - 1]) else {
        return false;
    };
    groups[0].len() <= 2 && last.len() == 3 && between.iter().all(|it| it.len() == 2)
}

impl Writing {
    /// What stands between the thousands, and what before the tenths.
    fn signs(self) -> (char, char) {
        match self {
            Writing::Point => (',', '.'),
            Writing::Comma => ('.', ','),
        }
    }
}

/// Always as small as possible, and the part below is never zero or less. Every step says nothing if the numbers get too large.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fraction {
    above: i128,
    below: i128,
}

impl Fraction {
    fn new(above: i128, below: i128) -> Option<Fraction> {
        let common = common_divisor(above.checked_abs()?, below.checked_abs()?);
        let common = if below < 0 { -common } else { common };
        Some(Fraction {
            above: above.checked_div(common)?,
            below: below.checked_div(common)?,
        })
        .filter(|it| it.below > 0)
    }

    pub fn is_zero(self) -> bool {
        self.above == 0
    }

    pub fn is_negative(self) -> bool {
        self.above < 0
    }

    pub fn negative(self) -> Fraction {
        Fraction {
            above: -self.above,
            ..self
        }
    }

    pub fn plus(self, other: Fraction) -> Option<Fraction> {
        let left = self.above.checked_mul(other.below)?;
        let right = other.above.checked_mul(self.below)?;
        Fraction::new(
            left.checked_add(right)?,
            self.below.checked_mul(other.below)?,
        )
    }

    pub fn times(self, other: Fraction) -> Option<Fraction> {
        let above = self.above.checked_mul(other.above)?;
        Fraction::new(above, self.below.checked_mul(other.below)?)
    }

    pub fn over(self, other: Fraction) -> Option<Fraction> {
        self.times(Fraction::new(other.below, other.above)?)
    }

    pub fn percent(self) -> Option<Fraction> {
        Fraction::new(self.above, self.below.checked_mul(100)?)
    }

    /// The digits without the sign, and whether they had to be rounded. `places` says how many tenths it has to have, as for money.
    pub fn show(
        self,
        writing: Writing,
        groups: Option<Groups>,
        places: Option<u32>,
    ) -> Option<(String, bool)> {
        let above = self.above.checked_abs()?;
        let needed = self.places();
        let places = match (places, needed) {
            (Some(_), Some(0)) => 0,
            (Some(places), _) => places,
            (None, Some(needed)) => needed,
            (None, None) => self.places_to_tell(),
        };
        let all = above.checked_mul(10_i128.checked_pow(places)?)?;
        // Half of it goes up, as in school.
        let twice = all.checked_mul(2)?.checked_add(self.below)?;
        let digits = (twice / self.below.checked_mul(2)?).to_string();
        let places = usize::try_from(places).ok()?;
        let digits = format!("{digits:0>width$}", width = places + 1);
        let (whole, part) = digits.split_at(digits.len() - places);
        let (between, point) = writing.signs();
        let whole = groups.map_or(whole.into(), |groups| groups.apart(whole, between));
        let shown = match part {
            "" => whole,
            part => format!("{whole}{point}{part}"),
        };
        Some((shown, all % self.below != 0))
    }

    /// How many digits it needs behind the point. Nothing if they never end, or if nobody would read so many.
    fn places(self) -> Option<u32> {
        const MOST: u32 = 12;
        (0..=MOST).find(|places| 10_i128.pow(*places) % self.below == 0)
    }

    /// Two, or so many that three digits say something: 0.00333.
    fn places_to_tell(self) -> u32 {
        const MOST: u32 = 12;
        let tells = |places: &u32| {
            let all = self.above.checked_abs();
            let all = all.and_then(|it| it.checked_mul(10_i128.pow(*places)));
            all.is_none_or(|it| it / self.below >= 100)
        };
        (2..MOST).find(tells).unwrap_or(MOST)
    }
}

fn common_divisor(a: i128, b: i128) -> i128 {
    if b == 0 { a } else { common_divisor(b, a % b) }
}

impl Groups {
    fn apart(self, digits: &str, between: char) -> String {
        let length = digits.len();
        let begins = |left: usize| match self {
            Groups::Threes => left.is_multiple_of(3),
            Groups::Lakhs => left == 3 || left > 3 && (left - 3).is_multiple_of(2),
        };
        let mut all = String::with_capacity(length * 2);
        for (place, digit) in digits.chars().enumerate() {
            if place > 0 && begins(length - place) {
                all.push(between);
            }
            all.push(digit);
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_country_decides_where_a_language_is_not_enough() {
        for (code, writing) in [
            ("en", Some(Writing::Point)),
            ("en-IN", Some(Writing::Point)),
            ("hi-IN", Some(Writing::Point)),
            ("ta", Some(Writing::Point)),
            ("zh-Hans-CN", Some(Writing::Point)),
            ("de", Some(Writing::Comma)),
            ("pt-BR", Some(Writing::Comma)),
            ("es-ES", Some(Writing::Comma)),
            ("es-MX", Some(Writing::Point)),
            ("es", None),
            ("en-DE", None),
            ("fr-CH", None),
            ("xx-XX", None),
            ("", None),
        ] {
            assert_eq!(of_language(code), writing, "{code}");
        }
    }

    #[test]
    fn digits_stand_together_as_people_write_them() {
        for (digits, threes, lakhs) in [
            ("5", "5", "5"),
            ("450", "450", "450"),
            ("2450", "2,450", "2,450"),
            ("150000", "150,000", "1,50,000"),
            ("12345678", "12,345,678", "1,23,45,678"),
        ] {
            assert_eq!(Groups::Threes.apart(digits, ','), threes);
            assert_eq!(Groups::Lakhs.apart(digits, ','), lakhs);
        }
    }
}
