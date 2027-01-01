//! Where: "on Save", "next to it", "between the photo and the price", "in the top left corner", "everything below Book".

use super::open::{Ends, name};
use super::phrase::Phrase;
use super::reading::{Joint, joint};
use super::which;
use crate::editor::{At, Side, Spot, Which};

/// What the order in question allows.
#[derive(Clone, Copy)]
pub(super) struct Wanted {
    /// Each of several things gets one. "A box around the name and the price" can mean one box or two.
    pub several: bool,
    /// "The text" can be a mark. Whoever hides or marks it means what stands in the picture.
    pub marks: bool,
    /// "The mail address" is whatever looks like one. An arrow goes to one that is called so.
    pub kinds: bool,
}

impl Wanted {
    pub const ONE: Wanted = Wanted {
        several: false,
        marks: true,
        kinds: false,
    };
    pub const SEVERAL: Wanted = Wanted {
        several: true,
        ..Wanted::ONE
    };
    pub const SEEN: Wanted = Wanted {
        marks: false,
        ..Wanted::SEVERAL
    };
    pub const HIDDEN: Wanted = Wanted {
        kinds: true,
        ..Wanted::SEEN
    };
}

/// The words before a thing, for each side of it. Longer ones come from the same list, so their order does not matter.
const BESIDE: &[(&str, Side)] = &[
    (
        "next to|right next to|beside|besides|close to|near|near to|nearby|by the side of|alongside",
        Side::Right,
    ),
    (
        "to the right of|right of|on the right of|on the right side of|to the right side of|at the right of",
        Side::Right,
    ),
    (
        "to the left of|left of|on the left of|on the left side of|to the left side of|at the left of",
        Side::Left,
    ),
    ("above|just above|over the top of", Side::Above),
    (
        "below|under|underneath|beneath|right below|right under|just below",
        Side::Below,
    ),
];

const SPOTS: &[(&str, Spot)] = &[
    ("top left|upper left|left top|left upper", Spot::TopLeft),
    (
        "top right|upper right|right top|right upper",
        Spot::TopRight,
    ),
    (
        "bottom left|lower left|left bottom|left lower",
        Spot::BottomLeft,
    ),
    (
        "bottom right|lower right|right bottom|right lower",
        Spot::BottomRight,
    ),
    ("top|upper part|very top|top center|top middle", Spot::Top),
    (
        "bottom|lower part|very bottom|bottom center|bottom middle",
        Spot::Bottom,
    ),
    ("left|left hand|very left|far left", Spot::Left),
    ("right|right hand|very right|far right", Spot::Right),
    ("middle|center|centre|very middle", Spot::Middle),
];

const OF_THE_PICTURE: &str = "of the picture|of the image|of the screen|of the screenshot|of it|of everything|in the picture";

/// With a word such as "on" before it.
pub(super) fn at<'a>(p: &mut Phrase<'a>, wanted: Wanted, ends: Ends) -> Option<At> {
    p.read(|p| between(p, ends))
        .or_else(|| p.read(|p| from_to(p, ends)))
        .or_else(|| {
            p.read(|p| {
                let side = p.one_of(BESIDE)?;
                let thing = thing(p, Wanted { several: false, ..wanted }, ends)?;
                Some(At::Beside(Box::new(thing), side))
            })
        })
        .or_else(|| {
            p.read(|p| {
                p.skip("right");
                let is_here = p.eat("here|there|over here|over there|in here|in there");
                (is_here && ends(*p)).then_some(At::Free)
            })
        })
        .or_else(|| {
            p.read(|p| {
                if !p.eat("in|on|at|into|onto|to|towards") {
                    return None;
                }
                let found = spot_or_half(p)?;
                ends(*p).then_some(found)
            })
        })
        .or_else(|| {
            p.read(|p| {
                let known = "on|onto|at|to|in|into|inside|within|over|across|around|round|all around|on top of|towards|for|\
                    pointing to|pointing at|that points to|that points at|that goes to|along";
                p.eat(known).then(|| thing(p, wanted, ends)).flatten()
            })
        })
}

/// The corner or the side of the picture, with everything that people say around it.
pub(super) fn spot(p: &mut Phrase) -> Option<Spot> {
    p.read(|p| {
        p.skip("the");
        // "The corner at the top left".
        if p.eat("corner") {
            p.skip("at the|on the|in the|at|on");
        }
        let spot = p.one_of(SPOTS)?;
        p.skip("corner|side|edge|part|third|hand side|hand corner|border");
        p.skip(OF_THE_PICTURE);
        // Half of it is more, see `half`.
        (!p.begins("half")).then_some(spot)
    })
}

/// The same, or "the top half".
pub(super) fn spot_or_half(p: &mut Phrase) -> Option<At> {
    half(p).or_else(|| spot(p).map(At::Spot))
}

fn half(p: &mut Phrase) -> Option<At> {
    p.read(|p| {
        p.skip("the");
        let side = p.one_of(&[
            ("top|upper", Side::Above),
            ("bottom|lower", Side::Below),
            ("left|left hand", Side::Left),
            ("right|right hand", Side::Right),
        ])?;
        p.eat("half").then_some(())?;
        p.skip(OF_THE_PICTURE);
        Some(At::Half(side))
    })
}

fn between(p: &mut Phrase, ends: Ends) -> Option<At> {
    if !p.eat("between|in between") {
        return None;
    }
    let (one, other) = two(p, "and", ends)?;
    Some(At::Between(Box::new(one), Box::new(other)))
}

fn from_to(p: &mut Phrase, ends: Ends) -> Option<At> {
    if !p.eat("from") {
        return None;
    }
    let (one, other) = two(p, "to|onto|up to|over to|down to|across to", ends)?;
    Some(At::FromTo(Box::new(one), Box::new(other)))
}

/// Two things with such a word between them.
pub(super) fn two(p: &mut Phrase, middle: &str, ends: Ends) -> Option<(At, At)> {
    let one = thing(p, Wanted::ONE, &|rest| rest.begins(middle))?;
    p.eat(middle);
    Some((one, thing(p, Wanted::ONE, ends)?))
}

/// Without such a word: what "hide", "mark" or "crop to" is about.
pub(super) fn thing<'a>(p: &mut Phrase<'a>, wanted: Wanted, ends: Ends) -> Option<At> {
    let fixed = p.read(|p| fixed(p, wanted).filter(|_| ends(*p)));
    fixed
        .or_else(|| p.read(|p| beyond(p, ends)))
        .or_else(|| p.read(|p| several(p, wanted, ends)))
}

/// What needs no name from the picture.
fn fixed(p: &mut Phrase, wanted: Wanted) -> Option<At> {
    if p.read(|p| private(p, wanted.kinds)).is_some() {
        return Some(At::Private);
    }
    if p.eat(
        "everything|the whole picture|the picture|the image|the whole image|the screenshot|the whole screenshot|\
         the whole screen|the entire picture|whole picture|everything in the picture|everything there is|all of it",
    ) {
        return Some(At::Everything);
    }
    if let Some(at) = p.read(it) {
        return Some(at);
    }
    if let Some(found) = p.read(|p| {
        // "Top" alone can be a word in the picture.
        let is_pointed_at = p.begins("the");
        spot_or_half(p).filter(|_| is_pointed_at)
    }) {
        return Some(found);
    }
    let is_number = p.begins("number|numbers|mark number|the mark number");
    if wanted.marks && is_number || wanted.marks && p.now.has_marks && !p.begins_with_quotes() {
        return which::which(p).map(At::Mark);
    }
    None
}

/// "It" is a mark, or else the part that is chosen.
fn it(p: &mut Phrase) -> Option<At> {
    if !p.eat("it|this|that|them|these|those|the chosen part|the selected part|the chosen area|the selected area|the selection|\
        this part|that part|this area|that area") {
        return None;
    }
    match p.now {
        now if now.is_chosen || now.has_marks && !now.has_part => Some(At::Mark(Which::Chosen)),
        now if now.has_part => Some(At::Free),
        // There is nothing that "it" could be.
        _ => None,
    }
}

/// "Everything private", and if wanted the kinds of it that openctrl recognizes wherever they stand. Too much that is hidden can be
/// seen and taken back. Too little is found by somebody else.
fn private(p: &mut Phrase, kinds: bool) -> Option<()> {
    p.skip("everything that is|everything thats|everything which is|everything|anything that is|anything thats|anything|\
        whatever is|what is|whats|all of the|all of my|all the|all my|all|every|any|the|my|both|these|this");
    if p.eat("private|personal|sensitive|confidential|secret") {
        p.skip("data|information|info|details|things|stuff|parts|numbers|words|content|bits");
        return Some(());
    }
    if !kinds {
        return None;
    }
    if p.eat("mail|email|e mail|mails|emails|e mails") {
        p.skip("address|addresses");
        return Some(());
    }
    let is_kind = p.eat(
        "phone|telephone|mobile|mobile phone|cell|cell phone|credit card|debit card|card|bank account|account|contact",
    );
    (is_kind && p.eat("number|numbers|details|data")).then_some(())
}

/// "Everything below Book".
pub(super) fn beyond(p: &mut Phrase, ends: Ends) -> Option<At> {
    if !p.eat(
        "everything that is|everything thats|everything|anything|all that is|all|whatever is|what is|whats|the part|the rest|\
         the area|the space|all the rest|the picture",
    ) {
        return None;
    }
    p.skip("from");
    let side = p.one_of(&[
        ("below|under|underneath|beneath", Side::Below),
        ("above|over", Side::Above),
        (
            "to the left of|left of|on the left of|left from",
            Side::Left,
        ),
        (
            "to the right of|right of|on the right of|right from",
            Side::Right,
        ),
    ])?;
    let thing = thing(p, Wanted::ONE, ends)?;
    Some(At::Beyond(Box::new(thing), side))
}

/// One name, or several: "From, To, Your mail and Book".
fn several(p: &mut Phrase, wanted: Wanted, ends: Ends) -> Option<At> {
    let is_next = |p: Phrase| matches!(joint(p), Joint::Comma | Joint::And);
    let mut all = Vec::new();
    loop {
        let ends_here = |p: Phrase| ends(p) || is_next(p);
        let item = p.read(|p| fixed(p, wanted).filter(|_| ends_here(*p)));
        let item = match item {
            Some(item) => item,
            None => At::Named(name(p, &ends_here)?.into()),
        };
        // The mail addresses and the phone numbers are hidden with one order.
        if item != At::Private || !all.contains(&item) {
            all.push(item);
        }
        if ends(*p) {
            break;
        }
        if !wanted.several || super::reading::reads_on(*p) {
            return None;
        }
        p.skip_and();
        // "Hide the name and send it" is no list of two names.
        let is_private = private(&mut { *p }, wanted.kinds).is_some();
        if !is_private && super::about::begins_with_a_verb(*p) {
            return None;
        }
    }
    match all.pop() {
        Some(only) if all.is_empty() => Some(only),
        Some(last) => {
            all.push(last);
            Some(At::Each(all))
        }
        None => None,
    }
}
