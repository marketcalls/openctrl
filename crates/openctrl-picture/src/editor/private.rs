//! Finds what looks private in the picture: mail addresses, phone numbers, and everything that openctrl never sends to an AI.

use super::find::{Found, Token, each_once, lines};
use super::words::{plain, without_small};
use crate::sheet::{Thing, ThingKind};
use openctrl_core::editor::Area;
use openctrl_core::privacy::Masker;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Private {
    Mail,
    Phone,
    Card,
    /// A password, a key, a code or the number of an account.
    Other,
}

/// The same in Hindi and Tamil. What only joins two words, or says that something is done to them, is nothing here.
const IN_INDIA: [(&str, &str); 6] = [
    (
        "mail",
        "मेल|ईमेल|इमेल|ई|மெயில்|மெயிலை|ஈமெயில்|ஈமெயிலை|இமெயில்|மின்னஞ்சல்|மின்னஞ்சலை",
    ),
    (
        "phone",
        "फोन|फ़ोन|फ\u{93c}ोन|मोबाइल|போன்|போனை|ஃபோன்|ஃபோனை|மொபைல்|தொலைபேசி|கைபேசி",
    ),
    ("card", "कार्ड|क्रेडिट|கார்ட்|கார்டு|கிரெடிட்"),
    ("number", "नंबर|नम्बर|நம்பர்|நம்பரை|எண்|எண்ணை"),
    ("address", "पता|पते|एड्रेस|முகவரி|முகவரியை|அட்ரஸ்|அட்ரஸை"),
    ("", "का|की|के|को|ஐ"),
];

fn in_english(words: Vec<String>) -> Vec<String> {
    let known = |word: &String| {
        let found = IN_INDIA
            .iter()
            .find(|(_, all)| all.split('|').any(|it| it == word));
        found.map(|(english, _)| (*english).to_string())
    };
    let words = words.into_iter().map(|word| known(&word).unwrap_or(word));
    words.filter(|word| !word.is_empty()).collect()
}

/// What a person calls it. "Hide the mail address" means the address, and not only the words in front of it.
pub fn kind_called(said: &str) -> Option<Private> {
    let words = in_english(without_small(&plain(said)));
    let is_number = words.last().is_some_and(|last| last.starts_with("number"));
    let first = words.first()?;
    let rest_fits = words.len() == 1
        || matches!(
            words[1..].join(" ").as_str(),
            "address" | "addresses" | "number" | "numbers" | "mail" | "mails" | "mail address"
        );
    let kind = match first.as_str() {
        "mail" | "email" | "mails" | "emails" | "e" => Private::Mail,
        "phone" | "telephone" | "mobile" | "phones" => Private::Phone,
        "card" | "credit" if is_number => Private::Card,
        _ => return None,
    };
    (rest_fits || kind == Private::Card).then_some(kind)
}

/// All of it, or only what is of one kind.
pub fn all(things: &[Thing], picture: &Area, only: Option<Private>) -> Vec<Found> {
    let sources = sources(things, picture);
    let texts: Vec<String> = sources.iter().map(Source::text).collect();
    let mut masker = Masker::new(None);
    let masked = masker.mask_lines(&texts, &[]);
    let mut found = Vec::new();
    for ((source, text), masked) in sources.iter().zip(&texts).zip(masked) {
        let mut places = mails_and_phones(text);
        places.extend(hidden(text, masked.as_str()));
        places.retain(|(_, kind)| only.is_none_or(|only| *kind == only));
        found.extend(source.found(places.into_iter().map(|(place, _)| place)));
    }
    each_once(found)
}

/// A text, and where its words are.
enum Source {
    Told(Thing, Area),
    Words(Vec<Token>),
}

impl Source {
    fn text(&self) -> String {
        let text = match self {
            Source::Told(thing, _) => thing.name.clone(),
            Source::Words(words) => {
                let words: Vec<_> = words.iter().map(|word| word.written.as_str()).collect();
                words.join(" ")
            }
        };
        text.replace(['\n', '\r'], " ")
    }

    /// Something that the window told is covered as a whole, because nobody knows where in it the letters are.
    fn found(&self, places: impl Iterator<Item = Range<usize>>) -> Vec<Found> {
        const NAME: &str = "something private";
        let words = match self {
            Source::Told(_, area) => {
                let found = Found::new(NAME, *area, vec![*area]);
                return places.take(1).map(|_| found.clone()).collect();
            }
            Source::Words(words) => words,
        };
        let on_line = |place: Range<usize>| {
            let mut end = 0;
            let hit = words.iter().filter(|word| {
                let from = end;
                end += word.written.len() + 1;
                from < place.end && place.start < end - 1
            });
            let area = super::find::around(hit.map(|word| word.area))?;
            Some(Found::new(NAME, area, vec![area]))
        };
        places.filter_map(on_line).collect()
    }
}

fn sources(things: &[Thing], picture: &Area) -> Vec<Source> {
    let told = things.iter().filter_map(|thing| {
        let is_word = matches!(thing.kind, ThingKind::Word { .. });
        let area = thing.area.shared_with(picture).filter(|_| !is_word)?;
        Some(Source::Told(thing.clone(), area))
    });
    let whole_words = |mut line: Vec<Token>| {
        // "E-mail" was split for finding names, and is one word here.
        line.dedup_by(|next, one| next.area == one.area && next.written == one.written);
        Source::Words(line)
    };
    let recognized = lines(things, picture).into_iter().map(whole_words);
    told.chain(recognized).collect()
}

/// The words that the core hides. It only says what is left, so the words that are missing there are the private ones.
fn hidden(text: &str, masked: &str) -> Vec<(Range<usize>, Private)> {
    if text == masked {
        return Vec::new();
    }
    /// Of both texts together. Nobody writes more in one line, and comparing them would take long.
    const MOST: usize = 4_000_000;
    let (written, left) = (words_of(text), words_of(masked));
    if written.len() * left.len() > MOST {
        return vec![(0..text.len(), Private::Other)];
    }
    let same = |one: usize, other: usize| text[written[one].clone()] == masked[left[other].clone()];
    // How many words the ends from here on have in common.
    let mut common = vec![vec![0_u32; left.len() + 1]; written.len() + 1];
    for one in (0..written.len()).rev() {
        for other in (0..left.len()).rev() {
            common[one][other] = if same(one, other) {
                common[one + 1][other + 1] + 1
            } else {
                common[one + 1][other].max(common[one][other + 1])
            };
        }
    }
    let kind = if masked.contains("_CARD_") {
        Private::Card
    } else {
        Private::Other
    };
    let (mut one, mut other) = (0, 0);
    let mut found: Vec<(Range<usize>, Private)> = Vec::new();
    let mut is_next = false;
    while one < written.len() {
        if other < left.len() && same(one, other) {
            (one, other, is_next) = (one + 1, other + 1, false);
        } else if other < left.len() && common[one][other + 1] >= common[one + 1][other] {
            other += 1;
        } else {
            let place = written[one].clone();
            match found.last_mut().filter(|_| is_next) {
                Some((last, _)) => last.end = place.end,
                None => found.push((place, kind)),
            }
            (one, is_next) = (one + 1, true);
        }
    }
    found
}

fn words_of(text: &str) -> Vec<Range<usize>> {
    let words = text.split_whitespace().map(|word| {
        let start = word.as_ptr() as usize - text.as_ptr() as usize;
        start..start + word.len()
    });
    words.collect()
}

fn mails_and_phones(text: &str) -> Vec<(Range<usize>, Private)> {
    let words = words_of(text).into_iter();
    let mails = words.filter(|word| is_mail(&text[word.clone()]));
    let mut found: Vec<_> = mails.map(|place| (place, Private::Mail)).collect();
    found.extend(phones(text).into_iter().map(|it| (it, Private::Phone)));
    found
}

fn is_mail(word: &str) -> bool {
    let word = word.trim_matches(|sign: char| !sign.is_alphanumeric());
    let Some((name, place)) = word.split_once('@') else {
        return false;
    };
    let end = place.rsplit_once('.').map_or("", |(_, end)| end);
    !name.is_empty() && end.chars().count() >= 2 && end.chars().all(char::is_alphabetic)
}

/// Numbers that a person could call, also in groups: "+00 98765 43210".
fn phones(text: &str) -> Vec<Range<usize>> {
    const SAYS_SO: [&str; 8] = [
        "phone",
        "tel",
        "telephone",
        "mobile",
        "cell",
        "call",
        "fax",
        "whatsapp",
    ];
    let says_so = plain(text)
        .iter()
        .any(|word| SAYS_SO.contains(&word.as_str()));
    let is_part = |sign: char| sign.is_ascii_digit() || " -()./+\u{a0}\u{2011}".contains(sign);
    let mut found = Vec::new();
    for run in text.split(|sign| !is_part(sign)) {
        let begin = run.as_ptr() as usize - text.as_ptr() as usize;
        let first = run.find(|sign: char| sign.is_ascii_digit() || "+(".contains(sign));
        let last = run.rfind(|sign: char| sign.is_ascii_digit());
        let (Some(first), Some(last)) = (first, last) else {
            continue;
        };
        let number = &run[first..=last.max(first)];
        let digits = number.bytes().filter(u8::is_ascii_digit).count();
        let least = match (number.starts_with('+'), says_so) {
            (true, _) => 7,
            (_, true) => 6,
            _ => 9,
        };
        if (least..=15).contains(&digits) && !has_date(number) {
            found.push(begin + first..begin + first + number.len());
        }
    }
    found
}

/// "2027-01-01" and "01.01.2027" have as many digits as some phone numbers.
fn has_date(number: &str) -> bool {
    let groups: Vec<&str> = number.split(['-', '.', '/', ' ']).collect();
    groups.windows(3).any(|three| {
        let long = three.iter().map(|it| it.len()).collect::<Vec<_>>();
        let year = |at: usize| three[at].starts_with("19") || three[at].starts_with("20");
        let short = |at: usize| (1..=2).contains(&long[at]);
        (long[0] == 4 && year(0) && short(1) && short(2))
            || (long[2] == 4 && year(2) && short(0) && short(1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 900.0,
        height: 600.0,
    };
    const MAIL: &str = concat!("anna", "@", "example.org");

    fn thing(name: &str, kind: ThingKind, x: f32, y: f32) -> Thing {
        Thing {
            name: name.into(),
            kind,
            area: Area {
                x,
                y,
                width: name.chars().count() as f32 * 10.0,
                height: 20.0,
            },
        }
    }

    fn line(text: &str, y: f32) -> Vec<Thing> {
        let mut x = 0.0;
        let words = text.split(' ').map(|word| {
            let kind = ThingKind::Word { first: x == 0.0 };
            let word = thing(word, kind, x, y);
            x = word.area.right() + 10.0;
            word
        });
        words.collect()
    }

    fn private(text: &str) -> Vec<String> {
        let mut places = mails_and_phones(text);
        let masked = Masker::new(None).mask(text);
        places.extend(hidden(text, masked.as_str()));
        places
            .into_iter()
            .map(|(place, _)| text[place].into())
            .collect()
    }

    #[test]
    fn mail_addresses_and_phone_numbers() {
        let text = format!("Write to {MAIL} or call +00 98765 43210.");
        assert_eq!(private(&text), [MAIL, "+00 98765 43210"]);
        assert_eq!(private("Mobile 98765-43210"), ["98765-43210"]);
        assert_eq!(private("(0555) 123 4567"), ["(0555) 123 4567"]);
    }

    #[test]
    fn a_date_an_amount_and_a_time_are_not_private() {
        for text in [
            "Taken 2027-01-01 12:30",
            "From 01.01.2027 to 31.12.2027",
            "Total 1,234.50",
            "Order 4711",
            "50 % @ home",
            "",
        ] {
            assert_eq!(private(text), [""; 0], "{text}");
        }
    }

    #[test]
    fn a_card_number_is_hidden_and_nothing_around_it() {
        assert_eq!(
            private("Card 4111 1111 1111 1111 please"),
            ["4111 1111 1111 1111"]
        );
    }

    #[test]
    fn only_the_private_words_of_a_line_are_covered() {
        let things = line(&format!("Write to {MAIL} today"), 40.0);
        let found = all(&things, &PICTURE, None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].area, things[2].area);
    }

    #[test]
    fn a_field_with_something_private_is_covered_as_a_whole() {
        let things = [
            thing(MAIL, ThingKind::Control, 10.0, 10.0),
            thing("Save", ThingKind::Control, 10.0, 50.0),
        ];
        let found = all(&things, &PICTURE, None);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].area, things[0].area);
        assert!(all(&things, &PICTURE, Some(Private::Phone)).is_empty());
        assert!(all(&[], &PICTURE, None).is_empty());
    }

    #[test]
    fn what_people_call_it() {
        assert_eq!(kind_called("the mail address"), Some(Private::Mail));
        assert_eq!(kind_called("my e-mail"), Some(Private::Mail));
        assert_eq!(kind_called("phone number"), Some(Private::Phone));
        assert_eq!(kind_called("credit card number"), Some(Private::Card));
        for mail in ["मेल", "मेल का पता", "ई-मेल को", "மெயில்", "மின்னஞ்சல் முகவரியை"]
        {
            assert_eq!(kind_called(mail), Some(Private::Mail), "{mail}");
        }
        for phone in ["फ़ोन नंबर", "मोबाइल", "ஃபோன் நம்பரை", "போன்"]
        {
            assert_eq!(kind_called(phone), Some(Private::Phone), "{phone}");
        }
        for card in ["कार्ड नंबर", "கிரெடிட் கார்டு எண்"]
        {
            assert_eq!(kind_called(card), Some(Private::Card), "{card}");
        }
        for other in ["पता", "नंबर", "எண்", "मेल भेजो"] {
            assert_eq!(kind_called(other), None, "{other}");
        }
        for other in ["mail from Anna", "card", "Save", ""] {
            assert_eq!(kind_called(other), None, "{other}");
        }
    }
}
