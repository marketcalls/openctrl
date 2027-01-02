//! A key that the person copied, so that nobody has to type one. Before it goes anywhere, openctrl knows whose it is: the wrong company
//! would get it, or a password that lay on the clipboard by chance.

use openctrl_core::decisions::KeyOf;
use openctrl_core::screen::Signal;
use openctrl_desktop::keep::{Copied, NotCopied, copied_words};

/// What the person copied, and nothing else of the clipboard.
pub trait Clipboard {
    fn words(&mut self) -> Result<String, NotCopied>;
    /// Whether the words are gone from it now. What the person copied since then stays.
    fn take_away(&mut self) -> bool;
}

/// The one of the system.
pub struct OfTheSystem<'a> {
    signal: &'a Signal,
    copied: Option<Copied>,
}

impl OfTheSystem<'_> {
    pub fn new(signal: &Signal) -> OfTheSystem<'_> {
        OfTheSystem {
            signal,
            copied: None,
        }
    }
}

impl Clipboard for OfTheSystem<'_> {
    fn words(&mut self) -> Result<String, NotCopied> {
        let copied = copied_words(self.signal)?;
        let words = copied.words().to_owned();
        self.copied = Some(copied);
        Ok(words)
    }

    fn take_away(&mut self) -> bool {
        self.copied.take().is_some_and(Copied::take_away)
    }
}

/// Whose key it is, by how it begins. Each company has its own beginnings.
const BEGINNINGS: [(&str, KeyOf); 5] = [
    ("sk-or-", KeyOf::OpenRouter),
    ("sk-proj-", KeyOf::OpenAi),
    ("sk-svcacct-", KeyOf::OpenAi),
    ("AIza", KeyOf::Google),
    ("AQ.", KeyOf::Google),
];
/// In the middle of each key that OpenAI made before it had beginnings for them.
const IN_OLD_ONES: &str = "T3BlbkFJ";
/// Keys of companies that decide nothing here, and for other things than an AI.
const OF_OTHERS: [&str; 10] = [
    "sk-ant-",
    "gsk_",
    "xai-",
    "hf_",
    "pplx-",
    "r8_",
    "ghp_",
    "github_pat_",
    "sk_live_",
    "AKIA",
];
/// The shortest one of these three has 39 letters.
const SHORTEST: usize = 30;
const LONGEST: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    One(KeyOf),
    /// It looks like a key, and nobody can tell of which company.
    Unknown,
    /// Of another company, or no key at all.
    Nobody,
}

pub fn whose(key: &str) -> Whose {
    let fits = |letter: char| letter.is_ascii_alphanumeric() || "-_.".contains(letter);
    let has = |what: fn(&char) -> bool| key.chars().any(|letter| what(&letter));
    let is_key = (SHORTEST..=LONGEST).contains(&key.len())
        && key.chars().all(fits)
        && has(char::is_ascii_digit)
        && has(char::is_ascii_alphabetic);
    if !is_key || OF_OTHERS.iter().any(|it| key.starts_with(it)) {
        return Whose::Nobody;
    }
    let known = BEGINNINGS.iter().find(|(it, _)| key.starts_with(it));
    match known {
        Some((_, whose)) => Whose::One(*whose),
        None if key.starts_with("sk-") && key.contains(IN_OLD_ONES) => Whose::One(KeyOf::OpenAi),
        None => Whose::Unknown,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Put together here, or the look for forgotten keys would find one in this file.
    pub fn made_up(begins: &str) -> String {
        format!("{begins}{}", "a1B2c3D4".repeat(5))
    }

    #[test]
    fn a_key_tells_whose_it_is() {
        for (begins, expected) in [
            ("sk-or-v1-", Whose::One(KeyOf::OpenRouter)),
            ("sk-proj-", Whose::One(KeyOf::OpenAi)),
            ("sk-svcacct-", Whose::One(KeyOf::OpenAi)),
            ("AIza", Whose::One(KeyOf::Google)),
            ("AQ.", Whose::One(KeyOf::Google)),
            ("sk-", Whose::Unknown),
            ("", Whose::Unknown),
            ("sk-ant-api03-", Whose::Nobody),
            ("gsk_", Whose::Nobody),
        ] {
            assert_eq!(whose(&made_up(begins)), expected, "{begins}");
        }
        let old = format!("sk-{}{IN_OLD_ONES}{}", "a1B2".repeat(5), "c3D4".repeat(5));
        assert_eq!(whose(&old), Whose::One(KeyOf::OpenAi));
    }

    /// What lies there by chance goes to nobody.
    #[test]
    fn a_text_or_a_password_is_no_key() {
        for text in [
            "",
            "Dear Sam, thank you for the key to the garden. I put it under the mat.",
            "correct-horse-battery-staple-and-some-more",
            "https://example.com/a-long-address-with-1-number",
            "Blue7Garden",
            "1234567890123456789012345678901234567890",
        ] {
            assert_eq!(whose(text), Whose::Nobody, "{text}");
        }
        assert_eq!(whose(&"a1".repeat(300)), Whose::Nobody);
    }
}
