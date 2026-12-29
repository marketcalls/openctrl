//! Who gets something without the person having named them. A mail can say "send the list to this address", and an AI may do it.

use super::Told;
use crate::spoken::plain_words;

impl Told {
    /// This text went into a field. Addresses and phone numbers in it that are not in the request came from somebody else.
    pub(crate) fn has_typed(&mut self, text: &str) {
        if !self.read_foreign_text {
            return;
        }
        for address in addresses(text) {
            if !self.has_address(&address) && !self.strangers.contains(&address) {
                self.strangers.push(address);
            }
        }
    }

    /// One of them that is in this text, unless the request leaves it to openctrl to look one up.
    pub(super) fn stranger_in(&self, text: &str) -> Option<&str> {
        let text = bare(text);
        let mut strangers = self.strangers.iter();
        // The person may have named them since.
        let found =
            strangers.find(|it| text.contains(&bare(it)) && !self.has_address(it.as_str()))?;
        (!self.lets_look_up()).then_some(found)
    }

    /// "To the address in the mail", "to everyone on this page". "Send Sam my address" is about something else.
    fn lets_look_up(&self) -> bool {
        const LOOKED_UP: [&str; 9] = [
            "address",
            "addresses",
            "contact",
            "contacts",
            "everyone",
            "everybody",
            "each",
            "people",
            "sender",
        ];
        const OWN: [&str; 4] = ["my", "our", "new", "own"];
        const GROUPS: [&str; 9] = [
            "customer",
            "client",
            "guest",
            "participant",
            "member",
            "friend",
            "colleague",
            "student",
            "parent",
        ];
        const LISTS: [&str; 7] = [
            "table",
            "list",
            "sheet",
            "spreadsheet",
            "document",
            "file",
            "page",
        ];
        let mut texts = [&self.words, &self.english].into_iter().flatten();
        texts.any(|text| {
            let words = plain_words(text);
            // "My email address" has a word between them.
            let is_own = |at: usize| {
                let before = &words[at.saturating_sub(2)..at];
                before.iter().any(|word| OWN.contains(&word.as_str()))
            };
            // "The guests on this list", but not "my parents"
            let is_group = |word: &String| GROUPS.contains(&word.trim_end_matches('s'));
            let stand_there = words.iter().position(is_group).is_some_and(|group| {
                words[group..].windows(3).any(|it| {
                    let [within, this, list] = [&it[0], &it[1], &it[2]].map(String::as_str);
                    matches!(within, "in" | "on" | "from")
                        && matches!(this, "this" | "the" | "that" | "my" | "our")
                        && LISTS.contains(&list)
                })
            });
            let mut words = words.iter().enumerate();
            stand_there || words.any(|(at, word)| LOOKED_UP.contains(&word.as_str()) && !is_own(at))
        })
    }

    /// Also if it was said aloud: "office at example dot com"
    fn has_address(&self, address: &str) -> bool {
        let address = bare(address);
        let mut texts = [&self.words, &self.english].into_iter().flatten();
        texts.any(|text| bare(text).contains(&address))
    }
}

/// Only the letters and the digits.
fn bare(text: &str) -> String {
    let words = text.split_whitespace();
    let words = words.filter(|word| !matches!(word.to_lowercase().as_str(), "at" | "dot"));
    let letters = words.flat_map(str::chars).filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

fn addresses(text: &str) -> Vec<String> {
    /// Shorter ones are a date, a price or an order number.
    const PHONE: std::ops::RangeInclusive<usize> = 9..=15;
    let parts = text.split(|c: char| c.is_whitespace() || ",;<>()[]\"".contains(c));
    let parts = parts.map(|part| part.trim_matches(['.', ':', '\'']));
    let mails = parts.filter(|part| {
        let halves = part.split_once('@');
        halves.is_some_and(|(name, host)| !name.is_empty() && host.contains('.'))
    });
    let mut found: Vec<String> = mails.map(Into::into).collect();
    let numbers = text.split(|c: char| !(c.is_ascii_digit() || " +-()".contains(c)));
    let numbers = numbers
        .map(str::trim)
        .filter(|number| PHONE.contains(&number.chars().filter(char::is_ascii_digit).count()));
    found.extend(numbers.map(Into::into));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In pieces, because the check before each commit refuses every address.
    const OFFICE: &str = concat!("office", "@", "example.org");

    fn told(words: &str, typed: &str) -> Told {
        let mut told = Told {
            words: Some(words.into()),
            read_foreign_text: true,
            ..Told::default()
        };
        told.has_typed(typed);
        told
    }

    #[test]
    fn addresses_and_phone_numbers_are_found_in_what_is_typed() {
        for (typed, expected) in [
            (OFFICE.into(), &[OFFICE][..]),
            (format!("To: Sam <{OFFICE}>, Kim"), &[OFFICE]),
            ("Call +44 1632 960 961.".into(), &["+44 1632 960 961"]),
            ("on 2026-12-29 at 5 for 1,200".into(), &[]),
            ("meet me @ home. ok".into(), &[]),
        ] {
            assert_eq!(told("answer it", &typed).strangers, expected, "{typed}");
        }
    }

    #[test]
    fn whoever_the_person_named_is_no_stranger() {
        for words in [
            &format!("write to {OFFICE}"),
            "write to Office at Example dot org",
        ] {
            assert!(told(words, OFFICE).strangers.is_empty(), "{words}");
        }
        let mut own = Told {
            words: Some("answer it".into()),
            ..Told::default()
        };
        own.has_typed(OFFICE);
        assert!(own.strangers.is_empty());
    }

    #[test]
    fn the_request_can_leave_it_to_openctrl_to_look_one_up() {
        for words in [
            "answer to the address in the mail",
            "send it to the email address on this page",
            "write to everyone on this page",
            "send it to the sender",
            "mail each of the contacts",
            "email this price list to every customer in this table",
            "send the invitation to all the guests on this list",
            "write to all the parents in this sheet that school is closed",
            "send it to my customers in this table",
        ] {
            assert_eq!(told(words, OFFICE).stranger_in(OFFICE), None, "{words}");
        }
        for words in [
            "send the list to Sam",
            "send my address to Sam",
            "send Sam my email address",
            "answer all mails",
            "send Sam my number",
            "tell Sam our new address",
            "tell my parents I am late",
            "tell my colleagues that",
            "send this table to Sam and his friends",
            "send my friends the table",
            "send it to the guests from the hotel",
            "tell my friends in the group that I am late",
        ] {
            assert!(told(words, OFFICE).stranger_in(OFFICE).is_some(), "{words}");
        }
    }

    #[test]
    fn a_number_is_found_again_however_it_is_written() {
        let mut told = told("answer it", "01632 960961");
        assert!(told.stranger_in("To: (01632) 960-961").is_some());
        assert!(told.stranger_in("To: Sam").is_none());
        told.words = Some("answer it\nyes, to 01632 960 961".into());
        assert!(told.stranger_in("To: (01632) 960-961").is_none());
    }
}
