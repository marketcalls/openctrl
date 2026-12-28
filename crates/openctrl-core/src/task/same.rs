//! Whether the texts around a button still say the same, after the person took a moment for their yes.
//!
//! A clock goes on, somebody types, and new mail comes in, all of it while a question waits. If each of them ended the yes, no
//! question on such a page could ever be answered. Everything else that is different ends it.

use crate::clock::{is_only_a_clock, is_the_same_but_for_clocks};
use std::time::Duration;

#[derive(Debug, PartialEq)]
enum Line {
    /// It says nothing that a person decides on: "typing", "online", "3 unread messages".
    Passes,
    /// "Sam is typing". It comes and goes, but Sam stays Sam.
    Types(String),
    /// "Sam, last seen today at 10:45"
    IsThere(String),
    Text(String),
}

/// All of it, in the same order. In a dialog also a number of messages is what the person agreed to.
pub(super) fn say_the_same(then: &[&str], now: &[&str], dialog: bool, passed: Duration) -> bool {
    let (then, now) = (with_whole_clocks(then), with_whole_clocks(now));
    if dialog {
        return then.len() == now.len() && pairs(&then, &now, passed);
    }
    let (then, now) = (lines(&then), lines(&now));
    // "Sam, online" can become "Sam is typing", and "Sam is typing" can go away.
    same_who_types(&then, &now)
        && [true, false].into_iter().any(|typing_goes| {
            let (then, now) = (staying(&then, typing_goes), staying(&now, typing_goes));
            then.len() == now.len() && then.iter().zip(&now).all(|(a, b)| is_same(a, b, passed))
        })
}

/// Everything that was there is still there. New lines of a chat may have come.
pub(super) fn still_say(then: &[&str], now: &[&str], passed: Duration) -> bool {
    let (then, now) = (with_whole_clocks(then), with_whole_clocks(now));
    let (then, now) = (lines(&then), lines(&now));
    let is_left = |line: &&Line| now.iter().any(|it| is_same(line, it, passed));
    same_who_types(&then, &now) && staying(&then, true).iter().all(is_left)
}

/// The titles of a window. "(3) Inbox" is "(4) Inbox" after the next mail.
pub(super) fn is_same_title(then: &str, now: &str, passed: Duration) -> bool {
    is_the_same_but_for_clocks(without_count(then), without_count(now), passed)
}

/// Many pages write each number of a countdown, and each ":" between them, as a text of its own.
fn with_whole_clocks(texts: &[&str]) -> Vec<String> {
    const MOST: usize = 8;
    let clock = |texts: &[&str]| {
        let is_piece = |text: &&str| {
            let is_number =
                (1..=2).contains(&text.len()) && text.bytes().all(|it| it.is_ascii_digit());
            is_number || *text == ":" || text.bytes().all(|it| it.is_ascii_alphabetic())
        };
        let pieces = texts.iter().map(|text| text.trim());
        let whole = pieces.clone().all(|text| is_piece(&text)).then(|| {
            let whole: Vec<_> = pieces.collect();
            whole.join(" ").replace(" : ", ":")
        });
        whole.filter(|whole| is_only_a_clock(whole))
    };
    let mut all = Vec::new();
    let mut rest = texts;
    while let Some(text) = rest.first() {
        let mut counts = (2..=MOST.min(rest.len())).rev();
        let found = counts.find_map(|count| Some((clock(&rest[..count])?, count)));
        let (text, count) = found.unwrap_or_else(|| ((*text).to_owned(), 1));
        all.push(text);
        rest = &rest[count..];
    }
    all
}

fn pairs(then: &[String], now: &[String], passed: Duration) -> bool {
    let mut both = then.iter().zip(now);
    both.all(|(then, now)| is_the_same_but_for_clocks(then, now, passed))
}

fn lines(texts: &[String]) -> Vec<Line> {
    texts.iter().map(|text| line(text)).collect()
}

fn staying(lines: &[Line], typing_goes: bool) -> Vec<&Line> {
    let goes = |line: &Line| match line {
        Line::Passes => true,
        Line::Types(_) => typing_goes,
        _ => false,
    };
    lines.iter().filter(|line| !goes(line)).collect()
}

/// Somebody else who types may mean that this is another chat by now.
fn same_who_types(then: &[Line], now: &[Line]) -> bool {
    let who = |lines: &[Line]| {
        let types = lines.iter().filter_map(|line| match line {
            Line::Types(who) => Some(who.clone()),
            _ => None,
        });
        types.collect::<Vec<_>>()
    };
    let (then, now) = (who(then), who(now));
    then.is_empty() || now.iter().all(|who| then.contains(who))
}

fn is_same(then: &Line, now: &Line, passed: Duration) -> bool {
    match (then, now) {
        (Line::Text(then), Line::Text(now)) => {
            is_the_same_but_for_clocks(then, now, passed) || is_same_place(then, now, passed)
        }
        (Line::Types(then) | Line::IsThere(then), Line::Types(now) | Line::IsThere(now)) => {
            then == now
        }
        _ => false,
    }
}

/// The last line of a question: `In Mail, “(3) Inbox”`.
fn is_same_place(then: &str, now: &str, passed: Duration) -> bool {
    let window = |text: &str| {
        let (app, title) = text.strip_prefix("In ")?.split_once(", \u{201c}")?;
        Some((app.to_owned(), title.to_owned()))
    };
    let both = window(then).zip(window(now));
    both.is_some_and(|(then, now)| then.0 == now.0 && is_same_title(&then.1, &now.1, passed))
}

/// Without the number of new messages, as browsers and chat apps write it in front.
fn without_count(title: &str) -> &str {
    let count = title
        .strip_prefix('(')
        .and_then(|rest| rest.split_once(") "));
    let is_number = |text: &str| {
        let text = text.strip_suffix('+').unwrap_or(text);
        (1..=4).contains(&text.len()) && text.bytes().all(|it| it.is_ascii_digit())
    };
    match count {
        Some((count, title)) if is_number(count) => title,
        _ => title,
    }
}

fn line(text: &str) -> Line {
    const TYPES: [&str; 3] = ["is typing", "are typing", "typing"];
    let text = text.trim();
    let plain = text.to_lowercase();
    let plain = plain.trim_end_matches(['.', '\u{2026}', ' ']);
    if counts_messages(plain) || counts_who_looks(plain) || tells_what_is_saved(plain) {
        return Line::Passes;
    }
    let types = TYPES.iter().find_map(|end| plain.strip_suffix(end));
    let who = types.or_else(|| presence(plain)).and_then(somebody);
    match who {
        None => Line::Text(text.into()),
        Some(who) if who.is_empty() => Line::Passes,
        Some(who) if types.is_some() => Line::Types(who),
        Some(who) => Line::IsThere(who),
    }
}

/// Only what counts what is new, such as "3 unread messages" or "Inbox (3)". A number alone could be anything.
fn counts_messages(text: &str) -> bool {
    const ABOUT: &str = "you have new unread message messages chat chats mail mails notification notifications inbox";
    let mut numbers = 0;
    let known = text
        .split([' ', '(', ')'])
        .filter(|word| !word.is_empty())
        .all(|word| {
            let is_number = word.len() < 5 && word.bytes().all(|it| it.is_ascii_digit());
            numbers += usize::from(is_number);
            is_number || is_in(ABOUT, word)
        });
    known && numbers == 1 && text.contains(|it: char| it.is_alphabetic())
}

/// "12 people are looking at this", which shops write to hurry somebody.
fn counts_who_looks(text: &str) -> bool {
    const ABOUT: &str = "people person others other shoppers visitors users customers guests travelers travellers are is \
                         looking viewing watching at this these item items product page property hotel deal right now \
                         currently also have has it in their cart carts basket";
    const LOOKS: &str = "looking viewing watching cart carts basket";
    let mut words = text.split_whitespace();
    let is_number = |word: &str| word.len() < 6 && word.bytes().all(|it| it.is_ascii_digit());
    words.next().is_some_and(is_number)
        && words.clone().all(|word| is_in(ABOUT, word))
        && words.any(|word| is_in(LOOKS, word))
}

/// "Draft saved just now" or "Saving", as the page does it by itself.
fn tells_what_is_saved(text: &str) -> bool {
    const ABOUT: &str = "draft all changes just now last automatically at a an ago moment few second seconds sec secs \
                         minute minutes min mins hour hours am pm";
    const SAVED: &str = "saved saving autosaved";
    let words = || text.split_whitespace();
    let is_time = |word: &str| word.bytes().all(|it| it.is_ascii_digit() || it == b':');
    let has_number = text.contains(|it: char| it.is_ascii_digit());
    words().all(|word| is_in(SAVED, word) || is_in(ABOUT, word) || is_time(word))
        && words().any(|word| is_in(SAVED, word))
        && (!has_number || text.ends_with(" ago") || text.contains(':'))
}

/// What stands before "online" or "last seen today at 10:45", if this is one of them.
fn presence(text: &str) -> Option<&str> {
    const WHEN: &str = "at on a an ago am pm just now recently today yesterday minute minutes min mins m hour hours h \
                        day days d week weeks long time";
    if let Some(who) = ["online", "offline", "active now"]
        .iter()
        .find_map(|end| text.strip_suffix(end))
    {
        return Some(who);
    }
    let (who, when) = text
        .split_once("last seen")
        .or_else(|| text.split_once("last active"))?;
    let is_when =
        |word: &str| is_in(WHEN, word) || word.bytes().all(|it| it.is_ascii_digit() || it == b':');
    when.split_whitespace().all(is_when).then_some(who)
}

fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|it| it == word)
}

/// Nothing if this is more than a name, because then it may say what something costs. Empty if it names nobody.
fn somebody(who: &str) -> Option<String> {
    const SOME: [&str; 6] = ["several", "people", "someone", "somebody", "others", "and"];
    let who = who
        .trim_matches(|it: char| it.is_whitespace() || ",:|-\u{2013}\u{b7}\u{2022}".contains(it));
    let words = || who.split_whitespace();
    let is_number = |word: &str| word.bytes().all(|it| it.is_ascii_digit());
    if words().all(|word| SOME.contains(&word) || is_number(word)) {
        // "3 online" can be what is left to buy.
        let is_people =
            words().all(|word| SOME.contains(&word)) || words().any(|it| it == "people");
        return is_people.then(String::new);
    }
    let money = |it: char| matches!(it, '$' | '\u{a3}' | '\u{a5}' | '\u{20a0}'..='\u{20cf}');
    let is_name = words().count() < 5 && !who.contains(|it: char| it.is_numeric() || money(it));
    is_name.then(|| who.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHORT: Duration = Duration::from_secs(5);

    #[test]
    fn a_status_is_told_from_what_a_person_decides_on() {
        for passes in [
            "typing\u{2026}",
            "Typing...",
            "Online",
            "last seen today at 10:45",
            "Last seen 5 minutes ago",
            "3 people are typing",
            "3 unread messages",
            "1 new message",
            "Inbox (3)",
        ] {
            assert_eq!(line(passes), Line::Passes, "{passes}");
        }
        assert_eq!(line("Sam is typing\u{2026}"), Line::Types("sam".into()));
        assert_eq!(line("Sam, last seen 10:45"), Line::IsThere("sam".into()));
        for text in [
            "3",
            "(3)",
            "$3 unread",
            "3 seats",
            "3 messages will be deleted",
            "$900 is typing",
            "\u{20b9}900 online",
            "3 online",
            "Pay for 3 seats online",
            "Last seen for $5",
            "Send to Sam",
            "",
        ] {
            assert_eq!(line(text), Line::Text(text.into()), "{text}");
        }
    }

    #[test]
    fn only_the_count_in_front_of_a_title_may_change() {
        for (then, now) in [
            ("(3) Inbox", "(4) Inbox"),
            ("Inbox", "(1) Inbox"),
            ("(99+) Inbox", "Inbox"),
            ("Call 1:59", "Call 2:04"),
        ] {
            assert!(is_same_title(then, now, SHORT), "{then} {now}");
        }
        for (then, now) in [
            ("(3) Inbox", "(3) Sent"),
            ("Order 3", "Order 4"),
            ("($3) Order", "($4) Order"),
            ("(12345) Order", "(12346) Order"),
            ("(a) Order", "(b) Order"),
        ] {
            assert!(!is_same_title(then, now, SHORT), "{then} {now}");
        }
    }

    #[test]
    fn in_a_dialog_only_a_clock_may_go_on() {
        let same = |then: &str, now: &str, dialog| say_the_same(&[then], &[now], dialog, SHORT);
        assert!(same("Time left 1:30", "Time left 1:25", true));
        assert!(!same("3 unread messages", "4 unread messages", true));
        assert!(same("3 unread messages", "4 unread messages", false));
    }

    #[test]
    fn the_order_of_the_texts_counts() {
        assert!(!say_the_same(
            &["From", "Sam", "Kim"],
            &["From", "Kim", "Sam"],
            false,
            SHORT
        ));
        assert!(say_the_same(
            &["Sam", "online"],
            &["Sam", "typing\u{2026}"],
            false,
            SHORT
        ));
        assert!(say_the_same(
            &["Sam, online"],
            &["Sam is typing\u{2026}"],
            false,
            SHORT
        ));
        assert!(!say_the_same(
            &["Sam, online"],
            &["Kim is typing\u{2026}"],
            false,
            SHORT
        ));
        assert!(!still_say(&["Sam, online"], &["Hello", "online"], SHORT));
        assert!(still_say(
            &["Sam, online"],
            &["Hello", "Sam, offline"],
            SHORT
        ));
    }
    /// Each box of a countdown is a text of its own.
    #[test]
    fn a_clock_in_pieces_is_one_clock() {
        let same = |then: &[&str], now: &[&str], dialog| say_the_same(then, now, dialog, SHORT);
        for dialog in [true, false] {
            for (then, now) in [
                (
                    &["Held for", "07", ":", "31"][..],
                    &["Held for", "07", ":", "26"][..],
                ),
                (&["01", ":", "00", ":", "02"], &["00", ":", "59", ":", "57"]),
                (
                    &["07", "Min", "02", "Sec", "Pay"],
                    &["06", "Min", "57", "Sec", "Pay"],
                ),
                (
                    &["Tickets", "2", "07", ":", "31"],
                    &["Tickets", "2", "07", ":", "26"],
                ),
            ] {
                assert!(same(then, now, dialog), "{then:?} {now:?}");
                assert!(still_say(then, now, SHORT), "{then:?} {now:?}");
            }
            for (then, now) in [
                (&["07", ":", "31"][..], &["02", ":", "31"][..]),
                (&["07", "31"], &["07", "26"]),
                (&["Tickets", "31"], &["Tickets", "26"]),
                (
                    &["Tickets", "2", "07", ":", "31"],
                    &["Tickets", "3", "07", ":", "26"],
                ),
                (&["Tickets", ":", "31"], &["Tickets", ":", "26"]),
                (&["$", "07", ":", "31", "7"], &["$", "07", ":", "26", "8"]),
                (&["7", "m", "of cable"], &["6", "m", "of cable"]),
            ] {
                assert!(!same(then, now, dialog), "{then:?} {now:?}");
                assert!(!still_say(then, now, SHORT), "{then:?} {now:?}");
            }
        }
    }

    #[test]
    fn who_else_looks_and_what_was_saved_decides_nothing() {
        for passes in [
            "12 people are looking at this",
            "3 others are viewing this item right now",
            "1 person is looking at this page",
            "5 people have this in their cart",
            "Draft saved just now",
            "Draft saved",
            "Saving\u{2026}",
            "All changes saved",
            "Saved at 10:45",
            "Saved 2 minutes ago",
        ] {
            assert_eq!(line(passes), Line::Passes, "{passes}");
        }
        for text in [
            "12 people",
            "2 people in this room",
            "3 people will be removed",
            "12 people are looking at this for $5",
            "People are looking at this",
            "Saved 20",
            "Saved card",
            "Not saved",
            "You saved $20",
            "Changes",
            "now",
        ] {
            assert_eq!(line(text), Line::Text(text.into()), "{text}");
        }
    }
}
