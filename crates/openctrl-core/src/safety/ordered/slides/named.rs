//! The words for some slides, such as "a short sales presentation" or "the last two slides".

use super::super::{Gap, HANDLES, Request, is_in};
use super::{OLD, ONE};

const SLIDES: &str = "slide slides";
const WHOLE: &str = "presentation presentations ppt ppts pptx slideshow slideshows deck decks";
const ONE_OF_THEM: &str =
    "this that first second third fourth fifth sixth seventh eighth ninth tenth last previous";
pub(super) const NUMBERS: &str = "two three four five six seven eight nine ten eleven twelve fifteen twenty thirty forty fifty sixty";
/// "A short, simple presentation"
const DESCRIBES: &str = "short long simple modern clean clear nice good great beautiful colorful brief small big quick \
                         professional serious funny friendly new detailed";
/// The words for the slides are over, or it was about something else: "a folder for presentations". Some of them may stand in the
/// middle, see [`Request::is_inside`].
const ENDS: &str = "of in from with about for on at into by per via as to and or but so then not than if that which who it them him \
                    i we you he she they me us no is are was were be has have sure ready called named titled instead appointment \
                    reminder note mail email message folder";
/// "The presentation app" is no presentation, and "make the presentation full screen" makes none.
const SOMETHING_ELSE: &str = "app apps application program software tool tools window windows folder folders team page tab mode view \
                              view room hall screen skill skills tip tips template templates outline script plan meeting call chat \
                              event recording recorder reminder date time full fullscreen visible start play go open close is are \
                              was were has sent public private available accessible shared online offline";
/// What is made of a presentation or about one. Behind them no "of" and no "to" leads on to slides that are made.
const OTHERS: &str = "mail mails email emails message messages note notes reminder event appointment meeting call summary copy video \
                      recording report list folder file document photo picture image screenshot poster poem plan task todo entry \
                      link invitation comment reply answer post";

pub(super) struct Slides {
    /// The place of the last word, or of the number behind it.
    pub end: usize,
    /// "A presentation", "ten slides", and not "the presentation"
    pub is_new: bool,
    /// A certain one of those that are there: "slide 3", "the last slide"
    pub is_one: bool,
    /// Not a whole presentation
    pub is_single: bool,
    /// "A slide" and "slide 3", and not "ten slides"
    pub is_only_one: bool,
    /// How much is said of them.
    pub kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    /// "Any slides", "the presentation"
    Bare,
    /// "A long presentation"
    Described,
    /// "A title slide", "a sales presentation"
    Certain,
}

impl Request {
    /// The slides that these words begin with.
    pub(super) fn slides_at(&self, begin: usize) -> Option<Slides> {
        let first = self.text(begin);
        let is_led = is_in(OLD, first) || is_in(ONE, first) || is_in("any more few several", first);
        let from = begin + usize::from(is_led && self.words[begin].gap == Gap::None);
        let end = self.thing_from(from, is_in(ONE, first))?;
        let is_single = is_in(SLIDES, self.text(end));
        // "Slide deck", "slide show", "presentation file"
        let more = (end..)
            .take_while(|&at| self.is_thing(at + 1) || is_in("show shows file", self.after(at)));
        let more = more
            .take_while(|&at| self.words[at].gap == Gap::None)
            .count();
        let kind = self.kind_of(begin, end);
        let (end, is_single) = (end + more, is_single && more == 0);
        let next = self.after(end);
        let is_of_cards = is_in("deck decks", self.text(end))
            && next == "of"
            && !self.is_count(end + 2)
            && !self.is_thing(end + 2);
        if is_in(SOMETHING_ELSE, next) || is_of_cards {
            return None;
        }
        let number = match next {
            "" => 0,
            "number" => 2,
            _ => usize::from(self.is_count(end + 1)),
        };
        let has_number = is_single && number > 0;
        let is_one = has_number || (begin..end).any(|at| is_in(ONE_OF_THEM, self.text(at)));
        Some(Slides {
            end: (end + number).min(self.words.len() - 1),
            is_new: !is_one && !is_in(OLD, first) && !self.words[begin].owns,
            is_one: is_one && is_single,
            is_single,
            is_only_one: is_single && self.text(end) == "slide",
            kind,
        })
    }

    fn is_thing(&self, at: usize) -> bool {
        is_in(SLIDES, self.text(at)) || is_in(WHOLE, self.text(at))
    }

    pub(super) fn is_count(&self, at: usize) -> bool {
        let word = self.text(at);
        is_in(NUMBERS, word) || word.starts_with(|c: char| c.is_ascii_digit())
    }

    /// Where "slide" or "presentation" stands in the words that begin here. `is_led` by an "a", so that a whole title may follow.
    fn thing_from(&self, from: usize, is_led: bool) -> Option<usize> {
        const MOST: usize = 9;
        for at in from..self.words.len().min(from + MOST) {
            if self.is_thing(at) {
                return Some(at);
            }
            let word = self.text(at);
            let is_parted = match self.words[at].gap {
                Gap::None => false,
                Gap::Comma => !is_in(DESCRIBES, word),
                _ => true,
            };
            let is_over = is_in(ENDS, word) && !self.is_inside(from, at, is_led);
            if is_parted || is_over || is_in("a an the my your", word) {
                return None;
            }
        }
        None
    }

    /// Whether a word that mostly ends the words for the slides stands in the middle of them: "a short and simple presentation", "a
    /// thank you slide". They begin at `from`.
    fn is_inside(&self, from: usize, at: usize, is_led: bool) -> bool {
        let (before, next) = (self.before(at), self.after(at));
        let leads_on =
            is_led && !self.is_thing(at + 1) && !(from..at).any(|it| is_in(OTHERS, self.text(it)));
        match self.text(at) {
            // "Make a note and open the presentation" are two things.
            "and" if is_led => {
                !is_in(HANDLES, next) && !is_in("share present play go tell ask give turn", next)
            }
            "and" => is_in(DESCRIBES, before) && is_in(DESCRIBES, next),
            "to" | "or" if at > from && self.is_count(at - 1) && self.is_count(at + 1) => true,
            "to" => leads_on && is_in("easy simple quick hard nice fun how", before),
            "of" => leads_on,
            // "A made in India presentation", and not "a picture in title slide". Behind "put the first one back in" there is nothing.
            "in" => leads_on && self.words.get(at + 1).is_some_and(|it| it.is_name),
            "about" => is_in("us me", next),
            "us" | "me" => is_led && is_in("about contact meet join why", before),
            "you" => before == "thank",
            // "A who we are slide"
            "who" | "it" => leads_on && is_in("we are is it", next),
            "we" | "are" | "is" => is_led && is_in("who what where how why we it", before),
            _ => false,
        }
    }

    /// What is said of the slides between these places.
    fn kind_of(&self, begin: usize, end: usize) -> Kind {
        let is_bare = |at| {
            [OLD, ONE, "any no single"]
                .iter()
                .any(|it| is_in(it, self.text(at)))
                || self.is_count(at)
        };
        let others = (begin..end).filter(|&at| !is_bare(at));
        others.fold(Kind::Bare, |kind, at| match kind {
            Kind::Certain => Kind::Certain,
            _ if is_in(DESCRIBES, self.text(at)) => Kind::Described,
            _ => Kind::Certain,
        })
    }
}
