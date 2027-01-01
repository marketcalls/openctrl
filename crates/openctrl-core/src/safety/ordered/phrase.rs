//! Whether a request says a certain phrase, such as the words on a button or "press enter", as an order or as a no.

use super::{About, Begins, Found, Gap, LEADS, No, PRESSES, Request, Verbs, is_in};

impl Request {
    /// Whether it says to do what these words say, or not to do it. They can stand in any order, close to each other, as in "turn
    /// my camera on". The last word about it counts. Nothing if it does not speak of it.
    pub(in crate::safety) fn says_to(&self, phrase: &[&str]) -> Option<bool> {
        const NEAR: usize = 6;
        /// The name of the button has no verb of its own: "Auto renewal", "Two-factor".
        const DOES: &str = "turn switch set enable disable start stop cancel make change add create use end allow join leave \
                            begin get take do";
        /// Too common to be meant wherever they stand: "something like this"
        const COMMON: &str = "like end ring answer connect present push merge get follow going maybe interested report request \
                              meet charge book pay sign attend";
        /// "Don't accept it" is a no to "Accept invitation", but "don't turn it off" is none to "Turn on camera".
        const SAYS_NOTHING_MORE: &str = "it that this them yet now any anything either please";
        let (first, rest) = phrase.split_first()?;
        if self.says_only_what_to_spare(phrase) {
            return None;
        }
        let verbs = Verbs {
            all: first,
            on_buttons: first,
            weak: "",
            about: About::Anything,
            can_wait: true,
        };
        // "Turn on the lamp and turn off the camera" are two wishes.
        let is_next_wish = |at: usize| self.text(at) == "and" && is_in(DOES, self.after(at));
        // "Cancel all my meetings" is said of each "meeting". Not in "as" and "is".
        let one = |word: &str| match word.strip_suffix('s') {
            Some(one) if word.len() > 3 => one.to_owned(),
            _ => word.to_owned(),
        };
        let near = |at: usize, word: &str| {
            let word = one(word);
            let end = self.words.len().min(at + 1 + NEAR);
            let is_one = |next: &usize| !is_next_wish(*next);
            let after = (at..end).take_while(|&next| self.is_together(at, next));
            let mut after = after.take_while(is_one);
            let before = (0..at).rev().take(NEAR);
            let before = before.take_while(|&next| self.is_together(next, at));
            let mut before = before.take_while(is_one);
            after.any(|next| one(self.text(next)) == word)
                || before.any(|next| one(self.text(next)) == word)
        };
        let has_all = |at: usize, words: &[&str]| words.iter().all(|word| near(at, word));
        let is_meant = |at: usize| {
            let is_pressed = is_in(PRESSES, self.before(at));
            let begins = self.begins(at) != Begins::No || is_in(LEADS, self.before(at));
            let is_app = *first != "get" || self.has_any("app apps game games extension");
            let is_clear = !is_in(COMMON, first) || (begins && is_app);
            is_pressed
                || !rest.is_empty()
                || (is_clear && self.is_about_that(at, first, About::Letters))
        };
        let says_nothing_more = |at: usize| {
            let end = (at..self.words.len()).find(|&at| self.words[at].gap >= Gap::Comma);
            let end = end.map_or(self.words.len(), |end| end + 1);
            (at + 1..end).all(|next| is_in(SAYS_NOTHING_MORE, self.text(next)))
        };
        let has_me = rest.iter().any(|word| is_in("me us", word));
        let mut says = None;
        for at in 0..self.words.len() {
            // "Let me know when Sam is in"
            let is_for_me = *first == "let" && is_in("me us", self.after(at)) && !has_me;
            let is_verb = self.is_verb(at, first) && !is_for_me;
            let is_first = is_verb && has_all(at, rest);
            let does = !rest.is_empty() && is_in(DOES, self.text(at)) && has_all(at, phrase);
            let is_whole = is_first || does;
            if !is_whole && !(is_verb && says_nothing_more(at)) {
                continue;
            }
            match self.found(at, 1, &verbs).0 {
                Some(Found::Ordered) if !is_whole => {}
                Some(Found::Ordered) if self.is_behind_a_no(at) => says = Some(false),
                Some(Found::Ordered) if is_meant(at) => says = Some(true),
                Some(Found::Forbidden(No::All)) => says = Some(false),
                Some(Found::Ordered | Found::Forbidden(_)) | None => {}
            }
        }
        // "Buy it, but stop at the summary". "Book" may still lead there.
        let is_last_step = is_in("buy purchase order pay send submit", first);
        // "Submit the form and leave the payment to me" keeps only "Submit payment" from being pressed.
        let pays = !is_in("send submit", first)
            || rest
                .iter()
                .any(|word| is_in("pay payment order purchase", word));
        let ends_before = || pays && self.stops_short_of("pay") || self.stops_short_of(first);
        says.map(|says| says && !(is_last_step && ends_before()))
    }

    /// "Type hello and press enter", and not if it says not to press it.
    pub(in crate::safety) fn presses_return(&self) -> Option<bool> {
        const VERBS: Verbs = Verbs {
            all: "press",
            on_buttons: "press",
            weak: "",
            about: About::Anything,
            can_wait: true,
        };
        let mut says = None;
        for at in 0..self.words.len() {
            let key = at + 1 + usize::from(self.after(at) == "the");
            let is_return = is_in("press hit tap push pressing hitting", self.text(at))
                && is_in("enter return", self.text(key))
                && self.is_together(at, key);
            if !is_return {
                continue;
            }
            match self.found(at, key - at + 1, &VERBS).0 {
                Some(Found::Ordered) => says = Some(true),
                Some(Found::Forbidden(_)) => says = Some(false),
                None => {}
            }
        }
        says
    }
}
