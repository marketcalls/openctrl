//! "Make a presentation about water pollution", "add a slide about costs". Whoever says that wants slides. "Open the presentation"
//! and "what is a presentation" only speak of some.

mod named;
mod plans;

use super::talk::only;
use super::{
    ADVERBS, BEFORE_AN_ORDER, FORBIDS, Found, Gap, HANDLES, Request, Verbs, Within, is_in, known,
};
use crate::safety::slides::Said;
use named::{Kind, Slides};
use plans::Meant;

/// What they are made with. Parted by commas, as in [`Verbs`].
const MAKES: &str = "make, create, build, write, prepare, generate, design, produce, draft, compose, develop, put together, do, \
                     start, begin, come up with";
const ADDS: &str = "add, insert, put, include, append";
/// What changes a whole presentation or single slides.
const CHANGES: &str = "change, edit, update, improve, rework, redo, revise, rewrite, shorten, extend, expand, translate, correct, \
                       fix, simplify, polish, finish, complete, reorder";
/// What is only meant for slides. "Delete the presentation" is about the file.
const SORTS: &str = "delete, remove, take out, take away, get rid of, drop, duplicate, split, merge, swap, move, replace";
/// What is done to something that stands on a slide, besides what is above.
const WORKS: &str =
    "enlarge, resize, increase, decrease, reduce, crop, paste, place, center, align, set";
/// "Turn this into slides"
const TURNS: &str = "turn, convert, transform, change, put, summarize, summarise, translate, rewrite, pack, write, make, condense";

/// They are there already: "the presentation", "the last slide".
const OLD: &str = "the my your his her their our its this that these those every each all both first second third fourth fifth \
                   last next previous current same";
const ONE: &str = "a an one another some";
const SLIDE: &str = "slide slides";

/// What the person wants of something that is said.
#[derive(Clone, Copy, PartialEq)]
enum Wish {
    Wanted,
    Forbidden,
    /// It is only told, see [`Meant::Told`].
    Told,
}

/// So many words of a sentence belong to one verb. Speech to text writes no stops for some people, and then all that they say is one
/// sentence.
const FAR: usize = 40;

impl Request {
    /// What it says about making and changing slides, one after the other.
    pub(in crate::safety) fn says_of_slides(&self) -> impl Iterator<Item = Said> {
        (0..self.words.len()).filter_map(|at| {
            let wishes = || {
                (self.wishes_for_slides(at) || self.names_only_slides(at)).then_some(Said::Makes)
            };
            self.makes_slides(at)
                .or_else(|| self.changes_slides(at))
                .or_else(wishes)
                .or_else(|| self.has_to_give_one(at).then_some(Said::Told))
        })
    }

    /// "The presentation", "slide 3", "these slides"
    pub(in crate::safety) fn speaks_of_slides_there(&self) -> bool {
        (0..self.words.len()).any(|at| {
            let first = self.text(at);
            let begins = is_in(OLD, first) || is_in(SLIDE, first);
            begins && self.slides_at(at).is_some_and(|it| !it.is_new)
        })
    }

    /// How many words the verb at this place has, if it is one of these.
    fn verb_of(&self, at: usize, verbs: &str) -> Option<usize> {
        let mut all = verbs
            .split(',')
            .map(|verb| verb.split_whitespace().collect());
        all.find(|verb: &Vec<_>| self.has(at, verb))
            .map(|verb| verb.len())
    }

    /// Whether it says to do this, now or later, and nothing if it only speaks of it. Slides can be looked at afterwards, so "show it
    /// to me first" holds nothing back.
    fn is_wanted(&self, at: usize, length: usize) -> Option<Wish> {
        let verbs = Verbs {
            can_wait: false,
            ..only(self.text(at))
        };
        let wish = match self.found(at, length, &verbs).0? {
            Found::Ordered if !self.is_behind_a_no(at) => Wish::Wanted,
            Found::Ordered | Found::Forbidden(_) => return Some(Wish::Forbidden),
        };
        match self.is_meant(at) {
            Meant::Now => Some(wish),
            Meant::Told => Some(Wish::Told),
            Meant::Nothing => None,
        }
    }

    /// Nothing follows that says more about it, as in "don't make the slides too full".
    fn is_over(&self, end: usize) -> bool {
        let rest = self.after(end);
        rest.is_empty()
            || is_in("now please yet at any after", rest)
            || rest == "for" && is_in("me us", self.after(end + 1))
    }

    /// "Make a presentation", "write a summary and a presentation".
    fn makes_slides(&self, at: usize) -> Option<Said> {
        let length = self.verb_of(at, MAKES)?;
        let wish = self.is_wanted(at, length)?;
        let next = self.object_of(at + length - 1)?;
        if wish == Wish::Wanted && self.is_to_be_presented(next) {
            return Some(Said::Makes);
        }
        if is_in("it one any", self.text(next)) && self.is_over(next) {
            return match wish {
                Wish::Wanted => Some(Said::MakesIt),
                Wish::Forbidden => Some(Said::Not),
                Wish::Told => None,
            };
        }
        let counts = |slides: &Slides| match self.text(at) {
            // "Do presentations need notes" is a question.
            "do" => slides.is_new && (is_in(ONE, self.text(next)) || self.is_count(next)),
            // "Start the presentation" shows it.
            "start" | "begin" => (next..slides.end).any(|at| self.text(at) == "new"),
            _ => true,
        };
        let slides = self.slides_at(next).filter(counts);
        match (wish, slides) {
            (Wish::Wanted, None) => self.makes_them_as_well(at, next).then_some(Said::Makes),
            (Wish::Told, None) => None,
            (Wish::Forbidden, slides) => self.takes_back(&slides?),
            // Without the others, one slide is a change of them.
            (Wish::Wanted, Some(slides)) if slides.is_only_one => Some(Said::Changes),
            (Wish::Wanted, Some(_)) => Some(Said::Makes),
            (Wish::Told, Some(_)) => Some(Said::Told),
        }
    }

    /// "Prepare something I can present"
    fn is_to_be_presented(&self, at: usize) -> bool {
        let behind = |word: usize| self.after(at + word);
        let presents = |at: usize| is_in("present", self.after(at));
        is_in("something anything", self.text(at))
            && (behind(0) == "to" && presents(at + 1)
                || is_in("i we", behind(0))
                    && is_in("can could will should must", behind(1))
                    && presents(at + 2))
    }

    /// What a no to these slides is about. "Don't make a title slide" says nothing against the others, and "don't make a long
    /// presentation" nothing against a short one.
    fn takes_back(&self, slides: &Slides) -> Option<Said> {
        if !self.is_over(slides.end) {
            return None;
        }
        match slides.kind {
            Kind::Bare if !slides.is_one => Some(Said::Not),
            Kind::Described => None,
            Kind::Bare | Kind::Certain if slides.is_single => Some(Said::ChangesNot),
            Kind::Bare | Kind::Certain => Some(Said::Not),
        }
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
        let end = self.end(verb, Gap::Stop).min(from + FAR);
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

    fn changes_slides(&self, at: usize) -> Option<Said> {
        let length = [CHANGES, ADDS, SORTS, TURNS, WORKS, MAKES].iter();
        let mut length = length.filter_map(|verbs| self.verb_of(at, verbs));
        let length = (length.next()).or_else(|| self.takes_one_out(at).then_some(1))?;
        let wish = self.is_wanted(at, length)?;
        let next = at + length;
        if wish == Wish::Forbidden {
            let is_it = is_in("it them", self.after(next - 1)) && self.is_over(next);
            let slides = || self.slides_at(next).filter(|it| self.is_over(it.end));
            return (is_it || slides().is_some()).then_some(Said::ChangesNot);
        }
        let changes = self.changes_them(at, next)
            || self.turns_into_slides(at, next)
            || self.works_on_slides(at, next)
            || self.takes_one_out(at)
            || self.is_on_a_slide(at);
        changes.then_some(match wish {
            Wish::Told => Said::Told,
            _ => Said::Changes,
        })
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

    /// "Take slide 4 out", "take the last slide away". Not "take slide 4 out of the printer".
    fn takes_one_out(&self, verb: usize) -> bool {
        let Some(slides) = self.slides_at(verb + 1).filter(|it| it.is_single) else {
            return false;
        };
        let out = slides.end + 1;
        let goes_on = self.after(out) == "of";
        self.text(verb) == "take"
            && is_in("out away", self.text(out))
            && (!goes_on || self.slides_at(out + 2).is_some())
    }

    /// The words behind the verb that are said in one breath with it, and to the same ears. Not in "write down what he says in the
    /// presentation".
    fn breath(&self, verb: usize, next: usize) -> impl Iterator<Item = usize> {
        let goes_on = move |at: &usize| {
            self.words[at - 1].gap == Gap::None && self.words[*at].within == self.words[verb].within
        };
        let is_one = self.is_together(verb, next.min(self.words.len()));
        let end = if is_one {
            self.words.len().min(next + FAR)
        } else {
            0
        };
        (next + 1..end).take_while(goes_on)
    }

    /// "Turn this report and the table into slides"
    fn turns_into_slides(&self, verb: usize, next: usize) -> bool {
        let is_far = |to: &str| match to {
            "into" | "as" => true,
            "to" | "in" => !is_in("write make change", self.text(verb)),
            _ => false,
        };
        let leads_to_some =
            |it: usize| is_far(self.text(it)) && self.slides_at(it + 1).is_some_and(|it| it.is_new);
        // Behind "put that", the words could be a text for somebody, and here they name the slides.
        let is_that = || self.after(next - 1) == "that" && !self.after(next).is_empty();
        self.verb_of(verb, TURNS).is_some()
            && (self.breath(verb, next).any(leads_to_some) || is_that() && leads_to_some(next + 1))
    }

    /// "Make the heading on slide 3 larger", "add a table to the slides". Not "write a report on the presentation" and "make a copy
    /// of the slides", which make something else.
    fn works_on_slides(&self, verb: usize, next: usize) -> bool {
        const NO_PART: &str = "file files folder mail email message app window cursor mouse summary copy recording calendar time \
                               date";
        /// They belong to the presentation and stand on no slide. What is said of them is no matter: "a picture of people".
        const AROUND_IT: &str = "invitation invitations invite invites password access permission permissions people participant \
                                 participants member members viewer viewers editor editors guest guests";
        const LEADS_ON: &str = "on onto in into to from of";
        let is_new = is_in(ONE, self.text(next));
        let makes = self.verb_of(verb, MAKES).is_some() && self.verb_of(verb, ADDS).is_none();
        let fits = |to: usize, slides: &Slides| match self.text(to) {
            "of" | "from" => !is_new,
            _ => !makes || slides.is_one || !is_new,
        };
        let is_it = |to: usize, slides: &Slides| {
            fits(to, slides)
                && !self.goes_elsewhere(verb, to, slides)
                && !self.is_about_somebody(next, to, slides)
        };
        if self.puts_a_recording(verb, next) {
            return true;
        }
        if is_in(NO_PART, self.text(next)) || is_in(AROUND_IT, self.text(next)) {
            return false;
        }
        let mut is_the_thing = true;
        for to in self.breath(verb, next) {
            let word = self.text(to);
            let leads_on = is_in(LEADS_ON, word);
            is_the_thing &= !leads_on;
            if is_in(NO_PART, word) || is_the_thing && is_in(AROUND_IT, word) {
                return false;
            }
            if leads_on && self.slides_at(to + 1).is_some_and(|it| is_it(to, &it)) {
                return true;
            }
        }
        false
    }

    /// "Put the recording on slide 2", "add my recording to the presentation". Not "make a recording of the slides".
    fn puts_a_recording(&self, verb: usize, next: usize) -> bool {
        const PUTS: &str = "paste, place";
        let is_put = [ADDS, PUTS]
            .iter()
            .any(|all| self.verb_of(verb, all).is_some());
        let what = next + usize::from(is_in(OLD, self.text(next)) || is_in(ONE, self.text(next)));
        is_put
            && self.text(what) == "recording"
            && is_in("on onto in into to", self.after(what))
            && self.breath(verb, next).any(|at| at == what + 1)
            && self.slides_at(what + 2).is_some()
    }

    /// "Paste the text from slide 3 into the mail" only takes something out of the slides. `from` is the place of the "from".
    fn goes_elsewhere(&self, verb: usize, from: usize, slides: &Slides) -> bool {
        const PLACES: &str = "spreadsheet sheet table mail email message document doc note notes file folder chat calendar app list \
                              page site website form letter report clipboard";
        const SIDES: &str = "left right top bottom middle center centre end beginning start front back other next last first same";
        // "Change the title of slide 2 to the name of the file"
        if self.verb_of(verb, CHANGES).is_some() {
            return false;
        }
        let Some(to) = self
            .breath(slides.end, slides.end)
            .find(|&at| is_in("to into onto in on", self.text(at)))
        else {
            return false;
        };
        let mut what = to + 1;
        while is_in(OLD, self.text(what)) || is_in(ONE, self.text(what)) {
            what += 1;
        }
        let is_led = what > to + 1;
        let place = self.text(what);
        let is_place = match self.text(from) {
            "from" if is_in("to into onto", self.text(to)) => is_led && !is_in(SIDES, place),
            _ => false,
        };
        self.slides_at(to + 1).is_none() && (is_place || is_in(PLACES, place))
    }

    /// "Add Kim to the presentation" lets somebody see it, and "add Tamil Nadu to slide 3" writes something. The names stand between
    /// `next` and the first "to", and the slides behind the word at `to`.
    fn is_about_somebody(&self, next: usize, to: usize, slides: &Slides) -> bool {
        let is_name = |at: usize| self.words[at].is_name && !self.words[at].owns;
        let first = (next..=to).find(|&at| is_in("to from", self.text(at)));
        !slides.is_one
            && first
                .is_some_and(|first| (next..first).all(|at| is_name(at) || self.text(at) == "and"))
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
        // "I want to have a presentation tomorrow" can be the talk itself.
        let has_one_about = has
            && (self.slides_at(at + 3))
                .is_some_and(|it| is_in("about on with of", self.after(it.end)));
        let (wishes, next) = match self.text(at) {
            "want" | "need" if has_one_about => (is_ours, at + 3),
            "want" | "need" | "wanna" => (is_ours, at + 1),
            "like" | "love" if has => (would, at + 3),
            "like" | "love" => (would, at + 1),
            "give" | "get" if is_in("me us", self.after(at)) => {
                (self.is_wanted(at, 1) == Some(Wish::Wanted), at + 2)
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

    /// "I have to give a presentation tomorrow". It orders nothing, but "make it" may follow.
    fn has_to_give_one(&self, at: usize) -> bool {
        is_in("give have hold present", self.text(at))
            && self.slides_at(at + 1).is_some_and(|slides| slides.is_new)
    }

    /// "Water pollution ppt" and nothing else. With a verb in front or a word for an old one, it could be one that is there.
    fn has_a_topic(&self, begin: usize, end: usize) -> bool {
        const DOES: &str = "start play show present go stop end close open pause resume continue share export mute call ask tell give \
                            take bring buy pay install use try hide see watch who what whats which where when why how";
        const THERE: &str = "latest newest oldest old final finished last recent yesterday yesterdays today todays tomorrow \
                             tomorrows next whole full only just more less fewer";
        let mut before = begin..end;
        let is_all = begin == 0 && self.words.len() <= end + 2;
        is_all
            && self
                .slides_at(begin)
                .is_some_and(|it| it.kind == Kind::Certain)
            && !before.any(|at| {
                let verbs = [MAKES, ADDS, CHANGES, SORTS];
                self.words[at].owns
                    || self.is_count(at)
                    || verbs.iter().any(|verbs| self.verb_of(at, verbs).is_some())
                    || [HANDLES, FORBIDS, DOES, THERE]
                        .iter()
                        .any(|it| is_in(it, self.text(at)))
            })
    }

    /// "Presentation about water pollution", "ten slides on rivers", and nothing that says more about it
    fn names_only_slides(&self, at: usize) -> bool {
        const SAYS_MORE: &str = "is are was were has have had starts begins ends needs takes";
        let start = self.start(at, Gap::Stop);
        let begins = (start..at).all(|it| is_in(BEFORE_AN_ORDER, self.text(it)));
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
            "" | "please" => self.has_a_topic(at, slides.end),
            _ => false,
        };
        is_about && !(at..self.end(at, Gap::Stop)).any(|it| is_in(SAYS_MORE, self.text(it)))
    }
}
