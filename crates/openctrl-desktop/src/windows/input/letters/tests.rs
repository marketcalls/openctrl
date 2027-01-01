//! With an app that only pretends, so that it can be as slow and as unfriendly as no real one at hand.

use super::super::super::keys::pieces;
use super::super::{Event, RETURN, TAB};
use super::*;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Instant;

/// Takes the letters at once, but shows them later.
struct App {
    /// What is in the field that was judged, and in the one that gets the focus after it.
    fields: RefCell<[String; 2]>,
    /// With the moment from which on each letter can be seen.
    coming: RefCell<VecDeque<(Instant, char)>>,
    /// The most that were on their way at once.
    most: Cell<usize>,
    /// For each letter.
    needs: Duration,
    /// After so many letters the other field has the focus.
    moves_at: usize,
    /// Only Windows would know that at once.
    quietly: bool,
    /// Not even the app would say so.
    never_told: bool,
    says: bool,
    /// What the field makes of each letter.
    makes: fn(char) -> &'static str,
    /// After so many letters, `then` happens.
    at: usize,
    then: RefCell<Box<dyn FnMut()>>,
    sent: Cell<usize>,
    /// How often Return went out.
    keys: Cell<usize>,
}

impl App {
    fn new() -> App {
        App {
            fields: RefCell::default(),
            coming: RefCell::default(),
            most: Cell::new(0),
            needs: Duration::ZERO,
            moves_at: usize::MAX,
            quietly: false,
            never_told: false,
            says: true,
            makes: |_| "",
            at: usize::MAX,
            then: RefCell::new(Box::new(|| ())),
            sent: Cell::new(0),
            keys: Cell::new(0),
        }
    }

    fn show(&self) {
        let mut coming = self.coming.borrow_mut();
        while coming.front().is_some_and(|it| it.0 <= Instant::now()) {
            let letter = coming.pop_front().unwrap().1;
            let mut fields = self.fields.borrow_mut();
            let made = (self.makes)(letter);
            match made {
                "" => fields[0].push(letter),
                "-" => {}
                made => fields[0].push_str(made),
            }
        }
    }

    fn text(&self) -> String {
        self.fields.borrow()[0].clone()
    }

    fn astray(&self) -> String {
        self.fields.borrow()[1].clone()
    }

    fn has_moved(&self) -> bool {
        self.sent.get() >= self.moves_at
    }

    fn type_text(&self, text: &str, sign: Sign) -> Result<(), Trouble> {
        type_into(self, &pieces(text), sign, 0, &Signal::default())
    }
}

impl Field for App {
    fn has_keys(&self) -> Result<(), Trouble> {
        match self.has_moved() && !self.never_told {
            true => Err(Trouble::LostFocus("Other".into())),
            false => Ok(()),
        }
    }

    fn still_has_keys(&self) -> Result<(), Trouble> {
        if self.quietly {
            Ok(())
        } else {
            self.has_keys()
        }
    }

    fn send(&self, input: &Input) -> Result<(), Trouble> {
        self.show();
        let units: Vec<u16> = input
            .iter()
            .filter_map(|event| match event {
                Event::Letter { unit, down: true } => Some(*unit),
                Event::Key { code: TAB, .. } => {
                    self.sent.set(self.moves_at);
                    None
                }
                Event::Key {
                    code: RETURN,
                    down: true,
                    ..
                } => {
                    self.keys.set(self.keys.get() + 1);
                    None
                }
                _ => None,
            })
            .collect();
        for letter in String::from_utf16(&units).unwrap().chars() {
            if self.has_moved() {
                self.fields.borrow_mut()[1].push(letter);
                continue;
            }
            let mut coming = self.coming.borrow_mut();
            let after = coming.back().map_or(Instant::now(), |it| it.0);
            coming.push_back((after.max(Instant::now()) + self.needs, letter));
            self.most.set(self.most.get().max(coming.len()));
            self.sent.set(self.sent.get() + 1);
        }
        if self.sent.get() == self.at {
            (self.then.borrow_mut())();
        }
        Ok(())
    }

    fn content(&self) -> Result<Option<String>, Trouble> {
        self.show();
        Ok(self.says.then(|| self.text()))
    }

    fn wait(&self, limit: Duration) -> bool {
        let before = self.text();
        let end = Instant::now() + limit;
        while Instant::now() < end {
            self.show();
            if self.text() != before {
                return true;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        false
    }
}

const LONG: &str =
    "This text is long enough for several parts, so that something can happen in between.";

#[test]
fn all_of_it_arrives_and_done_means_that_it_is_there() {
    for (sign, says) in [(Sign::Content, true), (Sign::Change, false)] {
        for needs in [Duration::ZERO, Duration::from_millis(3)] {
            let app = App {
                needs,
                says,
                ..App::new()
            };
            assert_eq!(app.type_text(LONG, sign), Ok(()));
            assert_eq!(app.text(), LONG, "{sign:?} {needs:?}");
        }
    }
}

#[test]
fn a_page_that_is_behind_never_has_more_than_a_few_letters_waiting() {
    let needs = Duration::from_millis(4);
    let app = App {
        needs,
        ..App::new()
    };
    assert_eq!(app.type_text(LONG, Sign::Content), Ok(()));
    assert!(app.most.get() <= MOST_ON_THE_WAY, "{}", app.most.get());
    let silent = App {
        needs,
        says: false,
        ..App::new()
    };
    assert_eq!(silent.type_text(LONG, Sign::Change), Ok(()));
    assert!(silent.most.get() <= MOST_UNSEEN, "{}", silent.most.get());
}

#[test]
fn after_stop_no_more_than_the_letters_on_their_way_arrive() {
    for at in [1, 2, 30] {
        let signal = Signal::default();
        let person = signal.clone();
        let app = App {
            needs: Duration::from_millis(4),
            at,
            then: RefCell::new(Box::new(move || person.stop())),
            ..App::new()
        };
        let result = type_into(&app, &pieces(LONG), Sign::Content, 0, &signal);
        assert_eq!(result, Err(Trouble::Stopped));
        assert_eq!(app.sent.get(), at);
    }
}

#[test]
fn stop_is_noticed_while_the_field_is_still_empty() {
    let signal = Signal::default();
    let person = signal.clone();
    let app = App {
        needs: Duration::from_secs(9),
        at: 1,
        then: RefCell::new(Box::new(move || person.stop())),
        ..App::new()
    };
    let start = Instant::now();
    let result = type_into(&app, &pieces(LONG), Sign::Content, 0, &signal);
    assert_eq!(result, Err(Trouble::Stopped));
    assert!(start.elapsed() < Duration::from_millis(500));
}

#[test]
fn a_letter_that_opens_a_question_is_the_last_one() {
    for (sign, says) in [
        (Sign::Certain, true),
        (Sign::Content, true),
        (Sign::Change, false),
    ] {
        for moves_at in [1, 7, 30] {
            let app = App {
                moves_at,
                says,
                ..App::new()
            };
            assert_eq!(app.type_text(LONG, sign), Err(Trouble::Unclear));
            assert_eq!(app.astray(), "", "{sign:?} {moves_at}");
            assert_eq!(app.sent.get(), moves_at);
        }
    }
}

/// Inside a page only the app itself knows about it.
#[test]
fn a_page_that_moves_the_focus_after_the_first_letter_gets_no_second_one() {
    for (sign, says) in [(Sign::Content, true), (Sign::Change, false)] {
        for (text, moves_at) in [(LONG, 1), ("Zoe\tabc", 4)] {
            let app = App {
                moves_at,
                quietly: true,
                says,
                ..App::new()
            };
            assert_eq!(app.type_text(text, sign), Err(Trouble::Unclear));
            assert_eq!(app.astray(), "", "{sign:?} {text}");
        }
    }
}

#[test]
fn a_field_that_writes_it_in_its_own_way_is_no_reason_to_stop() {
    let loud = |it: char| match it {
        't' => "T",
        'g' => "G",
        '\u{27}' => "\u{2019}",
        _ => "",
    };
    // Digits only, as in a field for a phone number.
    let digits = |it: char| if it.is_ascii_digit() { "" } else { "-" };
    for (makes, text, there) in [
        (
            loud as fn(char) -> &'static str,
            "that's it, thanks",
            "ThaT\u{2019}s iT, Thanks",
        ),
        (digits, "+1 (555) 010-2030", "15550102030"),
        (|_| "*", "abc", "***"),
    ] {
        let app = App {
            makes,
            ..App::new()
        };
        assert_eq!(app.type_text(text, Sign::Content), Ok(()), "{text}");
        assert_eq!(app.text(), there);
    }
}

#[test]
fn a_field_that_takes_nothing_does_not_get_all_the_rest() {
    let app = App {
        makes: |_| "-",
        ..App::new()
    };
    assert_eq!(app.type_text(LONG, Sign::Content), Err(Trouble::Unclear));
    assert_eq!(app.sent.get(), 1);
}

#[test]
fn an_app_that_is_too_busy_to_answer_gets_nothing_more_until_it_does() {
    struct Busy(App, Cell<usize>);
    impl Field for Busy {
        fn has_keys(&self) -> Result<(), Trouble> {
            self.0.has_keys()
        }
        fn still_has_keys(&self) -> Result<(), Trouble> {
            self.0.still_has_keys()
        }
        fn send(&self, input: &Input) -> Result<(), Trouble> {
            self.0.send(input)
        }
        fn content(&self) -> Result<Option<String>, Trouble> {
            self.1.set(self.1.get() + 1);
            // Not even the first time.
            if (2..60).contains(&self.1.get()) {
                return Err(Trouble::NoAnswer);
            }
            self.0.content()
        }
        fn wait(&self, limit: Duration) -> bool {
            self.0.wait(limit)
        }
    }
    let app = Busy(App::new(), Cell::new(0));
    let done = type_into(
        &app,
        &pieces("Hi Sam"),
        Sign::Content,
        0,
        &Signal::default(),
    );
    assert_eq!((done, app.0.text()), (Ok(()), "Hi Sam".into()));
    let app = Busy(App::new(), Cell::new(1));
    let done = type_into(
        &app,
        &pieces("Hi Sam"),
        Sign::Content,
        0,
        &Signal::default(),
    );
    assert_eq!((done, app.0.sent.get()), (Err(Trouble::NoAnswer), 0));
}

#[test]
fn letters_go_out_one_by_one_but_none_is_split() {
    let text = "G\u{fc}\u{1f44b}n\n";
    let inputs = typing(&pieces(text));
    let lengths: Vec<_> = inputs.iter().map(Vec::len).collect();
    assert_eq!(lengths, [2, 2, 4, 2, 2]);
}

/// The page of some apps does not say when its focus moves. Then the text in the field is the only sign.
#[test]
fn where_nobody_says_that_the_focus_has_moved_only_a_few_letters_go_astray() {
    let app = App {
        moves_at: 6,
        never_told: true,
        ..App::new()
    };
    let text = "a longer message that goes on and on\n";
    let done = app.type_text(text, Sign::OnlyContent);
    assert_eq!(done, Err(Trouble::Unclear));
    assert_eq!(app.text(), "a long");
    let astray = app.astray();
    assert!(astray.chars().count() <= MOST_UNSEEN, "{astray:?}");
    assert!(!astray.contains('\n'), "and no Return");

    let app = App {
        never_told: true,
        ..App::new()
    };
    app.type_text("all of it arrives", Sign::OnlyContent)
        .unwrap();
    assert_eq!(app.text(), "all of it arrives");
}

/// Return sends a message, so it must not follow letters of which some are missing.
#[test]
fn where_nobody_says_who_has_the_focus_every_letter_has_to_be_there_before_return() {
    assert!(has_all("", "hi", "hi", 0));
    assert!(has_all("\n", "h", "h", 0), "an empty field of some pages");
    assert!(has_all("old", "new", "new", 3), "in the place of the old");
    assert!(has_all("12", "12/34", "34", 0));
    assert!(
        has_all("hi", "hi", " ", 0),
        "a page may drop a space at the end"
    );
    assert!(has_all("hi", "hi yo", " yo", 0));
    assert!(has_all("a cat", "a cat", "a", 1), "the same letter");
    assert!(!has_all("hi ", "hi y", "yo", 0));
    assert!(!has_all("a", "ah", "hi", 0));
    assert!(!has_all("", "", "h", 0));
    assert!(!has_all("100", "100", "1", 3), "nothing has come");
    assert!(
        !has_all("hi", "hi yo", " yo!", 0),
        "the last one is missing"
    );
    assert!(!has_all("", "", "+", 0));
}

/// After Return and Tab the letters are for another field or another message, and nobody would say which one it is. So it does not
/// begin with the first: whoever says it again would send that twice.
#[test]
fn where_nobody_says_who_has_the_focus_nothing_is_begun_that_goes_on_after_a_key() {
    for text in ["one\ttwo", "one\ntwo", "one\n\n"] {
        let app = App {
            never_told: true,
            ..App::new()
        };
        let done = app.type_text(text, Sign::OnlyContent);
        assert!(matches!(done, Err(Trouble::Failed(_))), "{text:?} {done:?}");
        assert_eq!((app.text(), app.astray()), Default::default(), "{text:?}");
    }
}

/// Nothing would show that a key by itself goes to this field. It could send a draft in another one.
#[test]
fn where_nobody_says_who_has_the_focus_a_key_only_follows_letters() {
    let app = App {
        never_told: true,
        ..App::new()
    };
    let done = app.type_text("\n", Sign::OnlyContent);
    assert!(matches!(done, Err(Trouble::Failed(_))), "{done:?}");
    assert_eq!(app.keys.get(), 0);
    app.type_text("one\n", Sign::OnlyContent).unwrap();
    assert_eq!((app.text(), app.keys.get()), ("one".into(), 1));
    // A space that the field does not show says nothing about where the next key goes.
    let app = App {
        never_told: true,
        makes: |it| if it == ' ' { "-" } else { "" },
        ..App::new()
    };
    let done = app.type_text("four \n", Sign::OnlyContent);
    assert_eq!(
        (done, app.keys.get()),
        (Ok(()), 1),
        "shown with the letters"
    );
    let app = App {
        never_told: true,
        makes: |it| if it == ' ' { "-" } else { "" },
        ..App::new()
    };
    let done = app.type_text("hello \n", Sign::OnlyContent);
    assert_eq!((done, app.keys.get()), (Err(Trouble::Unclear), 0));
}

/// Some fields for searching are replaced by another one as soon as the first letter is in them.
#[test]
fn a_field_that_is_gone_after_its_first_letter_does_not_count_as_untouched() {
    struct Goes(App, Cell<usize>);
    impl Field for Goes {
        fn has_keys(&self) -> Result<(), Trouble> {
            self.0.has_keys()
        }
        fn still_has_keys(&self) -> Result<(), Trouble> {
            self.0.still_has_keys()
        }
        fn send(&self, input: &Input) -> Result<(), Trouble> {
            self.0.send(input)
        }
        fn content(&self) -> Result<Option<String>, Trouble> {
            let left = self.1.get();
            self.1.set(left.saturating_sub(1));
            if left == 0 {
                return Err(Trouble::Gone);
            }
            self.0.content()
        }
        fn wait(&self, limit: Duration) -> bool {
            self.0.wait(limit)
        }
    }
    for answers in [1, 2] {
        let field = Goes(App::new(), Cell::new(answers));
        let pieces = pieces("hi");
        let done = type_into(&field, &pieces, Sign::OnlyContent, 0, &Signal::default());
        assert_eq!(done, Err(Trouble::Unclear), "after {answers} answers");
        field.0.show();
        assert_eq!(field.0.text(), "h");
    }
}

/// The same letter was there before, so only a change shows that the new one has come.
#[test]
fn where_nobody_says_who_has_the_focus_a_lost_letter_is_noticed_although_the_old_text_has_it() {
    let app = App {
        never_told: true,
        moves_at: 0,
        ..App::new()
    };
    app.fields.borrow_mut()[0] = "100".into();
    let done = type_into(&app, &pieces("1"), Sign::OnlyContent, 3, &Signal::default());
    assert_eq!(done, Err(Trouble::Unclear));
}

/// Such as one for a phone number. All of the letters are there, and the last one shows that.
#[test]
fn where_nobody_says_who_has_the_focus_a_field_may_still_leave_out_signs() {
    let app = App {
        never_told: true,
        makes: |it| if it == '-' { "-" } else { "" },
        ..App::new()
    };
    assert_eq!(app.type_text("12-34-56", Sign::OnlyContent), Ok(()));
    assert_eq!(app.text(), "123456");
}
