//! Names of what is put: "a red arrow", "a speech bubble", "a green check". The verb before it says nothing more than that.

use super::{BLACK, State, orders, tail};
use crate::editor::said::amount::count;
use crate::editor::said::looks::{About, BUBBLES, FORMS, SYMBOLS, look};
use crate::editor::said::open::name;
use crate::editor::said::phrase::Phrase;
use crate::editor::said::place::Wanted;
use crate::editor::{At, BubbleForm, Cover, Form, Order, Setting, Symbol, Tool};

const VERBS: &str = "put|draw|add|make|set|place|insert|stick|create|paint|give me|put me|draw me|make me|i want|i need|\
    i would like|id like|i would like to have|id like to have|we need|there should be|lets have|show|put in|put on";
/// "Put a big red dashed arrow". More is no description any more.
const MOST_LOOKS: usize = 8;

/// What a noun stands for.
struct Noun {
    tool: Tool,
    /// What makes it this one and no other of the same tool.
    first: Vec<Setting>,
    /// "Arrows on From and To" are one on each of them.
    several: bool,
}

pub(super) fn read(mut p: Phrase) -> Option<Vec<Order>> {
    let begin = p;
    let has_verb = p.eat(VERBS);
    let is_drawn = begin.begins("draw|paint");
    let is_the = p.eat("the");
    let found = put(p, is_drawn, Wanted::SEVERAL)?;
    let Order::Put { settings, at, .. } = found.first()? else {
        return None;
    };
    // "The arrow on Save" is one that is there already.
    if is_the && p.now.has_marks {
        return None;
    }
    // "Show numbers" puts some on everything that can be pressed, and that is for somebody else.
    if begin.begins("show") && *at == At::Free {
        return None;
    }
    // "Arrow" alone takes the tool, and "a red arrow" may be the answer to something else.
    let says_enough = has_verb || *at != At::Free || settings.iter().any(is_words);
    says_enough.then_some(found)
}

fn is_words(setting: &Setting) -> bool {
    matches!(setting, Setting::Words(_))
}

/// "A red arrow", where somebody else has said already what it is for.
pub(super) fn without_place(p: Phrase) -> Option<Vec<Order>> {
    let found = put(p, false, Wanted::SEVERAL)?;
    let is_free = |order: &Order| matches!(order, Order::Put { at: At::Free, .. });
    found.first().is_some_and(is_free).then_some(found)
}

fn put(mut p: Phrase, is_drawn: bool, wanted: Wanted) -> Option<Vec<Order>> {
    p.skip("a|an|one|one more|some|another|my|my own|two|three|four|five|a couple of|a few");
    // The looks can only be read by somebody who knows the tool, and that comes behind them.
    (0..=MOST_LOOKS.min(p.rest().len())).find_map(|before| {
        let mut behind = p.from(p.at + before);
        let noun = behind.read(|p| noun(p, is_drawn))?;
        let mut about = About {
            before_noun: true,
            ..About::tool(noun.tool)
        };
        let mut looks = Vec::new();
        let mut describing = p.until(p.at + before);
        while !describing.is_empty() {
            describing.skip_and();
            describing.skip("very");
            looks.extend(look(&mut describing, &mut about)?);
        }
        let wanted = Wanted {
            // One box around three things can be right, and so can three boxes.
            several: wanted.several && (noun.several || is_for_each(noun.tool, behind)),
            marks: noun.tool != Tool::Hide,
            kinds: noun.tool == Tool::Hide,
        };
        let state = State {
            wanted,
            ..State::new(noun.tool)
        };
        let pieces = tail(behind, state)?;
        let has_words = |piece: &super::Piece| matches!(piece, super::Piece::Words(_));
        // A text without words is no text.
        if noun.tool == Tool::Text && !pieces.iter().any(has_words) {
            return None;
        }
        let mut all = vec![super::Piece::Looks(looks)];
        all.extend(pieces);
        Some(orders(noun.tool, noun.first, None, all))
    })
}

/// "An arrow on the name and the price": with an article before each, they are two things and no "Terms and Conditions".
fn is_for_each(tool: Tool, p: Phrase) -> bool {
    let one_each = [Tool::Arrow, Tool::Symbol, Tool::Marker, Tool::Hide];
    let rest = p.rest();
    let mut ands = rest.windows(2).filter(|two| two[0].plain == "and");
    one_each.contains(&tool)
        && ands.all(|two| ["the", "a", "an", "number"].contains(&&*two[1].plain))
}

fn noun(p: &mut Phrase, is_drawn: bool) -> Option<Noun> {
    let of = |tool, first: Vec<Setting>, several| {
        Some(Noun {
            tool,
            first,
            several,
        })
    };
    let simple = [
        ("arrow", (Tool::Arrow, false)),
        ("arrows", (Tool::Arrow, true)),
        ("line", (Tool::Line, false)),
        ("lines", (Tool::Line, true)),
        ("marker|highlight|highlighter", (Tool::Marker, false)),
        ("highlights|markers", (Tool::Marker, true)),
        ("shape", (Tool::Shape, false)),
        ("text|label|title|heading", (Tool::Text, false)),
        ("step", (Tool::Steps, false)),
        ("steps|numbers|step numbers", (Tool::Steps, true)),
        (
            "magnifier|magnifying glass|lens|loupe",
            (Tool::Magnify, false),
        ),
    ];
    if let Some(found) = p.read(numbered) {
        return of(Tool::Steps, vec![Setting::Number(found)], false);
    }
    if let Some(cover) = p.read(hiding) {
        let first = match cover {
            Cover::BlackOut => BLACK,
            cover => Setting::Cover(cover),
        };
        return of(Tool::Hide, vec![first], false);
    }
    if let Some((form, several)) = p.read(bubble) {
        return of(
            Tool::Bubble,
            form.map(Setting::Bubble).into_iter().collect(),
            several,
        );
    }
    if let Some(symbol) = p.read(own_symbol) {
        return of(Tool::Symbol, vec![Setting::Symbol(symbol)], false);
    }
    // "A number sign" is no row of steps, and "a question mark" is no marker.
    if let Some((form, several)) = p.read(|p| shape(p, is_drawn)) {
        return of(Tool::Shape, vec![Setting::Form(form)], several);
    }
    if let Some((symbol, several)) = p.read(symbol) {
        return of(Tool::Symbol, vec![Setting::Symbol(symbol)], several);
    }
    let (tool, several) = p.one_of(&simple)?;
    of(tool, Vec::new(), several)
}

/// "A 3", "the number 3", "step 3". If there is a mark with this number, it can be meant, too.
fn numbered(p: &mut Phrase) -> Option<u32> {
    let is_step = p.eat("step|step number");
    let is_number = !is_step && p.eat("number");
    let found = count(p)?;
    let marks = u32::try_from(p.sentence.seen.marks).unwrap_or(u32::MAX);
    let is_unit =
        p.begins("points|point|pixels|pixel|percent|degrees|times|steps|arrows|boxes|circles");
    let can_be_a_mark = is_number && found <= marks;
    (!is_unit && !can_be_a_mark && p.begins("on|next to|beside|at|in|to|above|below|under"))
        .then_some(found)
}

fn hiding(p: &mut Phrase) -> Option<Cover> {
    let covers = [
        (
            "black bar|black bars|black box|black boxes",
            Cover::BlackOut,
        ),
        ("blur", Cover::Blur),
        ("squares|coarse squares|mosaic", Cover::Squares),
    ];
    let found = p.one_of(&covers)?;
    // A black box around something hides nothing.
    p.begins("over|on|across|on top of").then_some(found)
}

fn bubble(p: &mut Phrase) -> Option<(Option<BubbleForm>, bool)> {
    let form = p.read(|p| {
        let form = p.one_of(BUBBLES)?;
        p.begins("bubble|bubbles|balloon").then_some(form)
    });
    p.skip("speech");
    if p.eat("bubble|balloon") {
        return Some((form, false));
    }
    if p.eat("bubbles|balloons") {
        return Some((form, true));
    }
    let alone = [
        ("callout|call out", BubbleForm::Callout),
        ("banner", BubbleForm::Banner),
        ("note|sticky note", BubbleForm::Note),
    ];
    p.one_of(&alone).map(|form| (Some(form), false))
}

fn shape(p: &mut Phrase, is_drawn: bool) -> Option<(Form, bool)> {
    let plural = [
        ("boxes|rectangles|squares|frames", Form::Box),
        ("circles|rings", Form::Circle),
        ("triangles", Form::Triangle),
        ("hexagons", Form::Hexagon),
        ("diamonds", Form::Diamond),
    ];
    if let Some(form) = p.one_of(&plural) {
        return Some((form, true));
    }
    let form = p.one_of(FORMS)?;
    // There is a star among the symbols, too.
    let is_shape = form != Form::Star || is_drawn || p.begins("around");
    is_shape.then_some((form, false))
}

fn symbol(p: &mut Phrase) -> Option<(Symbol, bool)> {
    let plural = [
        ("checks|checkmarks|check marks|ticks", Symbol::Check),
        ("crosses", Symbol::Cross),
        ("question marks", Symbol::Question),
        ("exclamation marks|exclamation points", Symbol::Exclamation),
        ("stars", Symbol::Star),
        ("hearts", Symbol::Heart),
        ("flags", Symbol::Flag),
        ("pins", Symbol::Pin),
    ];
    let several = p.one_of(&plural);
    let found = several.clone().or_else(|| p.one_of(SYMBOLS))?;
    p.skip("symbol|sign|icon");
    Some((found, several.is_some()))
}

/// "My logo symbol", "the symbol logo". Only the one who keeps them knows whether there is such a one.
fn own_symbol(p: &mut Phrase) -> Option<Symbol> {
    if p.eat("symbol|icon") {
        p.eat("called|named").then_some(())?;
        let ends = |rest: Phrase| tail(rest, State::new(Tool::Symbol)).is_some();
        return Some(Symbol::Own(name(p, &ends)?.into()));
    }
    let before = p.sentence.words[..p.at].last();
    let is_own = before.is_some_and(|word| ["my", "own"].contains(&&*word.plain));
    let found = is_own.then(|| name(p, &|rest| rest.begins("symbol|icon")))??;
    p.eat("symbol|icon");
    Some(Symbol::Own(found.into()))
}
