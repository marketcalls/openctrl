//! Waits until letters that were sent to an app are in the field.

use openctrl_core::screen::{Signal, Trouble};
use std::time::{Duration, Instant};

/// How long an app may take to show that something has changed. A person who holds a key gets about 5 letters in this time, and
/// every app keeps up with that.
const REACTION: Duration = Duration::from_millis(150);
/// After the last change there was, so much later there is no more.
const STILL: Duration = Duration::from_millis(20);
/// All words are there, but a sign or a space is missing or looks different.
const NEARLY: Duration = Duration::from_millis(50);
/// The field makes something else of what is typed. It is done with that after so long without a change.
const OTHERWISE: Duration = Duration::from_millis(300);
/// The field shows nothing at all of what was typed.
const NOTHING: Duration = Duration::from_millis(800);
/// How long an app may be busy.
const BUSY: Duration = Duration::from_secs(4);
/// How often to look. The app says when something changes, but not every one does.
const AGAIN: Duration = Duration::from_millis(5);
/// From one look to the next, no more than this counts as silence of the app. If more time went by, the whole computer stood still.
const LOOKED: Duration = Duration::from_millis(50);

/// Letters that have to appear in a field.
pub struct Wanted {
    before: String,
    letters: String,
    /// The same without anything that a field may write in its own way.
    words: String,
    replaced: usize,
}

impl Wanted {
    /// `replaced` is how much of the text before was selected, because the first letter takes its place.
    pub fn new(before: &str, letters: &str, replaced: usize) -> Wanted {
        Wanted {
            before: before.into(),
            letters: tidy(letters),
            words: words(letters),
            replaced,
        }
    }

    /// How long the field has to stay as it is now before the next letters may go out.
    fn patience(&self, now: &str) -> Duration {
        if now == self.before {
            return if self.may_stay() { OTHERWISE } else { NOTHING };
        }
        if self.has_come(&tidy(now), &tidy(&self.before), &self.letters) {
            return Duration::ZERO;
        }
        let has_words = !self.words.is_empty();
        if has_words && self.has_come(&words(now), &words(&self.before), &self.words) {
            return NEARLY;
        }
        OTHERWISE
    }

    /// Whether the field can look the same afterwards: a space at the end, or a letter that takes the place of the same one.
    fn may_stay(&self) -> bool {
        self.words.is_empty() || self.replaced > 0 && tidy(&self.before).contains(&self.letters)
    }

    /// If the same letters were there before, only the length tells whether they are there once more.
    fn has_come(&self, now: &str, before: &str, letters: &str) -> bool {
        let length = |text: &str| text.chars().count();
        match before.contains(letters) {
            true => length(now) + self.replaced >= length(before) + length(letters),
            false => now.contains(letters),
        }
    }
}

/// Waits for these letters. `content` is what is in the field, and `wait` waits for a change in the app, at most so long.
pub fn until_shown(
    wanted: &Wanted,
    content: impl Fn() -> Result<Option<String>, Trouble>,
    wait: impl Fn(Duration) -> bool,
    signal: &Signal,
) -> Result<(), Trouble> {
    let start = Instant::now();
    let mut last = wanted.before.clone();
    let (mut still, mut looked) = (Duration::ZERO, start);
    while start.elapsed() < BUSY {
        let content = content();
        let now = Instant::now();
        still += now.duration_since(looked).min(LOOKED);
        looked = now;
        match content {
            Ok(Some(now)) => {
                if now != last {
                    (last, still) = (now, Duration::ZERO);
                }
                if still >= wanted.patience(&last) {
                    let is_there = last != wanted.before || wanted.may_stay();
                    return is_there.then_some(()).ok_or(Trouble::Unclear);
                }
            }
            // It is busy. What it shows is known only when it answers again.
            Ok(None) | Err(Trouble::NoAnswer) => still = Duration::ZERO,
            Err(_) => return Err(Trouble::Unclear),
        }
        if signal.check() == Err(Trouble::Stopped) {
            return Err(Trouble::Stopped);
        }
        wait(AGAIN);
    }
    Err(Trouble::Unclear)
}

/// Until something has changed and nothing more does. For a field that does not say what is in it.
pub fn settle(wait: impl Fn(Duration) -> bool) {
    let end = Instant::now() + REACTION;
    let mut changed = wait(REACTION);
    while changed && Instant::now() < end {
        changed = wait(STILL);
    }
}

/// Web pages write some spaces in another way.
fn tidy(text: &str) -> String {
    text.replace('\r', "").replace('\u{a0}', " ")
}

pub fn words(text: &str) -> String {
    let letters = text.chars().filter(|it| it.is_alphanumeric());
    letters.flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_words_once_more_have_to_make_the_text_longer() {
        let wanted = Wanted::new("word word ", "word ", 0);
        assert_eq!(wanted.patience("word word "), NOTHING);
        assert_eq!(wanted.patience("word word wo"), OTHERWISE);
        assert_eq!(wanted.patience("word word word "), Duration::ZERO);
        // What was selected goes away with the first letter.
        let wanted = Wanted::new("word word ", "word", 10);
        assert_eq!(wanted.patience("w"), OTHERWISE);
        assert_eq!(wanted.patience("word"), Duration::ZERO);
    }

    #[test]
    fn a_part_of_the_letters_is_not_all_of_them() {
        let wanted = Wanted::new("", "((((", 0);
        // An editor that closes every bracket by itself.
        assert_eq!(wanted.patience("(())"), OTHERWISE);
        assert_eq!(wanted.patience("(((())))"), Duration::ZERO);
        let wanted = Wanted::new("Dear", " Sam, ", 0);
        assert_eq!(wanted.patience("Dear\u{a0}Sam, "), Duration::ZERO);
        assert_eq!(wanted.patience("Dear Sam,"), NEARLY);
        assert_eq!(wanted.patience("Dear Sa"), OTHERWISE);
    }

    #[test]
    fn a_letter_in_the_place_of_the_same_one_changes_nothing() {
        let still = |wanted: &Wanted, now: &str| {
            let content = || Ok(Some(now.to_string()));
            let wait = |limit| {
                std::thread::sleep(limit);
                false
            };
            until_shown(wanted, content, wait, &Signal::default())
        };
        assert_eq!(still(&Wanted::new("1", "1", 1), "1"), Ok(()));
        assert_eq!(still(&Wanted::new("1", "1", 0), "1"), Err(Trouble::Unclear));
        assert_eq!(still(&Wanted::new("1", "2", 1), "1"), Err(Trouble::Unclear));
    }

    /// Then the app stood still as well, and could not show anything.
    #[test]
    fn time_in_which_the_whole_computer_stood_still_does_not_count() {
        let looks = std::cell::Cell::new(0);
        let content = || {
            looks.set(looks.get() + 1);
            Ok(Some(if looks.get() < 5 { "" } else { "word" }.to_string()))
        };
        let wait = |limit| {
            std::thread::sleep(if looks.get() == 1 { NOTHING } else { limit });
            false
        };
        let shown = until_shown(
            &Wanted::new("", "word", 0),
            content,
            wait,
            &Signal::default(),
        );
        assert_eq!(shown, Ok(()));
    }
}
