//! What stands in the library in words: when a picture was taken, what somebody looks for, and what there is not.

use crate::day::{self, Named};
use crate::studio::Card;
use openctrl_core::album::{Kind, Search, Time};

/// What a day is called above its pictures.
pub fn day(taken: &Time, now: &Time) -> String {
    match day::named(taken, now) {
        Some(named) => name(named),
        None => "Some other day".into(),
    }
}

fn name(named: Named) -> String {
    match named {
        Named::Today => "Today".into(),
        Named::Yesterday => "Yesterday".into(),
        Named::Weekday(name) => name.into(),
        Named::Date(date) => date,
    }
}

/// "11:20, Browser" below the day, and "Yesterday, Mail" where no day stands above.
pub fn detail(card: &Card, now: &Time, has_day_above: bool) -> String {
    let [.., hour, minute, _] = card.taken;
    let time = || format!("{hour:02}:{minute:02}");
    let when = match has_day_above {
        true => time(),
        false => day(&card.taken, now),
    };
    match card.app.as_str() {
        "" => when,
        app => format!("{when}, {app}"),
    }
}

/// "0:48", and nothing for a picture that stands still.
pub fn length(card: &Card) -> Option<String> {
    if card.kind == Kind::Picture {
        return None;
    }
    let seconds = card.seconds.round().max(0.0) as u64;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    Some(match hours {
        0 => format!("{minutes}:{seconds:02}"),
        _ => format!("{hours}:{minutes:02}:{seconds:02}"),
    })
}

/// Above those that were found. `reads` says whether the words in the pictures were looked at, too.
pub fn found(search: &Search, count: usize, reads: bool) -> String {
    let said = search.in_words();
    let only_words = Search {
        words: search.words.clone(),
        ..Search::default()
    };
    match count {
        0 => format!("Nothing found for “{said}”"),
        _ if *search == only_words && reads => {
            format!("“{}” is written in these", with_capital(&said))
        }
        _ if *search == only_words => format!("These belong to “{said}”"),
        _ => with_capital(&said),
    }
}

fn with_capital(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// "1 found". The field shows it, and a screen reader says it.
pub fn how_many(count: usize) -> String {
    format!("{count} found")
}

/// For a person who works with several at once.
pub fn pictures(count: usize) -> String {
    match count {
        1 => "1 picture".into(),
        _ => format!("{count} pictures"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::album::{Id, typed};

    /// A Friday.
    const NOW: Time = [2027, 1, 1, 11, 30, 0];

    fn card(taken: Time, app: &str) -> Card {
        Card {
            id: Id::read("20270101-104207-1").unwrap(),
            kind: Kind::Picture,
            name: "Our cabin".into(),
            app: app.into(),
            taken,
            own_words: Vec::new(),
            seconds: 0.0,
            is_saved: false,
            has_marks: true,
        }
    }

    #[test]
    fn a_picture_tells_when_and_where_it_was_taken() {
        let today = card([2027, 1, 1, 9, 5, 0], "Browser");
        assert_eq!(detail(&today, &NOW, true), "09:05, Browser");
        assert_eq!(detail(&today, &NOW, false), "Today, Browser");
        let monday = card([2026, 12, 28, 9, 5, 0], "");
        assert_eq!(detail(&monday, &NOW, false), "Monday");
        let march = card([2026, 3, 5, 9, 5, 0], "Mail");
        assert_eq!(detail(&march, &NOW, false), "5 March 2026, Mail");
        assert_eq!(day(&[0; 6], &NOW), "Some other day");
    }

    #[test]
    fn a_video_says_how_long_it_is() {
        let long = |kind, seconds| {
            length(&Card {
                kind,
                seconds,
                ..card(NOW, "")
            })
        };
        assert_eq!(long(Kind::Picture, 0.0), None);
        assert_eq!(long(Kind::Video, 47.6).as_deref(), Some("0:48"));
        assert_eq!(long(Kind::Moving, 125.0).as_deref(), Some("2:05"));
        assert_eq!(long(Kind::Video, 3_723.0).as_deref(), Some("1:02:03"));
        assert_eq!(long(Kind::Video, f32::NAN).as_deref(), Some("0:00"));
    }

    #[test]
    fn above_what_was_found_stands_what_was_looked_for() {
        let title = |text: &str, count, reads| found(&typed(text), count, reads);
        assert_eq!(title("invoice", 3, true), "“Invoice” is written in these");
        assert_eq!(title("invoice", 3, false), "These belong to “invoice”");
        assert_eq!(
            title("pictures from last week with invoice", 3, true),
            "Pictures from last week with invoice"
        );
        assert_eq!(title("yesterday", 1, true), "From yesterday");
        assert_eq!(title("invoice", 0, true), "Nothing found for “invoice”");
        assert_eq!(how_many(1), "1 found");
        assert_eq!(pictures(1), "1 picture");
        assert_eq!(pictures(3), "3 pictures");
    }
}
