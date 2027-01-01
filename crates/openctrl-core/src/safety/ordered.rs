//! What a request orders. "Send it" does, "read the mail before you send it", "where is my order?" and "tell Sam to pay" do not.
//! Whoever wants no questions has nothing but these words between the AI and a button, so a word that is only there does not count.

use super::known;
use super::money::{self, Amount};
use super::names::read;
use crate::address::Address;

mod conversation;
mod kept;
mod listening;
mod price;
pub(super) use price::Limit;
mod slides;
mod talk;
mod time;
pub(super) use time::WEEKDAYS;
#[cfg(test)]
mod tests;
mod wait;

/// How a word is parted from the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
enum Gap {
    #[default]
    None,
    Comma,
    Stop,
    Line,
}

/// Where a word stands.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Within {
    #[default]
    Request,
    /// In a question, or behind a word such as "how": "tell me what Sam sent"
    Question,
    /// In what somebody else is to hear or read: "tell Sam to call"
    Message,
    /// The same after a colon or in quotes. There nothing ends it but the end of the line or the quote.
    Quote,
}

#[derive(Debug, Default)]
struct Word {
    text: String,
    gap: Gap,
    /// "Sam's"
    owns: bool,
    is_name: bool,
    /// "$20"
    is_price: bool,
    /// The amount that begins here, and how many of these words it has: "1,000" are two.
    amount: Option<(Amount, usize)>,
    within: Within,
}

#[derive(Debug, PartialEq)]
enum Found {
    Ordered,
    Forbidden(No),
}

/// How much a "don't" holds back.
#[derive(Clone, Copy, Debug, PartialEq)]
enum No {
    All,
    /// "Don't send it to him". Whoever has said "send it" before means somebody else, but whoever said "write to Sam" may not.
    ForSomebody,
    /// "Don't send it to Kim", "don't delete the invoice". It says nothing about what was ordered before.
    ForAnother,
}

#[derive(Clone, Copy, PartialEq)]
enum Begins {
    /// After a break, or after "then"
    Anew,
    WithAnd,
    No,
}

const BEFORE_AN_ORDER: &str = "please now also just then and but ok okay so no yes well hey finally afterwards again alright \
                               right directly immediately quickly simply kindly you can could openctrl computer";
/// After these a word that is also a thing is an order: "please mail Sam", "I want to order".
const LEADS: &str = "to me us lets help go first next or would will";
const POINTS: &str =
    "a an the my your his her their our its this that these those no any some every each all more";
/// "The old order"
const DESCRIBES: &str = "old new last latest first next second third newest oldest recent previous unread open whole full big \
                         long short other same current own";
const BESIDE_A_THING: &str = "of in from with about for on at into by per via as";
/// What is done with a thing: "read mail", "check messages"
const HANDLES: &str = "open launch read check show see view find search close hear get summarize translate print copy delete \
                       forward send write remove save archive sort start switch look";
/// A thing or somebody follows, so the word before it is what to do.
const OBJECTS: &str =
    "a an the my me him her them it this that these those us his our their your all every";
/// Never an order after these: "Sam sent the file that they delete".
const SUBJECTS: &str = "i im we he she they who ill hell shell theyll itll youd id wed";
const ADVERBS: &str =
    "just also now then please really finally quickly simply only kindly always still";
const MODALS: &str = "can could will would shall should may might must";
const NEVER_DID: &str = "cant cannot wont didnt doesnt isnt wasnt havent hasnt couldnt wouldnt";
const FORBIDS: &str = "dont never not without avoid shouldnt mustnt neednt nor";
/// Between the word that forbids and what it forbids: "don't press send", "not to send", "do not ever click on send"
const BETWEEN: &str = "press click hit tap push touch use pressing clicking hitting tapping actually ever yet need needs have \
                       to just already it the that on now any button please really you me let even want wanna wish like going \
                       allowed";
/// They name nothing that stands on the screen: "but not the ones from my bank"
const NAMES_NOTHING: &str = "one ones mail mails email emails message messages file files photo photos picture pictures thing \
                             things stuff";
/// "Write a mail to Sam, but don't send it to Kim": the second verb is about what the first one makes.
const SAME_VERBS: [&str; 3] = [
    "clean clear delete remove erase trash empty wipe",
    "write reply answer respond mail email message text tell post share send forward",
    "buy order purchase book",
];
const PRESSES: &str = "press click hit tap push choose select pressing clicking hitting tapping";
const ASKS: &str = "what whats who whos whom whose where wheres which why how hows is are was were did does am has";
const ASKS_WITHIN: &str = "how what whether which why who whom where when if";
/// Somebody else hears what follows.
const TELLS: &str = "tell ask remind inform notify let";
/// "Text Sam I am late"
const WRITES_TO: &str = "message text";
/// "Reply that I come", "write to Sam: I come"
const WRITES: &str = "tell ask remind inform notify let message text mail email write reply answer respond comment post note \
                      say type add enter put";
const SAYS: &str = "says said saying called named titled";
/// Ends the search for the word that it is about: "start sending"
const BEGINS_DOING: &str =
    "start starting begin continue keep try go finish resume mind and then please";
/// "Not yet"
const LATER: &str = "yet now until till before";
const MONEY: &str =
    "rupee rupees rs inr dollar dollars usd euro euros eur pound pounds money lakh crore";

/// Things that are also a verb, and what makes an order of the thing: "place my order", "leave a comment".
const THINGS: &[(&str, &str)] = &[
    (
        "order orders purchase",
        "place make submit complete finish confirm",
    ),
    ("trash bin", "move put throw take drop drag send"),
    ("call calls", "make start place join do give"),
    (
        "comment review reply answer message mail email text post report request letter",
        "leave write make give create do add compose",
    ),
    (
        "booking reservation appointment",
        "make do confirm complete finish",
    ),
    (
        "payment transfer deposit donation",
        "make do complete finish confirm",
    ),
    ("trade bid tip", "make place leave add give do"),
    ("signature", "add put place draw write insert"),
    ("trial subscription membership", "start begin get buy take"),
    (
        "book rent record stream present push merge commit share vote rate contact ring phone lease sleep lock drop charge \
         clean pay sign cut crop trim",
        "",
    ),
];
/// The same, but mostly a verb.
const ALSO_THINGS: &str =
    "end start finish run launch play stop close restart try update upgrade download change";

pub(super) fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|it| it == word)
}

/// What a kind of step is ordered with.
pub(super) struct Verbs<'a> {
    /// Parted by commas. Each of them can have several words.
    pub all: &'a str,
    /// Those of them that stand on the button itself. Whoever forbids one of them forbids all of it.
    pub on_buttons: &'a str,
    /// Those that say little: "write", "fill"
    pub weak: &'a str,
    pub about: About,
    /// "Read it to me first" puts it off. For something that they can look at afterwards it does not.
    pub can_wait: bool,
}

/// What it is about decides which words mean something else.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum About {
    Anything,
    /// "Write a poem" sends nothing.
    Letters,
    /// In a text for somebody else this is not worth a guess: "tell Sam to come and pay the rent".
    Money,
}

pub(super) struct Request {
    words: Vec<Word>,
    /// The screen shows a price within the limit they gave, so "don't book it if it costs more" holds nothing back.
    pub is_cheap_enough: bool,
}

/// What can be moved and changed as well, and is in no calendar.
const OTHERS: &str = "mail mails email emails message messages file files folder note notes document documents photo link title \
                      name color text list";

impl Request {
    pub(super) fn of(text: &str) -> Request {
        let mut request = Request {
            words: words(text),
            is_cheap_enough: false,
        };
        request.leave_out_phrases();
        request.find_quotes_and_questions();
        request.end_messages();
        request
    }

    /// Whether it says to do this, and does not take it back.
    pub(super) fn orders(&self, verbs: &Verbs) -> bool {
        let (asked, held) = self.heard(verbs);
        let is_left =
            |verb: &&&str| !held.contains(verb) && (held.is_empty() || !is_in(verbs.weak, verb));
        !held.iter().any(|verb| is_in(verbs.on_buttons, verb))
            && asked.iter().any(|verb| is_left(&verb))
    }

    /// Whether it says not to do this, or not yet.
    pub(super) fn holds_back(&self, verbs: &Verbs) -> bool {
        let (_, held) = self.heard(verbs);
        held.iter().any(|verb| is_in(verbs.on_buttons, verb))
    }

    /// What it orders of this, and what it forbids and does not order later.
    fn heard<'a>(&self, verbs: &Verbs<'a>) -> (Vec<&'a str>, Vec<&'a str>) {
        let phrases: Vec<Vec<_>> = verbs
            .all
            .split(',')
            .map(|verb| verb.split_whitespace().collect())
            .collect();
        let mut asked: Vec<&'a str> = Vec::new();
        let mut held: Vec<&'a str> = Vec::new();
        let on_button = |verb: &str| is_in(verbs.on_buttons, verb);
        let mut stays_a_draft = false;
        for at in 0..self.words.len() {
            stays_a_draft |= self.is_only_a_draft(at, &asked);
            let is_ordered = asked.iter().any(|verb| on_button(verb));
            held.extend(self.ends_before(at, verbs.on_buttons, is_ordered));
            let Some(verb) = phrases.iter().find(|verb| self.has(at, verb)) else {
                continue;
            };
            if !self.is_about_that(at, verb[0], verbs.about) {
                continue;
            }
            let (found, begins) = self.found(at, verb.len(), verbs);
            let verb = verb[0];
            match found {
                Some(Found::Ordered) => {
                    asked.push(verb);
                    if begins != Begins::No || self.is_for_the_other(at) {
                        held.retain(|it| *it != verb && !(on_button(it) && on_button(verb)));
                        stays_a_draft &= !self.sends_what_was_written(at);
                    }
                }
                Some(Found::Forbidden(No::ForSomebody)) if asked.contains(&verb) => {}
                Some(Found::Forbidden(No::ForAnother)) if !asked.is_empty() => {}
                Some(Found::Forbidden(_)) => held.push(verb),
                None => {}
            }
        }
        if stays_a_draft && on_button("send") {
            held.push("send");
        }
        (asked, held)
    }

    /// Whether it says to do what these words say, or not to do it. They can stand in any order, close to each other, as in "turn
    /// my camera on". The last word about it counts. Nothing if it does not speak of it.
    pub(super) fn says_to(&self, phrase: &[&str]) -> Option<bool> {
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
    pub(super) fn presses_return(&self) -> Option<bool> {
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

    /// "Right away", "without asking me", "unless I say so": when or how something is not to be done, and not what.
    fn begins_a_condition(&self, at: usize) -> bool {
        let next = self.after(at);
        match self.text(at) {
            "unless" | "immediately" | "directly" | "automatically" => true,
            "right" | "straight" => is_in("away now", next),
            "without" => next.ends_with("ing") || is_in("me my", next),
            "today" | "tonight" => next.is_empty() && !is_in("from of since", self.before(at)),
            _ => false,
        }
    }

    /// "Don't send it", with more behind it, is about the very same letter. "Don't send them the price list" names something new,
    /// and so does "don't delete it from the backup".
    fn is_about_the_same(&self, end: usize) -> bool {
        const OWNERS: &str = "the a an my our your his her their from";
        let is_for_others = self.is_only_for(end) || self.after(end + 3) == "else";
        is_in("it them", self.after(end)) && !is_in(OWNERS, self.after(end + 1)) && !is_for_others
    }

    /// "Trial" in "don't start the free trial", but not "delete" in "I don't need it so delete it"
    fn is_behind_a_no(&self, at: usize) -> bool {
        const ENDS: &str = "and then but instead just so please before";
        const WHO: &str = "i we he she it they";
        /// "I don't want people to delete it", "I don't know who should delete it"
        const LED_BY: &str =
            "to who which that people anybody anyone somebody someone everybody everyone";
        // "I don't want so many of them"
        let is_much = |at: usize| {
            self.text(at) == "so" && is_in("much many often far long few little", self.after(at))
        };
        let start = self.start(at, Gap::Comma);
        let mut before = (start..at).rev();
        let mut before = before
            .by_ref()
            .take_while(|&before| !is_in(ENDS, self.text(before)) || is_much(before));
        let Some(no) = before.find(|&before| is_in(FORBIDS, self.text(before))) else {
            return false;
        };
        // "I don't need this mail any more delete it": nobody hears the comma.
        let mut led = at;
        while self.before(led).ends_with("ly") || is_in("again just still", self.before(led)) {
            led -= 1;
        }
        let led_by = self.before(led);
        let is_led = [LED_BY, WHO, MODALS, BETWEEN, FORBIDS, "you"]
            .iter()
            .any(|list| is_in(list, led_by))
            || self.words[led.max(1) - 1].is_name;
        let next = self.after(at);
        let is_name = self.words.get(at + 1).is_some_and(|word| word.is_name);
        let has_object = !next.is_empty() && (is_in(OBJECTS, next) || is_name);
        // "Don't worry send the report", "I don't have time send it"
        let is_idle = is_in("worry mind bother hesitate", self.after(no))
            || self.after(no) == "have" && self.after(no + 1) == "time";
        let is_order = is_in("it them this that", next) && is_in(WHO, self.before(no));
        // "This mail is not important", "not the first one", "I don't like it": why they want something, and no no.
        let is_reason = match (self.before(no), self.text(no), self.after(no)) {
            (is, "not", _) if is_in("im am is are was were its thats", is) => true,
            ("", "not", which) => is_in("the this that these those", which),
            ("i" | "we", "dont", why) => is_in("like need know", why),
            _ => false,
        };
        let is_other = !is_led && (is_order || (is_idle || is_reason) && has_object);
        !(is_other || self.is_for_the_other(at))
    }

    /// "Don't delete that one delete the other one", "don't send it to Kim send it to Sam": the same verb once more, for something
    /// else. Not "don't send send it".
    fn is_for_the_other(&self, at: usize) -> bool {
        let start = self.start(at, Gap::Comma);
        let mut before = (start..at).rev();
        let Some(no) = before.find(|&it| is_in("dont never not", self.text(it))) else {
            return false;
        };
        let first = no + 1;
        let is_same = first + 1 < at && self.is_verb(first, self.bare(at));
        let is_led = is_in(
            "and or to who which that people i you we they",
            self.before(at),
        ) || self.words[at - 1].is_name
            && !is_in("to for from with", self.before(at - 1));
        let length = at - first;
        let differs = (1..length).any(|it| {
            let there = self.words.get(at + it).map(|word| &word.text);
            there != Some(&self.words[first + it].text)
        });
        let next = self.after(at);
        let is_name = self.words.get(at + 1).is_some_and(|word| word.is_name);
        let has_object = is_in(OBJECTS, next) && !is_in("me us", next) || is_name;
        is_same && !is_led && differs && has_object
    }

    /// "Don't reply to all", "only to Sam, not to everyone"
    pub(super) fn spares(&self, somebody: &str) -> bool {
        (0..self.words.len()).any(|at| {
            let start = self.start(at, Gap::Comma);
            is_in(somebody, self.text(at))
                && self.words[start..at]
                    .iter()
                    .any(|word| is_in(FORBIDS, &word.text))
        })
    }

    /// "Bring the title to the front", "put the box behind the text"
    pub(super) fn sorts_layers(&self) -> bool {
        const VERBS: &str = "bring put move send place";
        const PLACES: &str = "front forward forwards behind back backward backwards";
        let mut both =
            (VERBS.split(' ')).flat_map(|verb| PLACES.split(' ').map(move |place| [verb, place]));
        both.any(|words| self.says_to(&words) == Some(true))
    }

    /// "Move it to two" and "make it every week", but not "move it to the archive". Nothing if it is about neither.
    pub(super) fn changes_a_time(&self) -> Option<bool> {
        const MOVES: &str = "move push shift change put";
        /// "By an hour" and "to the next Friday"
        const BETWEEN: &str = "the a an this next about around half early late";
        const TIMES: &str = "tomorrow today tonight noon midnight morning afternoon evening minutes hour hours day days week \
                             weeks weekend month one two three four five six seven eight nine ten eleven twelve quarter";
        const THINGS: &str = "it this that meeting appointment event booking reservation";
        const HOW: &str = "every daily weekly monthly yearly longer shorter earlier later";
        let is_time = |word: &str| {
            let first = word.chars().next();
            is_in(TIMES, word)
                || known::is_name(word)
                || first.is_some_and(|it| it.is_ascii_digit())
        };
        let new_time = |at: usize| {
            let mut next =
                (at + 1..self.words.len()).take_while(|&next| self.is_together(at, next));
            let to = next
                .find(|&next| is_in("to by", self.text(next)) || is_in(OTHERS, self.text(next)));
            let to = to.filter(|&to| is_in("to by", self.text(to)))?;
            let time = next.find(|&next| !is_in(BETWEEN, self.text(next)))?;
            is_time(self.text(time)).then(|| self.text(to))
        };
        let how = |at: usize| {
            let is_one = self.text(at) == "make" && is_in(THINGS, self.after(at));
            let mut next =
                (at + 1..self.words.len()).take_while(|&next| self.is_together(at, next));
            next.find(|&next| is_one && is_in(HOW, self.text(next)))
                .map(|next| self.text(next))
        };
        let moves = |at: usize| {
            let verb = MOVES.split(' ').find(|verb| self.is_verb(at, verb));
            verb.and_then(|verb| Some([verb, new_time(at)?]))
        };
        let all = 0..self.words.len();
        all.filter_map(|at| moves(at).or_else(|| Some(["make", how(at)?])))
            .filter_map(|words| self.says_to(&words))
            .max()
    }

    /// "Move my three o'clock meeting to Friday", but not "move the mail about the meeting". Nothing if it is about neither.
    pub(super) fn moves_a_meeting(&self) -> Option<bool> {
        const VERBS: &str = "move push shift change put";
        const MEETINGS: &str = "meeting appointment event booking reservation";
        let is_moved = |verb: &str, meeting: &str| {
            (0..self.words.len()).any(|at| {
                let mut next = (at + 1..self.words.len())
                    .take_while(|&next| self.is_together(at, next))
                    .map(|next| self.text(next));
                self.is_verb(at, verb)
                    && next.find(|word| *word == meeting || is_in(OTHERS, word)) == Some(meeting)
            })
        };
        let both = VERBS
            .split(' ')
            .flat_map(|verb| MEETINGS.split(' ').map(move |meeting| [verb, meeting]));
        both.filter(|[verb, meeting]| is_moved(verb, meeting))
            .filter_map(|words| self.says_to(&words))
            .max()
    }

    /// "Keep only the first minute of this video" and "make this clip shorter": the rest of it is to be deleted. "Make a short
    /// video from my clips" is not about deleting anything.
    pub(super) fn keeps_only_a_part(&self) -> bool {
        const RECORDINGS: &str = "video clip recording movie film song audio";
        const LONG: &str = "shorter long seconds minutes";
        let says = |words: &[&str]| self.says_to(words) == Some(true);
        let keeps = || says(&["keep", "only"]) || says(&["keep", "just"]);
        let makes_it = |at: usize| {
            self.text(at) == "make"
                && is_in("this the that my", self.text(at + 1))
                && is_in(RECORDINGS, self.text(at + 2))
        };
        let shortens = || {
            (0..self.words.len()).any(makes_it) && LONG.split(' ').any(|word| says(&["make", word]))
        };
        self.has_any(RECORDINGS) && (keeps() || shortens())
    }

    /// Whether it can mean more than one message.
    pub(super) fn is_for_several(&self) -> bool {
        // No "team", which is one group.
        const SEVERAL: &str = "all every everyone everybody each both them they and also too others list group several many \
                               messages mails emails texts replies answers comments invitations invites reminders people \
                               customers clients guests participants members friends colleagues students parents contacts";
        // "I come at ten" and "ten minutes late" are one message, and so is everything with digits.
        const NUMBERS: &str = "two three four five six seven eight nine ten";
        const BEFORE: &str = "these those the my our your other";
        const TIMES: &str = "o oclock clock am pm past minute minutes hour hours day days week weeks month months year years \
                             percent rupees dollars euros pounds kilometers miles";
        let counts = |at: usize| {
            let next = self.text(at + 1);
            let is_after = at > 0 && is_in(BEFORE, self.text(at - 1));
            next == "of" || is_after && !is_in(TIMES, next)
        };
        (0..self.words.len()).any(|at| match self.text(at) {
            "as" => self.text(at + 1) == "well",
            word if is_in(NUMBERS, word) => counts(at),
            word => is_in(SEVERAL, word),
        }) || self.sends_twice()
    }

    /// "Reply to Kim that I agree, then forward it to Ravi", but not "write Kim that I agree, then send it".
    fn sends_twice(&self) -> bool {
        const SENDS: &str = "send reply answer respond forward write tell text message mail email";
        let is_order = |at: &usize| is_in(SENDS, self.text(*at)) && self.is_told(*at) == Some(true);
        // Somebody who was not named before
        let is_to_another = |at: usize| {
            let end = self.end(at, Gap::Comma);
            let to = (at..end).find(|&it| self.text(it) == "to").unwrap_or(at);
            let is_name = |it: &usize| !is_in(POINTS, self.text(*it));
            let who = (to + 1..end).find(is_name).map(|it| self.text(it));
            who.is_some_and(|who| {
                !is_in(OBJECTS, who) && !self.words[..at].iter().any(|word| word.text == who)
            })
        };
        let mut all = (0..self.words.len()).filter(is_order);
        all.next().is_some()
            && all.any(|at| {
                self.begins(at) == Begins::Anew && (self.text(at) == "forward" || is_to_another(at))
            })
    }

    /// "In separate messages", "each line as a message of its own"
    pub(super) fn wants_a_message_for_each_line(&self) -> bool {
        self.has_any("messages separately") || self.has_any("line") && self.has_any("each every by")
    }

    pub(super) fn has_any(&self, list: &str) -> bool {
        self.words.iter().any(|word| is_in(list, &word.text))
    }

    /// "Find the mail from the bank" is no search on a website. "Find the restaurant from Sam's mail" is one.
    pub(super) fn looks_for_letters(&self) -> bool {
        const LETTERS: &str = "mail mails email emails message messages letter letters chat chats conversation text texts note \
                               notes file files folder folders document documents attachment attachments inbox";
        const ENDS: &str = "from of in on about for with by at to that which who where when";
        let verbs = (0..self.words.len()).filter(|&at| is_in("find look track", self.text(at)));
        verbs.into_iter().any(|at| {
            let out = self.text(at + 1) == "out";
            let first = at + 1 + usize::from(self.text(at) == "look");
            let rest = self.words[first.min(self.words.len())..].iter();
            let mut thing = rest.take_while(|word| out || !is_in(ENDS, &word.text));
            thing.any(|word| is_in(LETTERS, &word.text))
        })
    }

    fn text(&self, at: usize) -> &str {
        self.words.get(at).map_or("", |word| &word.text)
    }

    /// The word before it, if nothing parts them.
    fn before(&self, at: usize) -> &str {
        match at.checked_sub(1) {
            Some(before) if self.words[before].gap == Gap::None => &self.words[before].text,
            _ => "",
        }
    }

    fn after(&self, at: usize) -> &str {
        match self.words.get(at) {
            Some(word) if word.gap == Gap::None => self.text(at + 1),
            _ => "",
        }
    }

    fn is_together(&self, from: usize, to: usize) -> bool {
        self.words[from..to]
            .iter()
            .all(|word| word.gap == Gap::None)
    }

    /// The first word of the part or the sentence that this one is in.
    fn start(&self, at: usize, gap: Gap) -> usize {
        let end = self.words[..at].iter().rposition(|word| word.gap >= gap);
        end.map_or(0, |end| end + 1)
    }

    fn is_verb(&self, at: usize, verb: &str) -> bool {
        let word = self.text(at);
        let stem = word.strip_suffix("ing").unwrap_or_default();
        let bare = verb.strip_suffix('e').unwrap_or(verb);
        let doubled = verb.chars().last().map(|last| format!("{verb}{last}"));
        self.bare(at) == verb
            || (!stem.is_empty() && (stem == bare || Some(stem) == doubled.as_deref()))
    }

    fn has(&self, at: usize, verb: &[&str]) -> bool {
        let mut parts = verb.iter().enumerate();
        let end = at + verb.len();
        end <= self.words.len()
            && self.is_together(at, end - 1)
            && parts.all(|(next, part)| self.is_verb(at + next, part))
    }

    /// Some verbs mean it only with the right words beside them.
    fn is_about_that(&self, at: usize, verb: &str, about: About) -> bool {
        const TICKETS: &str =
            "ticket tickets seat seats cab taxi ride room table flight food pizza";
        const LETTERS: &str =
            "mail email message letter reply comment post review text note answer";
        let end = (at..self.words.len()).find(|&at| self.words[at].gap >= Gap::Comma);
        let rest = &self.words[at + 1..end.map_or(self.words.len(), |end| end + 1).max(at + 1)];
        let has = |list: &str| rest.iter().any(|word| is_in(list, &word.text));
        let next = self.after(at);
        match verb {
            "get" if about == About::Money => has(TICKETS),
            "leave" if self.lets_it_be(at) => false,
            _ if about != About::Letters => true,
            "tell" | "ask" | "remind" | "let" if is_in("me us", next) => false,
            "let" => has("know"),
            "answer" => !is_in("me us", next) && !has("question questions"),
            "say" => !is_in("it that again", next),
            // "Write a poem" stays here, "write a mail" and "write to Sam" do not.
            "write" => match next {
                "to" | "back" => true,
                "her" if is_in("that i im ill to we", self.after(at + 1)) => true,
                "" => false,
                next if is_in(POINTS, next) || is_in("down it in code", next) => {
                    has(LETTERS) || self.writes_in_a_chat(at) || self.writes_to_people(at)
                }
                _ => true,
            },
            _ => true,
        }
    }

    /// "500 rupees", "$20", and the number in "send 500 to Ravi" and "send Ravi 500".
    fn is_money(&self, at: usize) -> bool {
        let is_amount = || {
            let digits = self.text(at).chars().filter(char::is_ascii_digit).count();
            let is_number = digits > 1 && digits == self.text(at).chars().count();
            let next = self.after(at);
            is_number && (next.is_empty() || is_in("to now please", next))
        };
        self.words[at].is_price || is_in(MONEY, self.text(at)) || is_amount()
    }

    /// "Send 500 rupees to Ravi"
    pub(super) fn sends_money(&self) -> bool {
        let verbs = Verbs {
            all: "send, give, wire",
            on_buttons: "send give wire",
            weak: "",
            about: About::Money,
            can_wait: true,
        };
        (0..self.words.len()).any(|at| {
            let end = (at..self.words.len()).find(|&at| self.words[at].gap >= Gap::Comma);
            let end = end.map_or(self.words.len(), |end| end + 1);
            is_in(verbs.on_buttons, self.text(at))
                && (at..end).any(|at| self.is_money(at))
                && matches!(self.found(at, 1, &verbs).0, Some(Found::Ordered))
        })
    }

    /// What the word at this place means, and whether it begins something new.
    fn found(&self, at: usize, length: usize, verbs: &Verbs) -> (Option<Found>, Begins) {
        let nothing = (None, Begins::No);
        let Some(by) = self.what_makes_it_an_order(at) else {
            return nothing;
        };
        let begins = self.begins(by);
        let costs = verbs.about == About::Money;
        let counts = |at: usize| self.counts_there(at, costs);
        if let Some(no) = self.forbidding(by) {
            if !counts(no) {
                return nothing;
            }
            let end = at + length - 1;
            if self.is_a_limit(end) || self.is_cheap_enough && self.is_no_to_a_price(no) {
                return nothing;
            }
            let is_for_another = self.is_only_for(end);
            if is_for_another && self.goes_to_another(end) {
                return (Some(Found::Ordered), begins);
            }
            let how = match () {
                _ if self.is_exception(no, by, end) => No::ForAnother,
                _ if !self.is_kept_passive(by).is_empty() => No::ForAnother,
                _ if is_for_another => No::ForSomebody,
                _ => No::All,
            };
            return (Some(Found::Forbidden(how)), begins);
        }
        let is_plain = matches!(self.words[by].within, Within::Request | Within::Question);
        if is_plain && let Some(waits) = self.waits(by) {
            let found = match waits {
                true => Found::Forbidden(No::All),
                false => Found::Ordered,
            };
            return (Some(found), Begins::No);
        }
        if is_plain && self.is_done_by_them(by, costs) {
            return (Some(Found::Forbidden(No::All)), Begins::No);
        }
        // "Without saving" is itself what they want.
        let says_no = is_in(FORBIDS, self.text(at));
        if !counts(by) || !(says_no || self.is_told_to_openctrl(by)) {
            return nothing;
        }
        if verbs.can_wait && self.is_put_off(by, at + length - 1) {
            return (Some(Found::Forbidden(No::All)), Begins::No);
        }
        (Some(Found::Ordered), begins)
    }

    /// "Don't pay more than 300" is no "don't pay", and "don't send it twice" is no "don't send it".
    fn is_a_limit(&self, at: usize) -> bool {
        let end = self.end(at, Gap::Comma);
        let is_twice = |at: usize| {
            self.text(at) == "twice" || self.text(at) == "two" && self.after(at) == "times"
        };
        if (at + 1..end).any(is_twice) {
            return true;
        }
        let mut at = at;
        while is_in("it them him her me this that", self.after(at)) {
            at += 1;
        }
        is_in("over above", self.after(at))
            || self.after(at) == "more" && self.after(at + 1) == "than"
    }

    /// "Don't send it to Kim but to Sam"
    fn goes_to_another(&self, at: usize) -> bool {
        const FAR: usize = 8;
        let end = self.words.len().min(at + FAR);
        let mut rest = (at..end)
            .take_while(|&next| (at..next).all(|before| self.words[before].gap < Gap::Stop));
        rest.any(|next| self.text(next) == "but" && self.after(next) == "to")
    }

    /// "Delete the old mails, but don't delete the invoice": the same was ordered in this sentence, for something else. "No, don't
    /// delete the mails" takes it back.
    fn is_exception(&self, no: usize, at: usize, end: usize) -> bool {
        const TAKES_BACK: &str = "no stop wait sorry oops actually";
        const ALL_OF_IT: &str = "any anything anyone nothing none all everything";
        let start = self.start(no, Gap::Stop);
        let verb = self.bare(at);
        let is_same =
            |earlier: &usize| self.is_verb(*earlier, verb) || self.is_verb(at, self.text(*earlier));
        let means_the_same = |earlier: &usize| {
            let both = |list: &&str| is_in(list, self.text(*earlier)) && is_in(list, verb);
            SAME_VERBS.iter().any(both)
        };
        let same = (start..no).rev().find(is_same);
        let Some(earlier) = same.or_else(|| (start..no).rev().find(means_the_same)) else {
            return false;
        };
        let one = |word: &str| word.trim_end_matches('s').to_owned();
        let ordered: Vec<_> = self.thing(earlier).into_iter().map(one).collect();
        let (from, thing) = (end + 1, self.thing(end));
        let last = (from..self.words.len()).find(|&at| self.words[at].gap >= Gap::Comma);
        let last = last.map_or(self.words.len(), |last| last + 1);
        let has = |list: &str| (from..last).any(|at| is_in(list, self.text(at)));
        let is_all =
            |at: usize| is_in(ALL_OF_IT, self.text(at)) && !is_in("else other", self.after(at));
        // "Write to Sam, but don't send the message" is about what the other verb makes.
        let makes = |word: &&str| is_in(NAMES_NOTHING, word) || is_in("reply answer letter", word);
        let is_new =
            |word: &&str| !ordered.contains(&one(word)) && (same.is_some() || !makes(word));
        !self.is_about_the_same(end)
            && !(earlier..no).any(|at| is_in(TAKES_BACK, self.text(at)))
            && !has(LATER)
            && !(from..last).any(is_all)
            && thing.iter().any(is_new)
    }

    /// The place of the verb: of the word itself, or of "press" in "press send" and "place" in "place my order".
    fn what_makes_it_an_order(&self, at: usize) -> Option<usize> {
        let start = self.start(at, Gap::Comma);
        let is_thing = self.is_a_thing(at);
        // "Click the field and don't send it" are two things.
        let mut before = (start..at)
            .rev()
            .take_while(|&at| !is_in("and then but", self.text(at)));
        let press = before.find(|&at| is_in(PRESSES, self.text(at)));
        if let Some(press) = press {
            let is_button = is_in("button key icon link", self.after(at));
            let is_direct = press + 1 == at || (press + 2 == at && self.before(at) == "on");
            if !is_thing || is_button || is_direct {
                return Some(press);
            }
        }
        if !is_thing {
            return Some(at);
        }
        let word = self.text(at);
        // "Make the mail friendlier"
        const DIFFERENT: &str = "a bit much even little more less sound look feel read shorter longer bigger smaller larger \
                                 clearer nicer kinder warmer softer friendlier politer simpler easier better stronger \
                                 funnier lighter darker brighter bolder bold italic formal casual polite friendly short \
                                 long clear simple big small nice perfect black white red green blue grey yellow orange";
        let is_changed = is_in(DIFFERENT, self.after(at));
        let (_, made_by) = THINGS.iter().find(|(things, _)| is_in(things, word))?;
        let of = at;
        let makes = |at: &usize| {
            is_in(made_by, self.text(*at))
                && !(is_changed && self.text(*at) == "make")
                && !is_in("me us", self.after(*at))
                && !self.is_a_thing(*at)
                && self.is_a_new_letter(*at, of)
        };
        (start..at).rev().find(makes)
    }

    /// "My order", "check mail", "the end". Elsewhere the same words say what to do.
    fn is_a_thing(&self, at: usize) -> bool {
        const PARTS: &str = "button key icon link option page menu dialog";
        let word = self.text(at);
        if is_in(PARTS, self.after(at)) && is_in(POINTS, self.before(at)) {
            return true;
        }
        let mostly = THINGS.iter().any(|(things, _)| is_in(things, word));
        if !mostly && !is_in(ALSO_THINGS, word) {
            return false;
        }
        let before = self.before(at);
        // "I'll pay"
        if is_in(SUBJECTS, before) {
            return false;
        }
        if before.is_empty() {
            return is_in("orders calls booking reservation appointment payment", word);
        }
        // "Don't pay yet", but not "I don't have the post any more"
        let is_named = self.words[at - 1].owns || is_in(POINTS, before);
        if !is_named && self.forbidding(at).is_some() {
            return false;
        }
        let next = self.after(at);
        let is_object = is_in(OBJECTS, next)
            || self.words.get(at + 1).is_some_and(|next| next.is_name) && !next.is_empty();
        let starts = self.start(at, Gap::Comma);
        // "First call Sam", but "my first call"
        let is_led = is_in("first next", before)
            && (at - 1 == starts || is_in("and then", self.before(at - 1)));
        if self.words[at - 1].owns || (is_in(POINTS, before) && before != "all") {
            return true;
        }
        if before == "to" {
            return is_in(
                "go move switch put back next come over return drag close",
                self.before(at - 1),
            );
        }
        if !is_led
            && (is_in(DESCRIBES, before)
                || is_in(BESIDE_A_THING, before)
                || is_in(HANDLES, before)
                || before == "all")
        {
            return true;
        }
        if is_led || is_object || is_in(BEFORE_AN_ORDER, before) || is_in(LEADS, before) {
            return false;
        }
        let near = (starts..at).rev().take(3);
        let mut near = near.take_while(|&at| !is_in("and then or", self.text(at)));
        mostly || near.any(|at| is_in(POINTS, self.text(at)) || self.words[at].owns)
    }

    /// Whether an order can begin with the word at this place.
    fn begins(&self, at: usize) -> Begins {
        let mut at = at;
        loop {
            match self.before(at) {
                "" | "then" | "but" | "afterwards" => return Begins::Anew,
                "and" => return Begins::WithAnd,
                before if is_in(BEFORE_AN_ORDER, before) || is_in(FORBIDS, before) => at -= 1,
                _ => return Begins::No,
            }
        }
    }

    /// Whether it is said to openctrl at all. Behind "tell Sam …" and in a question, only something new is.
    fn counts_there(&self, at: usize, costs: bool) -> bool {
        const NO_OBJECT: &str = "and or then now later today tomorrow";
        let next = self.after(at);
        let has_object = !next.is_empty() && !is_in(NO_OBJECT, next);
        match (self.words[at].within, self.begins(at)) {
            (Within::Request, _) => true,
            (Within::Question, Begins::No) => self.ends_a_clause(at),
            (Within::Quote, _) | (_, Begins::No) => false,
            (Within::Question, Begins::Anew) => at > self.start(at, Gap::Stop),
            (_, Begins::Anew) => true,
            (Within::Question, Begins::WithAnd) => has_object,
            (_, Begins::WithAnd) => has_object && !costs,
        }
    }

    /// "I don't know what this is delete it": nobody hears the comma, but "is" and "coming" end what was said before.
    fn ends_a_clause(&self, at: usize) -> bool {
        let before = self.before(at);
        let is_end =
            is_in("is are was were", before) || before.len() > 4 && before.ends_with("ing");
        let is_name = self.words.get(at + 1).is_some_and(|word| word.is_name);
        let has_object = is_in("it this that them her him", self.after(at)) || is_name;
        is_end && has_object && !self.text(at).ends_with("ing")
    }

    /// The place of the word that forbids it.
    fn forbidding(&self, at: usize) -> Option<usize> {
        if let Some(no) = self.forbids_passive(at) {
            return Some(no);
        }
        let mut at = at;
        // "Don't send or delete anything"
        let mut lists = false;
        for _ in 0..8 {
            let before = self.before(at);
            match before {
                "" => return self.forbids_a_list(at),
                _ if is_in(FORBIDS, before) => return Some(at - 1),
                "no" if self.text(at).ends_with("ing") => return Some(at - 1),
                "to" if at > 2 && self.has_no_reason(at - 2) => return Some(at - 3),
                // "There is no point in sending it"
                "of" | "in" if at > 2 && self.has_no_reason(at - 2) => return Some(at - 3),
                "off" | "back" if at > 1 && self.before(at - 1) == "hold" => return Some(at - 2),
                "bother" if self.text(at) == "to" || self.text(at).ends_with("ing") => {}
                "or" => lists = true,
                "and" if !lists => return self.forbids_both(at - 1),
                _ if lists || is_in(BETWEEN, before) => {}
                _ => return None,
            }
            at -= 1;
        }
        None
    }

    /// "Don't delete, send or share anything": of one of the words behind the first comma, the place of the "don't". Only bare
    /// words with an "or" at the end are such a list. "Don't delete it, send it" orders the second.
    fn forbids_a_list(&self, at: usize) -> Option<usize> {
        const IDLE: &str = "worry mind bother hesitate wait stop";
        let is_part = |at: usize| at > 0 && self.words[at - 1].gap == Gap::Comma;
        let is_alone = |at: usize| self.words[at].gap >= Gap::Comma;
        if !is_part(at) {
            return None;
        }
        let mut last = at;
        while is_alone(last) && is_part(last + 1) && last + 1 < self.words.len() {
            last += 1;
        }
        let ends = is_in("or nor", self.text(last)) || is_in("or nor", self.after(last));
        let mut first = at - 1;
        while is_part(first) {
            first -= 1;
        }
        let is_no = is_in(FORBIDS, self.before(first)) && !is_in(IDLE, self.text(first));
        (ends && is_no).then(|| first - 1)
    }

    /// "No need", "no reason". `at` is the place of the second word.
    fn has_no_reason(&self, at: usize) -> bool {
        is_in("need reason cause point use sense", self.text(at))
            && is_in("no dont", self.before(at))
    }

    /// The place of the word that forbids what is before this "and" and also what is behind it: "don't go and delete it", "never
    /// open it and delete it". But "don't wait and delete it" is an order.
    fn forbids_both(&self, and: usize) -> Option<usize> {
        /// They say nothing by themselves, so the "don't" is about what comes next.
        const GOES: &str = "go come try rush hurry dare";
        /// They only lead to the second one.
        const LEADS_THERE: &str = "select choose pick mark highlight tick open";
        const SMALL: &str = "you just ever even need have to please now actually really";
        const ENDS: &str = "but so then because if when instead";
        let forbids = |at: usize| {
            is_in("dont never not shouldnt mustnt neednt", self.text(at))
                || self.text(at) == "no" && self.has_no_reason(at + 1)
        };
        let mut before = (self.start(and, Gap::Comma)..and).rev();
        let mut before = before
            .by_ref()
            .take_while(|&at| !is_in(ENDS, self.text(at)));
        let no = before.find(|&at| forbids(at))?;
        let behind = |at: usize| self.text(no + at);
        let first = match self.text(no) {
            "no" => no + 2,
            _ => no + 1,
        };
        let first = (first..and).find(|&at| !is_in(SMALL, self.text(at)))?;
        // "Don't tick the newsletter and submit it" is about a box, and then about the form.
        let is_about_it = || {
            let (verb, object) = (self.text(and + 1), self.after(and + 1));
            match verb {
                "submit" => self.text(first) == "open",
                _ if is_in(SAME_VERBS[0], verb) => true,
                _ => object.is_empty() || is_in("it them this that these those", object),
            }
        };
        let is_for_both = match (self.text(no), behind(1), behind(2)) {
            ("never", "mind", _) => false,
            ("never" | "shouldnt" | "mustnt", ..) => true,
            // "You must not" is read as "you don't", and "you don't have to wait" forbids nothing.
            ("dont", verb, _) if self.before(no) == "you" && !is_in("have need", verb) => true,
            ("dont", "want", who) => who != "to" && (no + 3..and).any(|at| self.text(at) == "to"),
            // "I don't open it" and "it did not open" forbid nothing.
            ("dont" | "not", ..) => {
                is_in(LEADS_THERE, self.text(first))
                    && !is_in("i we did does", self.before(no))
                    && is_about_it()
            }
            _ => false,
        };
        // "Tell Sam not to come and cancel the meeting"
        let object = self.after(and + 1);
        let is_for_sam = self.words[no].within != Within::Request && self.text(first) == "come";
        if is_for_sam && !object.is_empty() && !is_in("it them that this", object) {
            return None;
        }
        (is_for_both || is_in(GOES, self.text(first))).then_some(no)
    }

    /// "Don't send it to Kim" says nothing about Sam.
    fn is_only_for(&self, at: usize) -> bool {
        const THING: &str = "it this that them the mail message email reply file";
        let mut at = at;
        while is_in(THING, self.after(at)) {
            at += 1;
        }
        self.after(at) == "to" && !is_in("anyone anybody me", self.after(at + 1))
    }

    /// Neither "Sam will send it" nor "is sending it".
    fn is_told_to_openctrl(&self, at: usize) -> bool {
        const NOT_AFTER: &str = "before when if once after until unless while as because that";
        const SOMETHING: &str = "how what where when who which way ways something nothing anything things stuff wants wanted \
                                 asked told supposed safe";
        let is_doing = self.text(at).ends_with("ing") && self.text(at).len() > 5;
        let mut at = at;
        while is_in(ADVERBS, self.before(at)) {
            at -= 1;
        }
        let before = self.before(at);
        let is_theirs = |at: usize| at.checked_sub(1).map_or("", |_| self.before(at));
        match before {
            "" => true,
            "you" => {
                let word = is_theirs(at - 1);
                let word = if is_in(MODALS, word) {
                    is_theirs(at - 2)
                } else {
                    word
                };
                !is_in(NOT_AFTER, word)
            }
            "to" => !is_in(SOMETHING, is_theirs(at - 1)) && !self.is_only_noted(at - 1),
            _ if is_doing => is_in(BEGINS_DOING, before),
            // "It sends a mail", but not "open it mail it to Sam"
            "it" if self.before(at - 1).is_empty() => false,
            _ if is_in(SUBJECTS, before) || is_in(NEVER_DID, before) => false,
            _ if is_in(MODALS, before) => {
                let who = is_theirs(at - 1);
                let must = who == "i" && is_in("must should", before);
                let is_begun = self.before(at.saturating_sub(2)).is_empty();
                (who == "you" && !is_in(NOT_AFTER, is_theirs(at - 2))) || (must && is_begun)
            }
            _ => true,
        }
    }

    /// "Remind me to pay", "add a reminder to pay", "Sam asked me to pay". `to` is the place of the "to".
    fn is_only_noted(&self, to: usize) -> bool {
        const ASKED: &str = "asked asks told tells wants wanted expects reminded begged";
        const NOTES: &str = "entry event alarm todo task note";
        const MAKES: &str = "make add create set put write new";
        let part = self.start(to, Gap::Comma)..to;
        let mut said = part.clone().map(|at| self.text(at));
        let is_made = |note: usize| {
            is_in(NOTES, self.text(note))
                && (part.start..note).any(|at| is_in(MAKES, self.text(at)))
        };
        said.any(|word| is_in("remind reminder reminders", word))
            || part.clone().any(is_made)
            || is_in("me us", self.before(to)) && is_in(ASKED, self.before(to - 1))
    }

    /// "Send it", "and mail it to Sam": then it is no longer a draft.
    fn sends_what_was_written(&self, at: usize) -> bool {
        is_in("send submit post publish share forward", self.text(at))
            || is_in("mail email", self.text(at)) && is_in("it this that the", self.after(at))
    }

    /// "Leave it as a draft", "write a draft". But "send the draft" sends it, and "ask Kim for the draft" is about another one.
    fn is_only_a_draft(&self, at: usize, asked: &[&str]) -> bool {
        const BUTTONS: &str = "send submit post publish share forward";
        const PASSES_ON: &str = "mail email message attach forward give";
        const LOOKS: &str = "read open check see review look find summarize show";
        const ITS: &str = "me us the this that my last latest newest old new at";
        if !is_in("draft drafts", self.text(at)) || self.words[at].within != Within::Request {
            return false;
        }
        let start = self.start(at, Gap::Comma);
        // "Read Kim's draft and reply that it looks good" is about another letter.
        let mut looks = at;
        while is_in(ITS, self.before(looks)) || looks > start && self.words[looks - 1].owns {
            looks -= 1;
        }
        // "Reply to Kim and read me the draft" is about this one.
        let is_of_another = asked.is_empty() || (looks..at).any(|at| self.words[at].owns);
        if is_of_another && is_in(LOOKS, self.before(looks)) {
            return false;
        }
        let led = match self.before(at) {
            "the" | "this" | "that" | "my" | "your" => self.before(at - 1),
            _ => "in",
        };
        let is_passed_on =
            (start..at).any(|at| is_in(PASSES_ON, self.text(at)) && !self.is_a_thing(at));
        if is_in("for about with of", led) || is_passed_on && !is_in("in into to as among", led) {
            return false;
        }
        let mut before = (start..at).map(|at| self.text(at));
        let is_sent = asked.iter().any(|verb| is_in(BUTTONS, verb))
            && before.any(|word| is_in(BUTTONS, word));
        let is_kept = self.before(at) == "as"
            || is_in("a my", self.before(at)) && self.before(at - 1) == "as";
        is_kept || !is_sent
    }

    /// They would only hide what is meant: "don't forget to send it", "why don't you send it", "no need to send it".
    fn leave_out_phrases(&mut self) {
        let mut at = 0;
        while at < self.words.len() {
            let text = |next: usize| self.words.get(at + next).map_or("", |word| &*word.text);
            let gone = match [text(0), text(1), text(2)] {
                ["under" | "in", "any", "circumstances" | "case"] => 3,
                ["do", "not", "forget" | "hesitate"] => 3,
                ["dont" | "never", "forget" | "hesitate", _] => 2,
                ["if", "yes" | "so" | "ok" | "okay" | "not", _] => 2,
                ["why", "dont", "you" | "we"] => 3,
                ["if" | "whether", "you", "could" | "would" | "can"] if self.asks_politely(at) => 3,
                ["you", "know", "what"] | ["no", "matter", "what"]
                    if self.begins(at) != Begins::No && text(3) != "to" =>
                {
                    3
                }
                ["guess", "what", _] if self.begins(at) != Begins::No => 2,
                _ => 0,
            };
            let is_small = is_in("to maybe perhaps possibly", text(gone));
            let gone = gone + usize::from(gone > 0 && is_small);
            if gone > 0 {
                // What parted it from the words before stays with them, and what parts it from the next ones, too: "not more than
                // 300 in any case. Book it".
                let is_wish = text(0) == "if" && text(1) == "you" || text(0) == "whether";
                let gap = match self.words[at + gone - 1].gap {
                    // "It would be great, send Sam the report"
                    Gap::None if is_wish => Gap::Comma,
                    gap => gap,
                };
                self.words.drain(at..at + gone);
                if let Some(before) = self.words[..at].last_mut()
                    && gap > before.gap
                {
                    before.gap = gap;
                }
                continue;
            }
            match [text(0), text(1)] {
                ["do" | "must" | "should" | "need", "not"] => {
                    self.words.remove(at);
                    self.words[at].text = "dont".into();
                }
                ["no", "need"] => self.words[at].text = "dont".into(),
                _ => {}
            }
            at += 1;
        }
    }

    /// "It would be great if you could send it", "if you could send it". Not "tell me if you could" and "if you can delete mails".
    fn asks_politely(&self, at: usize) -> bool {
        const POLITE: &str = "great nice good kind lovely wonderful perfect helpful grateful thankful glad happy appreciate \
                              wondering";
        let sentence = self.start(at, Gap::Stop)..at;
        if sentence
            .clone()
            .all(|it| is_in(BEFORE_AN_ORDER, self.text(it)))
        {
            return self.after(at + 1) != "can" && self.text(at) == "if";
        }
        let is_polite = |it: usize| {
            is_in(POLITE, self.text(it))
                || is_in("like love", self.text(it)) && self.after(it) == "it"
        };
        sentence.clone().any(is_polite) && !sentence.clone().any(|it| is_in(WRITES, self.text(it)))
    }

    fn find_quotes_and_questions(&mut self) {
        for at in 0..self.words.len() {
            let is_first = at == self.start(at, Gap::Stop) || {
                let start = self.start(at, Gap::Stop);
                let mut before = (start..at).map(|at| self.text(at));
                before.all(|word| is_in(BEFORE_AN_ORDER, word) && !is_in("you can could", word))
            };
            if self.words[at].within != Within::Request {
                continue;
            }
            let word = self.words[at].text.clone();
            let next = self.after(at).to_owned();
            let asks = is_first && self.is_question(&word, &next);
            let says = word == "say" && !next.is_empty() && !is_in("i you we", self.before(at));
            let says_that =
                is_in("that saying", &word) && self.before(at) != "so" && self.is_written(at);
            if asks || is_in(ASKS_WITHIN, &word) && !is_first {
                self.mark(at, Gap::Stop, Within::Question);
            } else if self.tells_somebody(at) {
                self.mark(at + 2, Gap::Stop, Within::Message);
            } else if says || says_that {
                self.mark(at + 1, Gap::Stop, Within::Message);
            } else if let Some(begin) = is_in("write mail email", &word)
                .then(|| self.message_behind(at))
                .flatten()
            {
                self.mark(begin, Gap::Stop, Within::Message);
            } else if is_in(SAYS, &word) && !self.is_pressed(at) {
                self.mark(at + 1, Gap::Comma, Within::Message);
            }
        }
    }

    /// "Tell Sam …", "write Sam …", "write me …". In "write to Sam" the words come later.
    fn tells_somebody(&self, at: usize) -> bool {
        let (word, next) = (self.text(at), self.after(at));
        let is_let = word == "let" && is_in("it this that", next);
        let tells = is_in(TELLS, word) && !is_in("me us", next) && !is_let;
        let writes = is_in(WRITES_TO, word)
            && !next.is_empty()
            && next != "to"
            && (!is_in(OBJECTS, next) || is_in("me him her them us", next));
        (tells || writes) && self.words[at].gap < Gap::Stop && !self.is_a_thing(at)
    }

    fn is_question(&self, word: &str, next: &str) -> bool {
        const AUXILIARIES: &str = "is are was were does did do will can";
        const SOMEBODY: &str = "you i we they he she it";
        match word {
            "do" | "have" => is_in(SOMEBODY, next),
            "when" => is_in(AUXILIARIES, next),
            "can" | "could" | "may" | "should" | "shall" | "must" | "will" | "would" => {
                next != "you"
            }
            // "Whose order is it", but not "is" in "Is, send it".
            word => is_in(ASKS, word),
        }
    }

    /// Whether a verb of writing stands before it in the same sentence.
    fn is_written(&self, at: usize) -> bool {
        let start = self.start(at, Gap::Stop);
        (start..at).any(|before| is_in(WRITES, self.text(before)) && !self.is_a_thing(before))
            && !is_in(HANDLES, self.before(at))
    }

    fn is_pressed(&self, at: usize) -> bool {
        let start = self.start(at, Gap::Comma);
        (start..at).any(|before| is_in(PRESSES, self.text(before)))
    }

    /// Up to the end of this part, of the sentence or of the line.
    fn mark(&mut self, from: usize, until: Gap, within: Within) {
        for word in self.words.iter_mut().skip(from) {
            if word.within == Within::Request {
                word.within = within;
            }
            if word.gap >= until {
                break;
            }
        }
    }
}

/// Without addresses, because "send.example.com" orders nothing. After a colon behind a verb of writing, and in quotes, the
/// words are for somebody else.
fn words(text: &str) -> Vec<Word> {
    const SHORT_FORMS: &str = "dr mr mrs ms st no vs prof rs";
    const NOBODY: &str = "let it what that there here who he she how where when";
    let mut words: Vec<Word> = Vec::new();
    for line in text.lines() {
        let begin = words.len();
        let mut is_quote = false;
        let mut is_text = false;
        for part in line.split_whitespace() {
            let opens = part.starts_with(['\u{201c}', '"', '\u{2018}', '\u{ab}']);
            let bare =
                part.trim_matches(|c: char| "\u{201c}\u{201d}\"\u{2019}\u{ab}\u{bb}()".contains(c));
            let signs = [',', '.', '!', '?', ';', ':', '\u{964}', '\u{2026}'];
            let ends = bare.trim_end_matches(signs);
            let closes = is_quote || opens;
            let closes = closes && {
                let rest = part.trim_end_matches(signs);
                rest.chars().count() > 1 && rest.ends_with(['\u{201d}', '"', '\u{2019}', '\u{bb}'])
                    || part.ends_with(['\u{201d}', '"', '\u{bb}'])
            };
            let is_pressed = || {
                let mut said = words[begin..].iter().rev();
                let mut said = said.by_ref().take_while(|word| word.gap == Gap::None);
                said.any(|word| is_in(PRESSES, &word.text))
            };
            is_quote |= opens && !is_pressed();
            let within = match is_quote || is_text {
                true => Within::Quote,
                false => Within::Request,
            };
            let is_site =
                ends.contains('.') && Address::read(ends).is_some_and(|read| read.is_ok());
            let read = match is_site {
                true => vec!["site".into()],
                false => read(ends).words,
            };
            let lower = ends.to_lowercase();
            let owner = lower
                .strip_suffix("'s")
                .or_else(|| lower.strip_suffix("\u{2019}s"));
            let owns = owner.is_some_and(|owner| !is_in(NOBODY, owner));
            let mut amount = money::amount(ends).map(|amount| (amount, read.len()));
            for text in read {
                words.push(Word {
                    text,
                    owns,
                    is_name: ends.starts_with(char::is_uppercase),
                    is_price: ends.contains(['$', '\u{20ac}', '\u{a3}', '\u{20b9}', '\u{a5}']),
                    amount: amount.take(),
                    within,
                    ..Word::default()
                });
            }
            is_quote &= !closes;
            let Some(last) = words[begin..].last_mut() else {
                continue;
            };
            let mark = part.trim_end_matches(['\u{201d}', '"', '\u{bb}', ')']);
            last.gap = match mark.chars().next_back() {
                Some('.') if is_in(SHORT_FORMS, &last.text) => Gap::None,
                Some('.' | '!' | '?' | ';' | '\u{964}' | '\u{2026}') => Gap::Stop,
                Some(',' | ':') => Gap::Comma,
                _ => last.gap,
            };
            if mark.ends_with(':') {
                let mut said = words[begin..].iter();
                is_text |= said.any(|word| is_in(WRITES, &word.text));
            }
        }
        if let Some(last) = words[begin..].last_mut() {
            last.gap = Gap::Line;
        }
    }
    words
}
