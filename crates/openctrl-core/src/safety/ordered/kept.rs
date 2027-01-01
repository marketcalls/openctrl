//! What is to stay as it is, whatever the rest of a request orders.

use std::ops::Range;

use super::wait::DAYS;
use super::{
    Begins, FORBIDS, Gap, HANDLES, NAMES_NOTHING, OBJECTS, POINTS, Request, SAME_VERBS, Within,
    is_in,
};

/// "Before Wednesday", "after 9"
fn is_a_time(thing: &[&str]) -> bool {
    const HOURS: &str =
        "one two three four five six seven eight nine ten eleven twelve noon midnight lunch dinner";
    let [first, next, ..] = thing else {
        return false;
    };
    let is_number = next.starts_with(|first: char| first.is_ascii_digit());
    is_in("before after until till at", first)
        && (is_number || is_in(DAYS, next) || is_in(HOURS, next))
}

impl Request {
    /// "Delete the old mails, but not the invoice", "except the invoice and the contract", "but don't delete the invoice". Each
    /// with the words that name it. "Keep the invoice" counts only if something is to be deleted.
    pub(in crate::safety) fn exceptions(&self, deletes: bool) -> Vec<Vec<&str>> {
        let mut all = Vec::new();
        for at in 0..self.words.len() {
            let is_passive = self.bare(at) != self.text(at);
            match self.excepts(at, deletes) {
                Some(from) => all.extend(self.things(from)),
                None if is_passive => all.push(self.is_kept_passive(at)),
                None => {}
            }
        }
        // "Not before nine" names nothing that could be paid for.
        all.retain(|thing| !thing.is_empty() && (deletes || !is_a_time(thing)));
        // "But please keep the invoice" is found by both of its words.
        all.dedup();
        all
    }

    /// Who is not to get it: "except Ravi and Kim", "without Ravi", "not to Ravi", "leave Ravi out", "take Ravi out of the copy".
    pub(in crate::safety) fn who_is_left_out(&self) -> Vec<Vec<&str>> {
        let mut all = self.taken_out("take leave keep drop remove");
        for at in 0..self.words.len() {
            let from = match (self.text(at), self.after(at)) {
                _ if self.words[at].within != Within::Request => None,
                ("without", _) => Some(at + 1),
                ("not", "to") => Some(at + 2),
                _ => self.excepts(at, false).map(|at| at + 1),
            };
            all.extend(from.into_iter().flat_map(|from| self.people(from).0));
        }
        all
    }

    /// "Take Ravi and Kim out of the group", with each of them.
    pub(in crate::safety) fn who_is_taken_out(&self) -> Vec<Vec<&str>> {
        self.taken_out("take remove kick throw")
    }

    /// "Don't save over the old one", "without saving it over the old one", with the place of "save". Whoever says that wants to keep
    /// two files, and to lose neither.
    pub(super) fn only_spares_a_file(&self, save: usize) -> bool {
        /// "The old one that Sam sent"
        const MOST: usize = 6;
        /// "Start over", "the meeting is over"
        const ANOTHER_OVER: &str = "start starts starting begin all is was are be it's that's";
        const ANOTHER_PLACE: &str = "there here again and then";
        if !is_in("save saving", self.text(save)) {
            return false;
        }
        (save + 1..=save + MOST)
            .take_while(|&at| at < self.words.len() && self.is_together(save, at))
            .any(|at| match (self.text(at), self.after(at)) {
                ("over", next) => {
                    !is_in(ANOTHER_OVER, self.before(at)) && !is_in(ANOTHER_PLACE, next)
                }
                ("top", "of") => self.before(at) == "on",
                _ => false,
            })
    }

    /// "Don't save over the old one", "don't overwrite it"
    pub(in crate::safety) fn spares_the_old_file(&self) -> bool {
        (0..self.words.len()).any(|at| {
            let is_about_it = self.only_spares_a_file(at) || self.is_verb(at, "overwrite");
            // "Over" would make a limit of it, as in "don't pay over 300".
            is_about_it && (self.forbidding(at)).is_some_and(|no| self.counts_there(no, false))
        })
    }

    /// Whether "don't save", the name of a button, is only in there as "don't save over the old one".
    pub(super) fn says_only_what_to_spare(&self, phrase: &[&str]) -> bool {
        let mut said = (0..self.words.len()).filter(|&at| self.has(at, phrase));
        let spares = |at: usize| self.only_spares_a_file(at + phrase.len() - 1);
        phrase.len() > 1 && said.next().is_some_and(spares) && said.all(spares)
    }

    fn taken_out(&self, verbs: &str) -> Vec<Vec<&str>> {
        const OUT: &str = "out off from";
        let mut all = Vec::new();
        for at in (0..self.words.len()).filter(|&at| is_in(verbs, self.text(at))) {
            // "Leave out Ravi"
            let is_out_first = is_in("out off", self.after(at));
            let (people, last) = self.people(at + 1 + usize::from(is_out_first));
            let is_out = is_out_first || is_in(OUT, self.after(last));
            if is_out && self.is_told(at) == Some(true) {
                all.extend(people);
            }
        }
        all
    }

    /// The names of the people that begin there, and the place of the last word.
    fn people(&self, from: usize) -> (Vec<Vec<&str>>, usize) {
        const LITTLE: &str = "to for from please";
        const ENDS: &str = "out off that about from of in on at with who which because i we he she they it to for but then when if";
        let mut all: Vec<Vec<&str>> = Vec::new();
        let mut one = Vec::new();
        let (mut at, mut last) = (from, from.saturating_sub(1));
        while at < self.words.len() {
            let word = self.text(at);
            let is_first = one.is_empty();
            if is_first && (is_in(POINTS, word) || is_in(LITTLE, word)) {
                at += 1;
                continue;
            }
            let is_next = is_in("and or", word) && self.names(at + 1);
            if is_in(ENDS, word) || is_in("and or", word) && !is_next {
                break;
            }
            if is_next {
                all.push(std::mem::take(&mut one));
            } else {
                one.push(word);
                last = at;
            }
            match self.words[at].gap {
                Gap::None => {}
                Gap::Comma if self.names(at + 1) => all.push(std::mem::take(&mut one)),
                _ => break,
            }
            at += 1;
        }
        all.push(one);
        all.retain(|one| !one.is_empty());
        (all, last)
    }

    /// The place before the words that name an exception.
    fn excepts(&self, at: usize, deletes: bool) -> Option<usize> {
        const EVERYTHING: &str = "all everything anything every each any everybody everyone";
        let next = (self.after(at), self.after(at + 1));
        let is_all = || {
            let mut before = self.start(at, Gap::Comma)..at;
            before.any(|at| is_in(EVERYTHING, self.text(at)))
        };
        match (self.text(at), next.0) {
            ("except", "for") | ("apart" | "aside", "from") => Some(at + 1),
            ("except" | "excluding", _) => Some(at),
            ("other", "than") => Some(at + 1),
            ("but", "not") => Some(at + 1),
            ("but", "keep" | "leave") if deletes => Some(at + 1),
            ("but", "please") if deletes && is_in("keep leave", next.1) => Some(at + 2),
            // "Everything but the invoice", and not "everything, but first show me the list"
            ("but", _) if is_all() && self.names(at + 1) => Some(at),
            ("keep", _) => (deletes && self.keeps(at)).then_some(at),
            ("", _) => None,
            _ if self.forbids_passive(at).is_some() => None,
            _ => {
                let no = self.forbidding(at)?;
                self.is_exception(no, at, at).then_some(at)
            }
        }
    }

    /// "Keep the invoice", but not "keep it that way", "keep going" and "keep the window open".
    fn keeps(&self, at: usize) -> bool {
        const STAYS: &str = "open on off up running visible in there here";
        let end = (at..self.words.len())
            .find(|&it| self.words[it].gap >= Gap::Comma || is_in("and but or", self.after(it)));
        let last = end.map_or("", |end| self.text(end));
        self.words[at].within == Within::Request
            && self.begins(at) != Begins::No
            && !is_in(FORBIDS, self.before(at))
            && self.names(at + 1)
            && !is_in(STAYS, last)
    }

    /// Whether a thing begins there: "the invoice", "my photos", "Kim".
    fn names(&self, at: usize) -> bool {
        let is_name = self.words.get(at).is_some_and(|word| word.is_name);
        is_name || is_in(POINTS, self.text(at)) && !self.after(at).is_empty()
    }

    /// "The invoice, the contract and my photos"
    fn things(&self, from: usize) -> Vec<Vec<&str>> {
        let mut all = Vec::new();
        if self.thing_end(from) == from {
            return all;
        }
        let mut first = from + 1;
        loop {
            let (thing, last) = self.thing_and_end(first);
            let thing: Vec<_> = thing.into_iter().map(|at| self.text(at)).collect();
            let named = thing.iter().copied();
            let named: Vec<_> = named.filter(|word| !is_in(NAMES_NOTHING, word)).collect();
            all.push(if named.is_empty() { thing } else { named });
            let is_pause = self
                .words
                .get(last)
                .is_some_and(|word| word.gap == Gap::Comma);
            let joint = is_in("and or", self.text(last + 1)) && self.words[last].gap <= Gap::Comma;
            let next = last + 1 + usize::from(joint);
            if !(is_pause || joint) || !self.names(next) {
                return all;
            }
            first = next;
        }
    }

    /// The places of the words that name what begins there, and of the last word of it.
    fn thing_and_end(&self, first: usize) -> (Vec<usize>, usize) {
        let is_verb = |at: usize| {
            let lists = [HANDLES, SAME_VERBS[0], "tell pay move rename"];
            let is_thing = is_in(POINTS, self.before(at)) || at == first;
            !is_thing && lists.iter().any(|list| is_in(list, self.text(at)))
        };
        let end = self.thing_end(first);
        let mut places = self.telling(first..end + 1);
        let verb = places.iter().position(|&at| is_verb(at));
        let last = verb.map_or(end, |verb| places[verb] - 1);
        places.truncate(verb.unwrap_or(places.len()));
        (places, last)
    }

    /// The words that name what the verb at this place is about.
    pub(super) fn thing(&self, at: usize) -> Vec<&str> {
        let places = self.telling(at + 1..self.thing_end(at) + 1);
        places.into_iter().map(|at| self.text(at)).collect()
    }

    /// Without "the", "from" and the like.
    fn telling(&self, all: Range<usize>) -> Vec<usize> {
        const SAYS_LITTLE: &str = "from in on of for to with by please";
        let is_little = |at: &usize| {
            let lists = [POINTS, OBJECTS, SAYS_LITTLE];
            lists.iter().any(|list| is_in(list, self.text(*at)))
        };
        all.filter(|at| !is_little(at)).collect()
    }

    /// The place of its last word.
    fn thing_end(&self, at: usize) -> usize {
        const ENDS: &str = "and but then because so if when or";
        let mut at = at;
        while !self.after(at).is_empty()
            && !is_in(ENDS, self.after(at))
            && !self.begins_a_condition(at + 1)
        {
            at += 1;
        }
        at
    }
}
