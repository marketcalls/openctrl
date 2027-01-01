//! "Make a presentation about water pollution", "add a slide about costs". Whoever says that wants slides. "Open the presentation"
//! and "what is a presentation" only speak of some.

use super::talk::only;
use super::{ADVERBS, BEFORE_AN_ORDER, Found, Gap, Request, Verbs, Within, is_in, known};

const SLIDES: &str = "slide slides";
const WHOLE: &str = "presentation presentations ppt ppts pptx slideshow slideshows deck decks";
/// What they are made with. Parted by commas, as in [`Verbs`].
const MAKES: &str = "make, create, build, write, prepare, generate, design, produce, draft, compose, develop, put together, do, \
                     start, begin, come up with";
const ADDS: &str = "add, insert, put, include, append";
/// What changes a whole presentation or single slides.
const CHANGES: &str = "change, edit, update, improve, rework, redo, revise, rewrite, shorten, extend, expand, translate, correct, \
                       fix, simplify, polish, finish, complete, reorder";
/// What is only meant for slides. "Delete the presentation" is about the file.
const SORTS: &str = "delete, remove, duplicate, split, merge, swap, move, replace";
/// What is done to something that stands on a slide, besides what is above.
const WORKS: &str =
    "enlarge, resize, increase, decrease, reduce, crop, paste, place, center, align, set";
/// "Turn this into slides"
const TURNS: &str = "turn, convert, transform, change, put, summarize, summarise, translate, rewrite, pack, write, make, condense";

/// They are there already: "the presentation", "the last slide".
const OLD: &str = "the my your his her their our its this that these those every each all both first second third fourth fifth \
                   last next previous current same";
const ONE_OF_THEM: &str =
    "this that first second third fourth fifth sixth seventh eighth ninth tenth last previous";
const NUMBERS: &str = "one two three four five six seven eight nine ten eleven twelve fifteen twenty thirty forty fifty sixty";
const ONE: &str = "a an one another some";
/// The words for the slides are over, or it was about something else: "a folder for presentations".
const ENDS: &str = "of in from with about for on at into by per via as to and or but so then not than if that which who it them him \
                    i we you he she they me us no is are was were be has have sure ready called named titled instead appointment \
                    reminder note mail email message folder";
/// "The presentation app" is no presentation, and "make the presentation full screen" makes none.
const SOMETHING_ELSE: &str = "app apps application program software tool tools window windows folder folders team page tab mode view \
                              view room hall screen skill skills tip tips template templates outline script plan meeting call chat \
                              event recording recorder reminder date time full fullscreen visible start play go open close is are \
                              was were has sent";

/// The words for some slides, such as "a short sales presentation" or "the last two slides".
struct Slides {
    /// The place of the last word, or of the number behind it.
    end: usize,
    /// "A presentation", "ten slides", and not "the presentation"
    is_new: bool,
    /// A certain one of those that are there: "slide 3", "the last slide"
    is_one: bool,
    /// Not a whole presentation
    is_single: bool,
}

impl Request {
    /// Whether it says to make slides or to change some. What was said last counts.
    pub(in crate::safety) fn orders_slides(&self) -> bool {
        let says = |at| {
            let wishes =
                || (self.wishes_for_slides(at) || self.names_only_slides(at)).then_some(true);
            self.makes_slides(at)
                .or_else(|| self.changes_slides(at))
                .or_else(wishes)
        };
        (0..self.words.len()).filter_map(says).next_back() == Some(true)
    }

    /// The slides that these words begin with.
    fn slides_at(&self, begin: usize) -> Option<Slides> {
        /// "A short, simple presentation"
        const DESCRIBES: &str = "short long simple modern clean clear nice good great beautiful colorful brief small big quick \
                                 professional serious funny friendly new detailed";
        const MOST: usize = 8;
        let is_thing = |at: usize| is_in(SLIDES, self.text(at)) || is_in(WHOLE, self.text(at));
        let first = self.text(begin);
        let is_led = is_in(OLD, first) || is_in(ONE, first) || is_in("any more few several", first);
        let from = begin + usize::from(is_led && self.words[begin].gap == Gap::None);
        let goes_on = |&at: &usize| {
            let word = self.text(at);
            let is_parted = match self.words[at].gap {
                Gap::None => false,
                Gap::Comma => !is_in(DESCRIBES, word),
                _ => true,
            };
            !is_parted && !is_in(ENDS, word) && !is_in("a an the my your", word)
        };
        let end =
            (from..self.words.len().min(from + MOST)).find(|at| is_thing(*at) || !goes_on(at))?;
        if !is_thing(end) {
            return None;
        }
        let is_single = is_in(SLIDES, self.text(end));
        // "Slide deck", "slide show", "presentation file"
        let more =
            (end..).take_while(|&at| is_thing(at + 1) || is_in("show shows file", self.after(at)));
        let more = more
            .take_while(|&at| self.words[at].gap == Gap::None)
            .count();
        let (end, is_single) = (end + more, is_single && more == 0);
        let next = self.after(end);
        let is_of_cards = is_in("deck decks", self.text(end))
            && next == "of"
            && !self.is_count(end + 2)
            && !is_thing(end + 2);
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
        })
    }

    fn is_count(&self, at: usize) -> bool {
        let word = self.text(at);
        is_in(NUMBERS, word) || word.starts_with(|c: char| c.is_ascii_digit())
    }

    /// How many words the verb at this place has, if it is one of these.
    fn verb_of(&self, at: usize, verbs: &str) -> Option<usize> {
        let mut all = verbs
            .split(',')
            .map(|verb| verb.split_whitespace().collect());
        all.find(|verb: &Vec<_>| self.has(at, verb))
            .map(|verb| verb.len())
    }

    /// Whether it says to do this, now or later. Slides can be looked at afterwards, so "show it to me first" holds nothing back.
    fn is_wanted(&self, at: usize, length: usize) -> Option<bool> {
        let verbs = Verbs {
            can_wait: false,
            ..only(self.text(at))
        };
        match self.found(at, length, &verbs).0? {
            Found::Ordered => Some(!self.is_behind_a_no(at)),
            Found::Forbidden(_) => Some(false),
        }
    }

    /// "Make a presentation", "write a summary and a presentation". A no only if it is about all of it, and not in "don't make the
    /// slides too full".
    fn makes_slides(&self, at: usize) -> Option<bool> {
        let length = self.verb_of(at, MAKES)?;
        let wants = self.is_wanted(at, length)?;
        let next = self.object_of(at + length - 1)?;
        let is_over = |end: usize| {
            let rest = self.after(end);
            rest.is_empty() || is_in("now please yet at any after", rest)
        };
        if !wants && is_in("it one any", self.text(next)) && is_over(next) {
            return Some(false);
        }
        let counts = |slides: &Slides| match self.text(at) {
            // "Do presentations need notes" is a question.
            "do" => slides.is_new && (is_in(ONE, self.text(next)) || self.is_count(next)),
            // "Start the presentation" shows it.
            "start" | "begin" => (next..slides.end).any(|at| self.text(at) == "new"),
            _ => true,
        };
        let Some(slides) = self.slides_at(next).filter(counts) else {
            return (wants && self.makes_them_as_well(at, next)).then_some(true);
        };
        (wants || is_over(slides.end)).then_some(wants)
    }

    /// Where the thing begins that is made: behind "me", and behind "it" in "make it a presentation".
    fn object_of(&self, verb: usize) -> Option<usize> {
        let mut next = verb;
        loop {
            let word = self.after(next);
            let behind = self.after(next + 1);
            next += match word {
                "" => return None,
                "me" | "us" | "again" => 1,
                "for" if is_in("me us", behind) => 2,
                "it" | "this" | "that" | "them" if is_in(ONE, behind) => 1,
                _ => return Some(next + 1),
            };
        }
    }

    /// "A summary and a presentation about it", in the same sentence and to the same ears
    fn makes_them_as_well(&self, verb: usize, from: usize) -> bool {
        let end = self.end(verb, Gap::Stop);
        let mut later =
            (from..end).filter(|&at| self.text(at) == "and" || self.words[at].gap == Gap::Comma);
        later.any(|at| {
            let begins = is_in(ONE, self.text(at + 1)) || self.is_count(at + 1);
            let is_same = self
                .words
                .get(at + 1)
                .is_some_and(|it| it.within == self.words[verb].within);
            begins && is_same && self.slides_at(at + 1).is_some_and(|it| it.is_new)
        })
    }

    fn changes_slides(&self, at: usize) -> Option<bool> {
        let length = [CHANGES, ADDS, SORTS, TURNS, WORKS, MAKES].iter();
        let length = length.filter_map(|verbs| self.verb_of(at, verbs)).next()?;
        let wants = self.is_wanted(at, length) == Some(true);
        let next = at + length;
        let changes = || {
            self.changes_them(at, next)
                || self.turns_into_slides(at, next)
                || self.works_on_slides(at, next)
                || self.is_on_a_slide(at)
        };
        (wants && changes()).then_some(true)
    }

    /// "Improve my presentation", "delete slide 4", "add two more slides"
    fn changes_them(&self, verb: usize, next: usize) -> bool {
        let is_one_of = |verbs| self.verb_of(verb, verbs).is_some();
        let Some(slides) = self
            .slides_at(next)
            .filter(|_| self.words[next - 1].gap == Gap::None)
        else {
            return false;
        };
        // "Change the slide" goes on to the next one.
        let goes_on = is_in("change move", self.text(verb)) && slides.is_single && !slides.is_one;
        is_one_of(CHANGES) && !goes_on
            || is_one_of(ADDS) && slides.is_single && slides.is_new
            || is_one_of(SORTS) && slides.is_single && !goes_on
    }

    /// "Turn this report and the table into slides"
    fn turns_into_slides(&self, verb: usize, next: usize) -> bool {
        const FAR: usize = 14;
        let is_far = |to: &str| match to {
            "into" | "as" => true,
            "to" | "in" => !is_in("write make change", self.text(verb)),
            _ => false,
        };
        let mut rest = (next + 1..self.words.len().min(next + FAR))
            .take_while(|&it| self.is_together(verb, it));
        self.verb_of(verb, TURNS).is_some()
            && rest.any(|it| {
                is_far(self.text(it)) && self.slides_at(it + 1).is_some_and(|it| it.is_new)
            })
    }

    /// "Make the heading on slide 3 larger", "add a table to the slides". Not "write a report on the presentation" and "make a copy
    /// of the slides", which make something else.
    fn works_on_slides(&self, verb: usize, next: usize) -> bool {
        const NO_PART: &str = "file files folder mail email message app window cursor mouse summary copy recording calendar time \
                               date";
        let is_new = is_in(ONE, self.text(next));
        let makes = self.verb_of(verb, MAKES).is_some() && self.verb_of(verb, ADDS).is_none();
        // "Write down what he says in the presentation"
        let is_said_of_it = |it: &usize| self.words[*it].within == self.words[verb].within;
        let mut rest = (next + 1..self.words.len())
            .take_while(|&it| self.is_together(verb, it))
            .take_while(is_said_of_it);
        rest.any(|to| {
            let is_part = || !(next..to).any(|it| is_in(NO_PART, self.text(it)));
            let fits = |slides: Slides| match self.text(to) {
                "of" | "from" => !is_new,
                _ => !makes || slides.is_one || !is_new,
            };
            is_in("on onto in into to from of", self.text(to))
                && is_part()
                && self.slides_at(to + 1).is_some_and(fits)
        })
    }

    /// "On slide 3, make the title shorter", "in the presentation change the first title"
    fn is_on_a_slide(&self, verb: usize) -> bool {
        let start = self.start(verb, Gap::Stop);
        let first = (start..verb).find(|&at| !is_in(BEFORE_AN_ORDER, self.text(at)));
        let Some(first) = first.filter(|&at| is_in("on in", self.text(at))) else {
            return false;
        };
        self.slides_at(first + 1).is_some_and(|slides| {
            slides.end < verb
                && (slides.end + 1..verb).all(|at| is_in(BEFORE_AN_ORDER, self.text(at)))
        })
    }

    /// "I need a presentation about water", "give me ten slides", "can I have a deck"
    fn wishes_for_slides(&self, at: usize) -> bool {
        let mut first = at;
        while is_in(ADVERBS, self.before(first)) {
            first -= 1;
        }
        // "I would really like": the words before "really"
        let (who, before) = match self.before(first) {
            "" => ("", ""),
            who => (who, self.before(first - 1)),
        };
        let is_ours = is_in("i we", who);
        let asks = is_ours && is_in("can could may", before);
        let would = is_in("id wed", who) || who == "would" && is_in("i we", before);
        let has = is_in("have get", self.after(at + 1)) && self.after(at) == "to";
        let (wishes, next) = match self.text(at) {
            "want" | "need" | "wanna" => (is_ours, at + 1),
            "like" | "love" if has => (would, at + 3),
            "like" | "love" => (would, at + 1),
            "give" | "get" if is_in("me us", self.after(at)) => {
                (self.is_wanted(at, 1) == Some(true), at + 2)
            }
            "have" | "get" => (asks, at + 1),
            _ => return false,
        };
        let is_ours = self.words[at].within == Within::Request || asks;
        wishes
            && is_ours
            && !self.is_behind_a_no(at)
            && self.is_together(at, next.min(self.words.len()))
            && self.slides_at(next).is_some_and(|slides| slides.is_new)
    }

    /// "Presentation about water pollution", "ten slides on rivers", and nothing that says more about it
    fn names_only_slides(&self, at: usize) -> bool {
        const SAYS_MORE: &str = "is are was were has have had starts begins ends needs takes";
        let start = self.start(at, Gap::Stop);
        let begins = (start..at).all(|it| is_in(BEFORE_AN_ORDER, self.text(it)));
        let end = self.end(at, Gap::Stop);
        if !begins
            || self.words[at].within != Within::Request
            || is_in(BEFORE_AN_ORDER, self.text(at))
        {
            return false;
        }
        let Some(slides) = self.slides_at(at).filter(|slides| slides.is_new) else {
            return false;
        };
        let behind = slides.end + 2;
        let is_about = match self.after(slides.end) {
            "about" | "regarding" | "covering" => true,
            // "Presentation on Monday", "presentation on 5 March"
            "on" => !known::is_name(self.text(behind)) && !self.is_count(behind),
            "of" | "for" => self.is_count(at),
            "with" => self.slides_at(behind).is_some(),
            _ => false,
        };
        is_about && !(at..end).any(|it| is_in(SAYS_MORE, self.text(it)))
    }
}
