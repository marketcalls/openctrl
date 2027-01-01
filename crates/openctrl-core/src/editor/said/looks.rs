//! How a mark is to look: "red", "a little thicker", "with a dot at the start", "without a shadow".

mod ends;
mod shadow;

use super::amount::{Measure, count, measured, number, steps, times};
use super::color::color;
use super::phrase::Phrase;
use super::reading::{Joint, joint};
use super::which::which;
use super::words::Mark;
use crate::editor::{
    Align, Amount, Behind, BubbleForm, Count, Cover, Dashes, Form, Order, Setting, Symbol, Tool,
    Which,
};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Look {
    Is(Setting),
    /// All of the mark becomes bigger or smaller. With `Amount::To` in percent of what it is.
    Big(Amount),
}

/// What is known while the looks are read.
#[derive(Clone, Debug, Default)]
pub(super) struct About {
    /// Nothing if "it" can be a mark of any kind.
    pub tool: Option<Tool>,
    /// "The color of the arrow" says whose color it is.
    pub owner: Option<Which>,
    /// "A dashed line" is a line that is dashed, so the word "line" belongs to nobody here.
    pub before_noun: bool,
}

impl About {
    pub fn tool(tool: Tool) -> About {
        About {
            tool: Some(tool),
            ..About::default()
        }
    }

    fn may_be(&self, tool: Tool) -> bool {
        self.tool.is_none_or(|it| it == tool)
    }

    fn is(&self, tool: Tool) -> bool {
        self.tool == Some(tool)
    }

    /// "Of the arrow", behind the name of something that it has.
    fn owned(&mut self, p: &mut Phrase) {
        let owner = p.read(|p| p.eat("of|on|for").then(|| which(p)).flatten());
        if owner.is_some() {
            self.owner = owner;
        }
    }
}

const WIDTH: Measure = Measure {
    noun: "width|line width|thickness|line thickness",
    more: "thicker|wider|broader|fatter",
    much: "thick|wide|broad|fat|heavy",
    less: "thinner|narrower|finer",
    little: "thin|narrow|fine",
};
const SIZE: Measure = Measure {
    noun: "size|font size|letter size|text size|size of the letters|size of the text",
    more: "bigger|larger|greater",
    much: "big|large|huge|giant|high|tall",
    less: "smaller|tinier",
    little: "small|tiny",
};
const SEE_THROUGH: Measure = Measure {
    noun: "see through|transparency|transparent|seethrough",
    more: "",
    much: "see through|transparent|seethrough",
    less: "",
    little: "",
};
const LINE_SPACE: Measure = Measure {
    noun: "line space|line spacing|space between the lines|line height|space between lines",
    more: "",
    much: "",
    less: "",
    little: "",
};
const STRENGTH: Measure = Measure {
    noun: "strength|how strong|strength of the blur|blur strength",
    more: "stronger|coarser",
    much: "strong|strongly|heavily|coarse|coarsely",
    less: "weaker|finer",
    little: "weak|weakly|lightly|fine",
};
const ALIKE: Measure = Measure {
    noun: "how alike|alike|similarity|how similar|similar",
    more: "",
    much: "alike|similar",
    less: "",
    little: "",
};
const SOFT_EDGE: Measure = Measure {
    noun: "soft edge|edge softness",
    more: "softer edge|softer edges",
    much: "soft edge|soft edges|soft",
    less: "harder edge|harder edges",
    little: "hard edge|hard edges|sharp edge",
};

pub(super) const FORMS: &[(&str, Form)] = &[
    ("box|rectangle|square|frame", Form::Box),
    ("circle|ring|oval|ellipse", Form::Circle),
    (
        "rounded box|round box|rounded rectangle|rounded square|box with round corners|box with rounded corners",
        Form::RoundedBox,
    ),
    ("triangle", Form::Triangle),
    ("star", Form::Star),
    ("hexagon", Form::Hexagon),
    ("diamond|rhombus", Form::Diamond),
    // "Drop" alone is for a drop shadow.
    (
        "teardrop|tear drop|water drop|drop shape|drop form",
        Form::Drop,
    ),
];

pub(super) const BUBBLES: &[(&str, BubbleForm)] = &[
    ("rounded|round", BubbleForm::Rounded),
    ("box|square", BubbleForm::Box),
    ("oval", BubbleForm::Oval),
    ("thought|thinking|think", BubbleForm::Thought),
    ("cloud", BubbleForm::Cloud),
    ("shout|shouting", BubbleForm::Shout),
    ("whisper|whispering", BubbleForm::Whisper),
    ("callout|call out", BubbleForm::Callout),
    ("underline", BubbleForm::Underline),
    ("banner", BubbleForm::Banner),
    ("arrow box|arrow shaped", BubbleForm::ArrowBox),
    ("note|sticky note", BubbleForm::Note),
];

pub(super) const SYMBOLS: &[(&str, Symbol)] = &[
    ("check|checkmark|check mark|tick|tick mark", Symbol::Check),
    ("cross|x|x mark", Symbol::Cross),
    ("question mark", Symbol::Question),
    ("exclamation mark|exclamation point", Symbol::Exclamation),
    ("star", Symbol::Star),
    ("heart", Symbol::Heart),
    ("plus", Symbol::Plus),
    ("minus", Symbol::Minus),
    ("pointer|cursor|mouse pointer", Symbol::Pointer),
    ("hand", Symbol::Hand),
    ("pin", Symbol::Pin),
    ("flag", Symbol::Flag),
    ("lamp|light bulb|bulb|lightbulb", Symbol::Lamp),
    ("lock|padlock", Symbol::Lock),
    ("warning|warning triangle", Symbol::Warning),
    ("info|info sign|information sign", Symbol::Info),
    ("thumbs up|thumb up", Symbol::ThumbUp),
    ("thumbs down|thumb down", Symbol::ThumbDown),
    ("smile|smiley|smiley face|smiling face", Symbol::Smile),
    ("fire|flame", Symbol::Fire),
    ("clock", Symbol::Clock),
    ("eye", Symbol::Eye),
    ("person|man|woman|user", Symbol::Person),
    ("key", Symbol::Key),
];

type Reader = fn(&mut Phrase, &mut About) -> Option<Vec<Setting>>;

/// One of them, which can set several things: "a thick red edge".
pub(super) fn look(p: &mut Phrase, about: &mut About) -> Option<Vec<Look>> {
    const READERS: [Reader; 9] = [
        shadow::shadow,
        ends::edge,
        ends::inside,
        ends::tips,
        letters,
        steps_of_a_row,
        hiding,
        line,
        for_choosing,
    ];
    let one = |setting| vec![Look::Is(setting)];
    let mut known = about.clone();
    let found = READERS
        .iter()
        .find_map(|read| {
            // What the one before has noted is worth nothing if it did not understand the rest.
            known = about.clone();
            p.read(|p| read(p, &mut known))
        })
        .map(|all| all.into_iter().map(Look::Is).collect());
    let found = found.or_else(|| {
        known = about.clone();
        p.read(|p| magnified(p, about))
            .map(one)
            .or_else(|| p.read(|p| size(p, &mut known)).map(|it| vec![it]))
            .or_else(|| p.read(|p| kind(p, about)).map(one))
            .or_else(|| {
                let found = p.read(|p| colored(p, &mut known))?;
                Some(found.into_iter().map(Look::Is).collect())
            })
    })?;
    *about = known;
    Some(found)
}

/// All looks up to the end of the order, with "and", commas and small words between them.
pub(super) fn all(mut p: Phrase, about: &mut About) -> Option<Vec<Look>> {
    let mut all = Vec::new();
    while !p.is_over() {
        p.skip_and();
        p.skip("make it|with|in|to|into|as|be|look|but");
        all.extend(look(&mut p, about)?);
    }
    (!all.is_empty()).then_some(all)
}

/// The orders that give these marks these looks.
pub(super) fn orders(which: &Which, looks: Vec<Look>) -> Vec<Order> {
    let mut orders = Vec::new();
    for look in looks {
        match (look, orders.last_mut()) {
            (Look::Is(setting), Some(Order::Set { settings, .. })) => settings.push(setting),
            (Look::Is(setting), _) => orders.push(Order::Set {
                which: which.clone(),
                settings: vec![setting],
            }),
            (Look::Big(amount), _) => orders.push(Order::Resize(which.clone(), amount)),
        }
    }
    orders
}

/// Whether the next words compare. Only then can they follow a name or a text without "in" or "with" before them.
pub(super) fn compares(p: Phrase) -> bool {
    times(&mut { p }).is_some()
        || p.begins(
        "a little|a bit|a tiny bit|slightly|much|a lot|very|twice|double|half|bigger|larger|smaller|thicker|thinner|wider|\
         narrower|lighter|darker|stronger|brighter|dashed|dotted|curved|filled|without|strongly|heavily|weakly|lightly|coarser|\
         more|less|weaker",
    )
}

fn line(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    if !about.before_noun {
        p.skip("the line|its line|the stroke");
    }
    if p.eat("opacity|the opacity") {
        p.skip("to|of|at|is");
        let found = number(p).filter(|it| (0.0..=100.0).contains(it))?;
        p.skip("percent|per cent");
        return Some(vec![Setting::SeeThrough(Amount::To(100.0 - found))]);
    }
    let words = [
        ("dashed|dashes|broken line", Dashes::Dashes),
        ("dotted|dots", Dashes::Dots),
        ("full|solid|continuous", Dashes::Full),
    ];
    let phrases = [
        ("a dashed line|dashed line|a dashed one", Dashes::Dashes),
        ("a dotted line|dotted line|a dotted one", Dashes::Dots),
        (
            "a full line|a solid line|full line|solid line",
            Dashes::Full,
        ),
    ];
    let phrase = match about.before_noun {
        true => None,
        false => p.one_of(&phrases),
    };
    if let Some(dashes) = phrase.or_else(|| p.one_of(&words)) {
        return Some(vec![Setting::Line(dashes)]);
    }
    let known = [
        ("curved|bent|curvy|a curve", Setting::Curved(true)),
        (
            "straight|not curved|no curve|without a curve",
            Setting::Curved(false),
        ),
        (
            "smooth|smoothed|smoother|a smooth line",
            Setting::Smooth(true),
        ),
        ("not smooth|not smoothed|rough", Setting::Smooth(false)),
        ("a square tip|square tip", Setting::SquareTip(true)),
        ("a round tip|round tip", Setting::SquareTip(false)),
        (
            "follow the text|following the text|follow the line of text|following the line of text|along the text|\
             follow the lines",
            Setting::FollowsText(true),
        ),
        (
            "not follow the text|not following the text|dont follow the text|without following the text",
            Setting::FollowsText(false),
        ),
        (
            "opaque|not see through|not transparent|no transparency|fully visible",
            Setting::SeeThrough(Amount::To(0.0)),
        ),
    ];
    if let Some(found) = p.one_of(&known) {
        return Some(vec![found]);
    }
    p.skip("the");
    if p.begins("width of|thickness of|transparency of") {
        p.at += 1;
        let noun = p.from(p.at - 1);
        about.owned(p);
        p.skip("to|at");
        let amount = Amount::To(number(p)?);
        p.skip("points|point|pixels|pixel|percent");
        return Some(vec![match noun.begins("transparency") {
            true => Setting::SeeThrough(amount),
            false => Setting::Width(amount),
        }]);
    }
    let width = measured(p, &WIDTH).map(Setting::Width);
    let found = width.or_else(|| measured(p, &SEE_THROUGH).map(Setting::SeeThrough))?;
    Some(vec![found])
}

fn letters(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    let known = [
        ("bold|bold letters|bold print", Setting::Bold(true)),
        ("not bold|no bold|without bold", Setting::Bold(false)),
        ("italic|italics|italic letters", Setting::Italic(true)),
        (
            "not italic|no italics|without italics",
            Setting::Italic(false),
        ),
        ("underlined|an underline", Setting::Underlined(true)),
        (
            "not underlined|without an underline|no underline|without underline",
            Setting::Underlined(false),
        ),
        (
            "left aligned|aligned left|aligned to the left|align left|align to the left|flush left",
            Setting::Align(Align::Left),
        ),
        (
            "right aligned|aligned right|aligned to the right|align right|align to the right|flush right",
            Setting::Align(Align::Right),
        ),
        (
            "centered|centred|center aligned|aligned to the center|align center",
            Setting::Align(Align::Center),
        ),
        (
            "growing with the words|grow with the words|grows with the words|as big as the words",
            Setting::GrowsWithWords(true),
        ),
        (
            "not grow|not growing|not grow with the words|always the same size|a fixed size",
            Setting::GrowsWithWords(false),
        ),
    ];
    if let Some(found) = p.one_of(&known) {
        return Some(vec![found]);
    }
    if let Some(font) = p.read(|p| {
        p.skip("the");
        if !p.eat("font|typeface") || p.begins("size") {
            return None;
        }
        about.owned(p);
        p.skip("to|called|named|is");
        let begin = *p;
        while !p.is_over() {
            p.next();
            if joint(*p) != Joint::Nothing {
                break;
            }
        }
        let name = begin.until(p.at).said();
        (1..=40).contains(&name.len()).then(|| name.to_string())
    }) {
        return Some(vec![Setting::Font(font)]);
    }
    p.skip("the|a");
    if let Some(found) = measured(p, &LINE_SPACE) {
        return Some(vec![Setting::LineSpace(found)]);
    }
    None
}

/// The numbers of a row of steps.
fn steps_of_a_row(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    if !about.may_be(Tool::Steps) {
        return None;
    }
    if let Some(color) = p.read(|p| {
        p.skip("the|a|an");
        let found = color(p);
        let is_number = (p.eat("number|numbers|digits|digit")
            || about.is(Tool::Steps) && p.eat("letter|letters"))
            && count(p).is_none();
        if let Some(found) = found.filter(|_| is_number && about.is(Tool::Steps)) {
            return Some(found);
        }
        p.eat("to|in|is");
        color(p).filter(|_| is_number && found.is_none())
    }) {
        return Some(vec![Setting::NumberColor(color)]);
    }
    let begin = *p;
    if p.eat("a b c") {
        let is_large = begin.until(p.at).said().starts_with('A');
        let count = if is_large {
            Count::Capitals
        } else {
            Count::Letters
        };
        return Some(vec![Setting::Count(count)]);
    }
    let known = [
        ("1 2 3|one two three|numbers", Count::Numbers),
        (
            "capital letters|capitals|big letters|large letters",
            Count::Capitals,
        ),
        ("letters|small letters", Count::Letters),
    ];
    if let Some(found) = p.one_of(&known).filter(|_| about.is(Tool::Steps)) {
        return Some(vec![Setting::Count(found)]);
    }
    *p = begin;
    p.skip("the numbers|the steps|the next step|the next number");
    let begins = p.eat(
        "starting at|starting with|starting from|start at|start with|start from|beginning with|beginning at|begin with|\
         begin at|the next one is|next one is|next is|go on with|going on with|continue with|continuing with|go on at|is",
    );
    begins
        .then(|| count(p))
        .flatten()
        .map(|it| vec![Setting::Number(it)])
}

/// How something is hidden or made simple.
fn hiding(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    if about.may_be(Tool::Hide) {
        let known = [
            (
                "blurred|blurry|a blur|blur|blurring|blurred out",
                Cover::Blur,
            ),
            (
                "squares|coarse squares|pixelated|a mosaic|mosaic|big pixels|blocks",
                Cover::Squares,
            ),
            (
                "blacked out|black bars|a black bar|a black box|solid black",
                Cover::BlackOut,
            ),
        ];
        if let Some(cover) = p.one_of(&known) {
            return Some(vec![Setting::Cover(cover)]);
        }
        if about.is(Tool::Hide) && p.eat("black") {
            return Some(vec![Setting::Cover(Cover::BlackOut)]);
        }
        p.skip("the|a");
        let is_certain = about.is(Tool::Hide) || p.begins("strength|blur strength");
        if let Some(found) = is_certain.then(|| measured(p, &STRENGTH)).flatten() {
            return Some(vec![Setting::Strength(found)]);
        }
    }
    if !about.may_be(Tool::Simplify) {
        return None;
    }
    let known = [
        (
            "the colors from the picture|colors from the picture|the colors of the picture|colors of the picture|\
             its own colors|the colours from the picture|colours from the picture|the colours of the picture|\
             colours of the picture",
            Setting::ColorsFromPicture(true),
        ),
        (
            "one color|one colour|a single color|a single colour|only one color|only one colour",
            Setting::ColorsFromPicture(false),
        ),
        (
            "only words|words only|only the words|no pictures|without pictures|without the pictures",
            Setting::PicturesToo(false),
        ),
        (
            "pictures too|the pictures too|boxes for pictures|boxes for the pictures|pictures as well|the pictures as well",
            Setting::PicturesToo(true),
        ),
    ];
    p.one_of(&known).map(|found| vec![found])
}

/// What belongs to choosing by color, to filling and to the eraser.
fn for_choosing(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    let known = [
        (
            "everywhere|in the whole picture|the whole picture|in all of the picture",
            Setting::Everywhere(true),
        ),
        (
            "only here|only there|only this one|only what hangs together|here only|just here",
            Setting::Everywhere(false),
        ),
        (
            "empty behind it|leave it empty|nothing behind it|nothing behind|leave a hole|leaving a hole",
            Setting::Behind(Behind::Empty),
        ),
        (
            "filled in behind it|fill the gap|fill the hole|fill it in|filled in behind|filling the gap",
            Setting::Behind(Behind::FilledIn),
        ),
        (
            "exactly this color|only exactly this color|exactly the same color|only exactly the same",
            Setting::Alike(Amount::To(0.0)),
        ),
    ];
    if let Some(found) = p.one_of(&known) {
        return Some(vec![found]);
    }
    p.skip("the|a");
    if let Some(found) = measured(p, &ALIKE) {
        return Some(vec![Setting::Alike(found)]);
    }
    if about.may_be(Tool::Eraser)
        && let Some(found) = measured(p, &SOFT_EDGE)
    {
        return Some(vec![Setting::SoftEdge(found)]);
    }
    None
}

/// How many times as big a magnifier shows it.
fn magnified(p: &mut Phrase, about: &About) -> Option<Setting> {
    if about.is(Tool::Magnify) {
        if let Some(found) = times(p) {
            p.skip("as big|bigger|larger|as large|the size|its size|magnified|enlarged|as much");
            return Some(Setting::Bigger(Amount::To(found)));
        }
        if let Some(found) = p.read(|p| {
            if !p.eat("bigger by|by|larger by") {
                return None;
            }
            times(p).or_else(|| number(p))
        }) {
            return Some(Setting::Bigger(Amount::To(found)));
        }
        let many = steps(p).unwrap_or(1.0);
        let way = p.one_of(&[("bigger|larger|more", 1.0), ("smaller|less", -1.0)])?;
        return Some(Setting::Bigger(Amount::Steps(many * way)));
    }
    let is_said = p.eat("magnified|magnified by|enlarged|enlarged by|magnify by|bigger by");
    let found = is_said.then(|| times(p)).flatten()?;
    Some(Setting::Bigger(Amount::To(found)))
}

/// A text has letters of some size. An arrow as a whole becomes bigger.
fn size(p: &mut Phrase, about: &mut About) -> Option<Look> {
    p.skip("a|the");
    let has_size = [Tool::Text, Tool::Symbol, Tool::Steps, Tool::Bubble];
    let has_size = about.tool.is_some_and(|tool| has_size.contains(&tool));
    if let Some(percent) = p.read(part_of_its_size) {
        return Some(Look::Big(Amount::To(percent)));
    }
    if let Some(found) = p.read(|p| {
        p.eat("size|font size|letter size").then_some(())?;
        about.owned(p);
        about.owner.as_ref()?;
        p.skip("to|at");
        number(p)
    }) {
        return Some(Look::Is(Setting::Size(Amount::To(found))));
    }
    // "A little arrow" is small, and "a little thicker arrow" is not.
    if about.before_noun && p.eat("little") {
        return p.is_empty().then_some(Look::Big(Amount::Steps(-1.0)));
    }
    let before = p.eat("letters|writing|print");
    let found = measured(p, &SIZE)?;
    let of_letters = before || p.eat("letters|print|writing|font|text");
    Some(match found {
        Amount::To(_) => Look::Is(Setting::Size(found)),
        Amount::Steps(_) if has_size || of_letters => Look::Is(Setting::Size(found)),
        Amount::Steps(_) => Look::Big(found),
    })
}

/// "Twice as big", "half the size", "10 percent smaller", in percent of what it is now.
pub(super) fn part_of_its_size(p: &mut Phrase) -> Option<f32> {
    if let Some(found) = p.read(|p| {
        let found = times(p)?;
        p.eat("as big|as large|the size|its size|as high|as small|of the size|of its size|size|as wide|bigger|larger")
            .then_some(found * 100.0)
    }) {
        return Some(found);
    }
    let way = p.one_of(&[("bigger by|larger by", 1.0), ("smaller by", -1.0)]);
    p.skip("by");
    let percent = super::amount::percent(p)?;
    if let Some(way) = way {
        return Some(100.0 + way * percent).filter(|found| *found > 0.0);
    }
    p.skip("of its size|of the size");
    let found = match () {
        () if p.eat("bigger|larger|more") => 100.0 + percent,
        () if p.eat("smaller|less") => 100.0 - percent,
        () if p.eat("as big|as large") => percent,
        () => return None,
    };
    (found > 0.0).then_some(found)
}

/// "A circle" for a shape, "a heart" for a symbol, "a cloud" for a bubble.
fn kind(p: &mut Phrase, about: &About) -> Option<Setting> {
    p.skip("a|an");
    p.skip("form of a|shape of a|form|shape");
    if about.is(Tool::Bubble) {
        let found = p.one_of(BUBBLES)?;
        p.skip("bubble|form|shape|balloon");
        return Some(Setting::Bubble(found));
    }
    if about.is(Tool::Symbol) {
        let found = p.one_of(SYMBOLS)?;
        p.skip("symbol|sign|icon|mark");
        return Some(Setting::Symbol(found));
    }
    let has_form = [Tool::Shape, Tool::Steps, Tool::Magnify, Tool::Area];
    let knows_form = about.tool.is_some_and(|tool| has_form.contains(&tool));
    if knows_form {
        let round = [("round", Form::Circle), ("hexagons", Form::Hexagon)];
        let found = p.one_of(FORMS).or_else(|| p.one_of(&round))?;
        return Some(Setting::Form(found));
    }
    if about.tool.is_some() {
        return None;
    }
    // Nobody has said what "it" is, so only what a single tool has is certain.
    if let Some(found) = p.read(|p| {
        let found = p.one_of(BUBBLES)?;
        let is_named = p.eat("bubble|balloon");
        let is_certain = [
            BubbleForm::Cloud,
            BubbleForm::Thought,
            BubbleForm::Whisper,
            BubbleForm::Shout,
            BubbleForm::Callout,
            BubbleForm::Banner,
            BubbleForm::Note,
        ];
        (is_named || is_certain.contains(&found)).then_some(found)
    }) {
        return Some(Setting::Bubble(found));
    }
    if let Some(found) = p.one_of(FORMS).filter(|found| *found != Form::Star) {
        return Some(Setting::Form(found));
    }
    let found = p.one_of(SYMBOLS).filter(|found| *found != Symbol::Star)?;
    p.skip("symbol|sign|icon");
    Some(Setting::Symbol(found))
}

/// "Red", "a little darker", "a darker red". There the color comes first, because it would undo the other one.
fn colored(p: &mut Phrase, about: &mut About) -> Option<Vec<Setting>> {
    let many = p.read(|p| {
        let many = steps(p).unwrap_or(1.0);
        let known = [
            ("lighter|brighter|paler", Setting::Lighter(many)),
            ("darker|stronger|more intense", Setting::Stronger(many)),
        ];
        p.one_of(&known)
    });
    if let Some(many) = many {
        let found = color(p).map(Setting::Color);
        return Some(found.into_iter().chain([many]).collect());
    }
    let named = p.read(|p| {
        p.skip("the");
        let of_words = p.eat("letter color|text color|letters|writing");
        (of_words || p.eat("color|colour|line color")).then_some(of_words)
    });
    if named.is_some() {
        about.owned(p);
        p.skip("to|into|is|be");
    }
    p.skip("a|an");
    let found = color(p)?;
    // "Red letters" are red. "Red arrow" is for the one who knows about arrows.
    let may_follow = !about.before_noun && p.mark_before() == Mark::Nothing;
    let of_words = may_follow && p.eat("letters|writing|print") || named == Some(true);
    if of_words && about.is(Tool::Bubble) {
        return Some(vec![Setting::NumberColor(found)]); // the bubble itself has another color
    }
    Some(vec![Setting::Color(found)])
}
