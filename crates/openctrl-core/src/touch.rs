//! What a person does with the mouse and the keyboard, said in words: "click Save", "press enter", "go back", "show numbers".
//! None of it needs an AI. If the words fit nothing on the screen, the AI gets them.

mod asks;
mod edit;
mod front;
mod grid;
mod instead;
mod keys;
mod menus;
mod names;
mod one_of;
mod signs;
mod spelled;
mod text;
mod typed;

pub use edit::Edit;
pub use grid::{Chosen, Grid};
pub use instead::INTO_A_FIELD;
pub use keys::Stroke;
pub use one_of::read_one_of;
pub use text::is_for_the_ai;
pub(crate) use text::is_to_be_written;
pub use typed::{Typed, Waiting, may_go_on, says_no_thanks, says_thanks, sounds_like_an_order};

use crate::action::{Action, Keys};
use crate::answer;
use crate::command::bare;
use crate::dictation::{self, chosen_cell};
use crate::local;
use crate::safety::typing::{is_for_documents, is_for_sheets};
use crate::safety::{Told, is_for_messages};
use crate::screen::{
    Control, Desktop, FILE_MANAGERS, Look, NEEDS_POINTER, Place, Trouble, shortened,
};
use crate::spoken::plain_words;
use crate::task::{Hands, Outcome, System};
pub(crate) use asks::HOW_TO_ANSWER;
use asks::{ASKS, asks_about_it, asks_first, in_dialog};
pub(crate) use front::IF_THIS_WINDOW;
use keys::Wanted;
use std::slice;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub enum Touch {
    /// What it is called, as the person says it.
    Named(String, How),
    /// "Select India", "tick I agree". The words could mean much else, so only a whole name counts.
    Chosen {
        /// All of the words, because a button can be called "Select all".
        said: String,
        name: String,
        /// If something is to be ticked, or not to be.
        tick: Option<bool>,
    },
    /// Their own microphone in a call, and the ids of the apps that use one.
    Microphone(bool, Vec<String>),
    /// One of those that had a number on the screen a moment ago.
    Numbered(Box<Control>, How),
    /// One of those that had a number, taken to another one.
    Move(Box<Control>, Box<Control>),
    /// A point that had a number, where nothing has a name.
    InGrid(Box<Grid>, Chosen),
    /// So many times.
    Keys(Stroke, u8),
    /// Just these letters, into the field with the caret or into the one with this name.
    Type(String, Option<String>),
    /// Changes the text in the field with the caret.
    Edit(Edit),
    ShowNumbers,
    ShowGrid,
    /// What openctrl did last, and no key does that.
    TakeBack,
}

/// What has numbers on the screen, in the order of the numbers, from 1.
#[derive(Clone, Debug, PartialEq)]
pub enum Numbered {
    Controls(Vec<Control>),
    Points(Grid),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Press,
    DoubleClick,
    RightClick,
    /// Selects this one, too.
    Also,
    /// A click with Control held. On a Mac that opens a menu, elsewhere it selects this one, too.
    WithControl,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Touched {
    Over(Outcome),
    /// The person has to say which one.
    Which(Numbered),
    /// Nothing here fits the words.
    Nothing,
    /// The same, but there is more in the window than the list shows.
    NotInPart,
}

/// Up to this number, which is as many as a look holds. More would cover each other, and nobody can read them.
const MOST_NUMBERS: usize = 400;

/// All controls that a person can mean by this name, if they fit equally well. "Save button" is the button with the name "Save".
pub(crate) fn called<'a>(name: &str, controls: &'a [Control]) -> Vec<&'a Control> {
    names::called(name, controls)
}

impl Touch {
    /// The next sentence can belong to the same text.
    pub fn writes(&self) -> bool {
        let is_line = |stroke: &Stroke| stroke.is_a_line();
        matches!(self, Touch::Type(..)) || matches!(self, Touch::Keys(stroke, _) if is_line(stroke))
    }
}

pub fn read(text: &str) -> Option<Touch> {
    if let Some((text, field)) = text::read(text) {
        return Some(Touch::Type(text, field));
    }
    if let Some(edit) = edit::read(text) {
        return Some(Touch::Edit(edit));
    }
    let words = said(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    // As openctrl itself asks for it: "Say show numbers again".
    let shows = keys::without_again(&words).unwrap_or(&words);
    if let ["show", "numbers"] | ["show", "me", "numbers"] | ["numbers"] = shows {
        return Some(Touch::ShowNumbers);
    }
    if let ["show", "grid"]
    | ["show", "me" | "a", "grid"]
    | ["show", "me", "a", "grid"]
    | ["grid"] = shows
    {
        return Some(Touch::ShowGrid);
    }
    if let Some((stroke, times)) = keys::read(&words) {
        return Some(Touch::Keys(stroke, times));
    }
    if let Some((name, tick)) = chosen(&words) {
        return Some(Touch::Chosen {
            said: words.join(" "),
            name,
            tick,
        });
    }
    let (how, name) = one_more(&words).or_else(|| how(&words))?;
    let is_only_pointed_at = matches!(name, ["it" | "this" | "that" | "here" | "there" | "one"]);
    (!name.is_empty() && !is_only_pointed_at).then(|| Touch::Named(name.join(" "), how))
}

/// "That's not what I meant", "the wrong one", "I meant Kim", or that everything shall begin afresh. Not "that's not bad".
pub fn says_it_was_wrong(text: &str) -> bool {
    const NO_NAME: [&str; 12] = [
        "to", "that", "it", "this", "so", "i", "we", "you", "he", "she", "they", "what",
    ];
    let words = plain_words(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let what = match words[..] {
        ["thats", ref what @ ..] | ["that", "is" | "was", ref what @ ..] => what,
        ["i", "meant", what, ..] => return !NO_NAME.contains(&what),
        ["wrong", "one", ..] => return true,
        ["forget", "that" | "it"]
        | ["start", "over" | "afresh" | "fresh"]
        | ["start", "again", "from", "scratch"] => return true,
        _ => return false,
    };
    matches!(what, ["not", "what", "i", ..] | ["the", "wrong", ..])
}

/// "Put it back": what was done last goes back to where it was.
pub fn puts_back(text: &str) -> bool {
    let is_it = |text: &str| {
        let words = said(text);
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        matches!(words[..], ["put" | "take", "it" | "this" | "that", "back"])
    };
    is_it(text) || is_it(&bare(text))
}

/// Whether it is about what was done last. "Undo" alone is the key, whatever came before.
pub fn takes_back(text: &str) -> bool {
    let is_it = |text: &str| {
        let words = said(text);
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        matches!(words[..], ["undo", "it" | "this" | "that"])
    };
    is_it(text) || is_it(&bare(text))
}

fn chosen(words: &[&str]) -> Option<(String, Option<bool>)> {
    let (name, tick) = match words {
        ["select" | "choose" | "pick", name @ ..] => (name, None),
        // "Is it right?"
        ["check", "it" | "this" | "that" | "one"] => return None,
        ["tick" | "check", name @ ..] => (name, Some(true)),
        ["untick" | "uncheck", name @ ..] => (name, Some(false)),
        _ => return None,
    };
    (!name.is_empty()).then(|| (name.join(" "), tick))
}

/// In a call, "mute" means the own microphone, and never the sound of the others. `apps` are the ids of those that use one.
pub fn in_a_call(text: &str, apps: Vec<String>) -> Option<Touch> {
    let words = said(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let (verb, whom) = words.split_first()?;
    let is_own = matches!(
        whom,
        [] | ["it" | "me" | "myself"] | ["my", "mic" | "microphone"]
    );
    let on = match *verb {
        "mute" => false,
        "unmute" => true,
        _ => return None,
    };
    is_own.then_some(Touch::Microphone(on, apps))
}

/// What the person means, by the number that it had: "7", "click 7", "right click on number 7", "drag 7 to 12".
pub fn read_number(text: &str, numbered: &Numbered) -> Option<Touch> {
    let words = said(text);
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    match numbered {
        Numbered::Points(grid) => {
            let chosen = grid.read(&words)?;
            Some(Touch::InGrid(Box::new(grid.clone()), chosen))
        }
        Numbered::Controls(controls) => {
            let one = |words: &[&str]| Some(Box::new(nth(words, controls)?.clone()));
            if let Some((from, to)) = from_to(&words, one) {
                return Some(Touch::Move(from, to));
            }
            let how = one_more(&words).or_else(|| how(&words));
            let (how, rest) = how.unwrap_or((How::Press, &words));
            Some(Touch::Numbered(one(rest)?, how))
        }
    }
}

/// "Fifty" sounds like "fifteen", so nothing gets the 50. What bears such a number could be "Delete".
fn sounds_like_a_teen(number: usize) -> bool {
    number % 10 == 0 && number % 100 >= 30
}

/// The number of the thing at this place in the list.
pub fn number(place: usize) -> usize {
    let mut all = (1..).filter(|it| !sounds_like_a_teen(*it));
    all.nth(place).unwrap_or(usize::MAX)
}

/// The one with this number.
fn nth<'a, T>(words: &[&str], all: &'a [T]) -> Option<&'a T> {
    let mut wanted = usize::try_from(answer::only_number(words)?).ok()?;
    if sounds_like_a_teen(wanted) {
        // There is no such number on the screen, so the person said the other one.
        wanted = wanted / 100 * 100 + 10 + wanted % 100 / 10;
    }
    let mut all = all.iter().enumerate();
    all.find_map(|(place, it)| (number(place) == wanted).then_some(it))
}

/// "Drag 7 to 12".
fn from_to<T>(words: &[&str], one: impl Fn(&[&str]) -> Option<T>) -> Option<(T, T)> {
    let ["drag" | "move", rest @ ..] = words else {
        return None;
    };
    let rest = match rest {
        ["from", rest @ ..] => rest,
        rest => rest,
    };
    let mut ways = (1..rest.len()).filter(|at| matches!(rest[*at], "to" | "onto" | "into" | "on"));
    ways.find_map(|at| Some((one(&rest[..at])?, one(&rest[at + 1..])?)))
}

/// Without the words that say nothing about what is meant.
fn said(text: &str) -> Vec<String> {
    const SAYS_NOTHING: [&str; 6] = ["please", "the", "now", "just", "um", "uh"];
    let mut words = plain_words(text);
    words.retain(|word| !SAYS_NOTHING.contains(&word.as_str()));
    let asks = ["can", "could", "would", "will"];
    if let [ask, you, _, ..] = &words[..]
        && asks.contains(&ask.as_str())
        && you == "you"
    {
        words.drain(..2);
    }
    words
}

fn how<'a>(words: &'a [&'a str]) -> Option<(How, &'a [&'a str])> {
    let (how, name) = match words {
        ["double", "click" | "tap", name @ ..] => (How::DoubleClick, name),
        ["right", "click", name @ ..] => (How::RightClick, name),
        ["click" | "press" | "tap" | "hit" | "push", name @ ..] => (How::Press, name),
        _ => return None,
    };
    let name = match name {
        ["on" | "at", name @ ..] => name,
        name => name,
    };
    Some((how, name))
}

/// "Also click the contract", "also select the contract", "command click the contract".
fn one_more<'a>(words: &'a [&'a str]) -> Option<(How, &'a [&'a str])> {
    let (first, rest) = words.split_first()?;
    if *first == "also"
        && let ["select" | "choose" | "pick", name @ ..] = rest
    {
        return Some((How::Also, name.strip_prefix(&["the"]).unwrap_or(name)));
    }
    let more = match (*first, rest.first()?) {
        ("also", _) | ("command", &"click") => How::Also,
        ("control", &"click") => How::WithControl,
        _ => return None,
    };
    let (how, name) = how(rest)?;
    (how == How::Press).then_some((more, name))
}

impl Touch {
    /// What to write, if the end of it may also be something to do: "I will sign it and send it back". Nothing where there is no
    /// field for it.
    pub fn text_with_an_order(&self, look: &Look) -> Option<&str> {
        let Touch::Type(text, field) = self else {
            return None;
        };
        let fields = look.controls.iter();
        let fields: Vec<_> = fields
            .filter(|it| it.enabled && names::takes_text(it.role))
            .cloned()
            .collect();
        let has_place =
            text::goes_on(text) && into_field(text, field.as_deref(), &fields).is_some();
        has_place.then_some(text)
    }

    /// What takes it back in the app where it was done, if keys can do that.
    pub fn taken_back_by(&self) -> Option<Touch> {
        let wanted = match self {
            Touch::Type(..) | Touch::Edit(_) => Wanted::Undo,
            Touch::Keys(stroke, _) => stroke.taken_back_by()?,
            _ => return None,
        };
        Some(Touch::Keys(Stroke::Wanted(wanted), 1))
    }

    /// By the same rules as everything else. Blocks, so never on the UI thread. `last` is what was typed a moment ago.
    #[expect(
        clippy::too_many_lines,
        reason = "to be split, see docs/plans/code-quality.md"
    )]
    pub fn carry_out(
        &self,
        told: &Told,
        system: Option<System>,
        hands: &mut Hands,
        last: &mut Option<Typed>,
    ) -> Touched {
        let needs_picture = matches!(self, Touch::ShowGrid | Touch::InGrid(..));
        let look = match hands.desktop.look_at_front(needs_picture) {
            Ok(look) => look,
            Err(trouble) => return Touched::Over(local::stuck(trouble)),
        };
        if let Some(why) = self.came_up(&look, told, hands) {
            return Touched::Over(Outcome::Said(why));
        }
        if let Some(chosen) = self.in_open_menu(&look, told, hands) {
            leave(last);
            return chosen;
        }
        let mut look = match local::without_menu(look, told, hands) {
            Ok(look) => look,
            Err(end) => return Touched::Over(end),
        };
        let mut is_chosen = true;
        let (action, done) = match self {
            Touch::ShowGrid => return grid::over(&look, system),
            Touch::TakeBack => return Touched::Nothing,
            Touch::InGrid(grid, chosen) => {
                leave(last);
                return grid.carry_out(*chosen, &look, told, hands);
            }
            Touch::ShowNumbers => {
                let numbered = numbered(&look, hands.desktop);
                return match numbered.is_empty() {
                    true => Touched::Over(Outcome::Said("I see nothing here to press.".into())),
                    false => Touched::Which(Numbered::Controls(numbered)),
                };
            }
            // Whoever has such a button in front of them means that one.
            Touch::Named(name, How::Press)
                if name == "windows"
                    && system == Some(System::Windows)
                    && !look.controls.iter().any(|it| names::is_whole(name, it)) =>
            {
                let start = Touch::Keys(Stroke::Wanted(Wanted::Start), 1);
                return start.carry_out(told, system, hands, last);
            }
            Touch::Keys(stroke, times) => {
                let told = &told.chosen();
                let instead = instead::of_keys(stroke, &look, told, hands);
                let pressed = instead
                    .unwrap_or_else(|| press_keys(stroke, *times, look, told, system, hands));
                match (&pressed, last.as_mut()) {
                    (Touched::Nothing, _) => {}
                    _ if stroke.keeps_the_caret() => {}
                    (Touched::Over(Outcome::Done(_)), Some(last)) if stroke.begins_a_line() => {
                        last.begins_a_line(*times);
                    }
                    _ => leave(last),
                }
                return pressed;
            }
            Touch::Edit(edit) => return edit.carry_out(&look, told, system, hands, last),
            Touch::Type(text, field) => {
                let is_named = field.is_some();
                let fields = look.controls.iter().filter(|it| names::takes_text(it.role));
                let fields: Vec<_> = fields.filter(|it| it.enabled).cloned().collect();
                let Some((field, text)) = into_field(text, field.as_deref(), &fields) else {
                    let is_only_text = field.is_none() && text::perhaps_in_field(text).is_none();
                    if let Some(cell) = chosen_cell(&look).filter(|_| is_only_text) {
                        // The next value belongs into another one.
                        *last = None;
                        let pieces = signs::dictated(text, told);
                        let told = (told, system);
                        let typed = typed::write(&pieces, "", (&look, cell), None, told, hands);
                        return Touched::Over(typed.map_or_else(|end| end, |()| typed_it()));
                    }
                    if is_only_text && dictation::takes_nothing(&look) {
                        return Touched::Over(Outcome::Said(dictation::CELL.into()));
                    }
                    let is_there = |name: &String| !names::called(name, &fields).is_empty();
                    return match field {
                        Some(name) if !is_there(name) => nothing(&look),
                        _ => Touched::Nothing,
                    };
                };
                let is_same = |it: &Typed| it.field(&look).is_some_and(|it| it.id == field.id);
                let before = last.take().filter(is_same);
                let pieces = signs::dictated(&text, told);
                let goes_on = before.as_ref().is_some_and(|it| !it.is_left);
                let is_new = !goes_on && is_named && typed::searches(field);
                let empty = Control {
                    value: Some(String::new()),
                    ..field.clone()
                };
                let field = match is_new {
                    // The last search is still there, and the keys that send this one need the caret in it.
                    true => {
                        let all = Action::Key(field.id, typed::everything());
                        if let Err(end) = local::step(&all, &look, told, hands) {
                            return Touched::Over(end);
                        }
                        (look.before_caret, look.selection) = (None, None);
                        &empty
                    }
                    false => field,
                };
                let place = (&look, field);
                let by = (told, system);
                if let Err(end) = typed::write(&pieces, "", place, before.as_ref(), by, hands) {
                    return Touched::Over(end);
                }
                let pieces = match typed::with_all_digits(pieces, place, told, hands) {
                    Ok(pieces) => pieces,
                    Err(end) => return Touched::Over(end),
                };
                *last = Typed::of(&pieces, &look, field, told, before);
                return Touched::Over(typed_it());
            }
            Touch::Named(name, how) => {
                let how = how.on(system);
                let controls = how.among(&look.controls);
                let controls = in_sight(name, controls, &look, hands.desktop);
                let found = names::to_click(name, &controls);
                let is_called_so = found.iter().any(|it| names::is_whole(name, it));
                if !is_called_so && let Some(opened) = self.open_menu(system, &look, told, hands) {
                    return opened;
                }
                let control = match &found[..] {
                    [] => {
                        let letter = letter(name, &look, told).filter(|_| how == How::Press);
                        let Some(key) = letter else {
                            return nothing(&look);
                        };
                        leave(last);
                        return press_keys(&key, 1, look, &told.chosen(), system, hands);
                    }
                    // The one with this very name may be among those that are missing.
                    [control] if look.cut && !names::is_whole(name, control) => {
                        return Touched::Which(Numbered::Controls(in_order(found)));
                    }
                    [control] => *control,
                    _ => return Touched::Which(Numbered::Controls(in_order(found))),
                };
                if !control.enabled {
                    let why = format!("\u{201c}{}\u{201d} is switched off.", shown(control));
                    return Touched::Over(Outcome::Said(why));
                }
                is_chosen = names::is_whole(name, control);
                (how.action(control), how.done(control))
            }
            Touch::Chosen { said, name, tick } => {
                let Some((control, action)) = names::chosen(said, name, *tick, &look.controls)
                else {
                    return nothing(&look);
                };
                (action, How::Press.done(control))
            }
            Touch::Microphone(on, apps) => {
                let is_in_front = apps.contains(&look.front.id);
                let found = is_in_front.then(|| names::of_microphone(*on, &look.controls));
                let Some((control, action)) = found.flatten() else {
                    let mute = if *on { "unmute" } else { "mute" };
                    return Touched::Over(Outcome::Said(format!(
                        "Do you mean your call or the sound?\nBring the call to the front and say \u{201c}click {mute}\u{201d}, or say \
                         \u{201c}{mute} the sound\u{201d}."
                    )));
                };
                (action, How::Press.done(control))
            }
            Touch::Numbered(before, how) => {
                let Some(control) = same(before, &look.controls) else {
                    return Touched::Over(Outcome::Said(NOT_THERE.into()));
                };
                let how = how.on(system);
                if how.among(slice::from_ref(control)).is_empty() {
                    return Touched::Over(Outcome::Said(NOT_IN_A_LIST.into()));
                }
                (how.action(control), how.done(control))
            }
            Touch::Move(from, to) => {
                let there = |it: &Control| same(it, &look.controls).map(|it| it.id);
                let (Some(from), Some(to)) = (there(from), there(to)) else {
                    return Touched::Over(Outcome::Said(NOT_THERE.into()));
                };
                leave(last);
                let action = Action::Drag { from, to };
                let end = local::step(&action, &look, &told.chosen(), hands);
                return moved(end, &look, hands);
            }
        };
        leave(last);
        let chosen = is_chosen.then(|| told.chosen());
        let pressed = local::step(&action, &look, chosen.as_ref().unwrap_or(told), hands);
        Touched::Over(pressed.map_or_else(|end| end, |_| Outcome::Done(done)))
    }
}

const NOT_THERE: &str = "It is not there any more. Say \u{201c}show numbers\u{201d} again.";
const NOT_IN_A_LIST: &str =
    "This is not in a list. Only things in a list can be selected together.";
const MOVED: &str = "Dragged it there";

/// Nothing with this name.
fn nothing(look: &Look) -> Touched {
    match look.cut {
        true => Touched::NotInPart,
        false => Touched::Nothing,
    }
}

fn typed_it() -> Outcome {
    Outcome::Done("Typed it".into())
}

fn leave(last: &mut Option<Typed>) {
    if let Some(last) = last {
        (last.is_left, last.has_selected) = (true, false);
    }
}

/// The field that is meant, and what belongs into it. Nothing if that is not certain.
fn into_field<'a>(
    text: &str,
    field: Option<&str>,
    fields: &'a [Control],
) -> Option<(&'a Control, String)> {
    let only = |found: Vec<&'a Control>| match found[..] {
        [field] => Some(field),
        _ => None,
    };
    let (field, text) = match (field, text::perhaps_in_field(text)) {
        (Some(name), _) => (only(names::called(name, fields))?, text),
        (None, Some((before, name))) if let Some(field) = names::named(&name, fields).ok()? => {
            (field, before)
        }
        (None, Some((_, name))) if text::is_often_a_field(&name) => return None,
        (None, _) => (only(fields.iter().filter(|it| it.focused).collect())?, text),
    };
    let text = match names::takes_addresses(&field.name) {
        true => text::with_address(text)?,
        false => text.into(),
    };
    Some((field, text))
}

impl How {
    fn action(self, control: &Control) -> Action {
        match self {
            How::Press => Action::Press(control.id),
            How::DoubleClick => Action::DoubleClick(control.id),
            How::RightClick => Action::RightClick(control.id),
            How::Also | How::WithControl => Action::Also(control.id),
        }
    }

    fn on(self, system: Option<System>) -> How {
        match (self, system) {
            (How::WithControl, Some(System::Mac)) => How::RightClick,
            (How::WithControl, _) => How::Also,
            (how, _) => how,
        }
    }

    /// Those that this can be done to.
    fn among(self, controls: &[Control]) -> Vec<Control> {
        let is_one = |it: &&Control| !it.frame && (self != How::Also || it.role.can_be_selected());
        controls.iter().filter(is_one).cloned().collect()
    }

    fn done(self, control: &Control) -> String {
        let does = match self {
            How::Press => "Pressed",
            How::DoubleClick => "Double-clicked",
            How::RightClick => "Right-clicked",
            How::Also | How::WithControl => "Also selected",
        };
        match shown(control) {
            name if name.is_empty() => format!("{does} it"),
            name => format!("{does} {name}"),
        }
    }
}

/// "Press B", where nothing is called so. Players and slide shows are worked with such keys. Nothing if it may mean something else.
fn letter(name: &str, look: &Look, told: &Told) -> Option<Stroke> {
    let words: Vec<_> = name.split(' ').collect();
    let (letter, is_named) = match words[..] {
        [letter, "key"] => (letter, true),
        [letter] | ["letter", letter] => (letter, false),
        _ => return None,
    };
    // Nobody clicks a key.
    let clicks = |words: &String| {
        let words = plain_words(words);
        words.iter().any(|word| word == "click" || word == "tap")
    };
    let is_click = [&told.words, &told.english]
        .into_iter()
        .flatten()
        .any(clicks);
    // Its button may be among those that are missing, whoever writes says "type b", and in a sheet it writes over the chosen cell.
    let writes = is_writing(look) || is_for_sheets(&look.front.id);
    let is_open = look.cut || writes || is_click;
    // In mail and chats one letter archives or deletes, and "b", "d" and "e" sound alike.
    let is_risky = || is_for_messages(&look.front, look.window.as_ref());
    if is_open && !is_named || is_risky() {
        return None;
    }
    Stroke::of_letter(letter)
}

/// A name can be a whole paragraph.
fn shown(control: &Control) -> String {
    const LONGEST: usize = 40;
    shortened(control.name.trim(), LONGEST)
}

fn press_keys(
    stroke: &Stroke,
    times: u8,
    mut look: Look,
    told: &Told,
    system: Option<System>,
    hands: &mut Hands,
) -> Touched {
    let copies = stroke.copies().then(|| hands.desktop.copies()).flatten();
    for time in 0..times {
        if time > 0 {
            // The key before may have moved the focus.
            let now = match hands.desktop.look_at_front(false) {
                Ok(look) => look,
                Err(trouble) => return Touched::Over(local::stuck(trouble)),
            };
            if let Some(why) = front::came_between(&look, &now, stroke) {
                let text = format!("{why}\nI stopped after {time} of {times} times.");
                return Touched::Over(Outcome::Said(text));
            }
            look = now;
        }
        let Some(action) = key(stroke, system, &look) else {
            return Touched::Nothing;
        };
        if let Err(end) = local::step(&action, &look, told, hands) {
            return Touched::Over(end);
        }
    }
    if copies.is_some_and(|before| !has_copied(before, &mut *hands.desktop)) {
        hands.did = false;
        let why = match *stroke == Stroke::Wanted(Wanted::Cut) && is_about_files(&look) {
            true => how_files_move("cut"),
            false => "Nothing was copied.\nSelect something first.".into(),
        };
        return Touched::Over(Outcome::Said(why));
    }
    let asks = match stroke.may_be_asked_about() {
        true => asks_first(&look, hands),
        false => pastes_files(stroke, system, &look) && asks_about_it(&look, hands),
    };
    if asks {
        return Touched::Over(Outcome::Said(ASKS.into()));
    }
    Touched::Over(Outcome::Done(stroke.done(system)))
}

const MAC_FILES: &str = "com.apple.finder";

fn has_files(look: &Look) -> bool {
    FILE_MANAGERS.contains(&look.front.id.as_str())
}

/// Whether the caret is in a text, such as the name of a file.
fn is_writing(look: &Look) -> bool {
    let writes = |it: &Control| it.focused && names::takes_text(it.role);
    look.controls.iter().any(writes)
}

/// Whether the keys go to the files of a Mac, and not into the name of one.
fn is_about_files(look: &Look) -> bool {
    look.front.id == MAC_FILES && !is_writing(look)
}

fn pastes_files(stroke: &Stroke, system: Option<System>, look: &Look) -> bool {
    let pastes = |keys: Keys| keys.main && keys.key == "v";
    has_files(look) && !is_writing(look) && stroke.keys(system).is_some_and(pastes)
}

/// `cannot` is what the file manager of a Mac does not do with them.
fn how_files_move(cannot: &str) -> String {
    format!(
        "Files cannot be {cannot} here.\nSay \u{201c}copy\u{201d}, open the other folder, and say \u{201c}press command option \
         V\u{201d}."
    )
}

/// What came of taking one thing to another.
fn moved(result: Result<Option<String>, Outcome>, look: &Look, hands: &mut Hands) -> Touched {
    Touched::Over(match result {
        Err(Outcome::Stuck(Trouble::Failed(why)))
            if look.front.id == MAC_FILES && why.starts_with(NEEDS_POINTER) =>
        {
            Outcome::Said(how_files_move("dragged"))
        }
        Err(end) => end,
        Ok(_) if asks_about_it(look, hands) => Outcome::Said(ASKS.into()),
        Ok(_) => Outcome::Done(MOVED.into()),
    })
}

/// So often, and so long each time, openctrl looks whether something came of the keys.
const LOOKS: u32 = 4;
const BETWEEN: Duration = Duration::from_millis(250);

/// A web page can take a moment.
pub(crate) fn has_copied(before: u64, desktop: &mut dyn Desktop) -> bool {
    (0..LOOKS).any(|_| {
        desktop.copies() != Some(before) || {
            desktop.settle(BETWEEN);
            desktop.copies() != Some(before)
        }
    })
}

fn key(stroke: &Stroke, system: Option<System>, look: &Look) -> Option<Action> {
    let is_browser = look.window.as_ref()?.address.is_some();
    // The files of a Mac have no field for an address, and into that of Windows openctrl never types.
    let goes_to_address = *stroke == Stroke::Wanted(Wanted::AddressField);
    let has_pages = is_browser || has_files(look) && !goes_to_address;
    if stroke.is_for_pages() && !has_pages {
        return None;
    }
    if stroke.zooms() && !zooms_by_keys(&look.front.id) {
        return None;
    }
    // The keys go to whatever has the focus. If nothing has it, any control stands for the window.
    let has_focus = look.controls.iter().find(|it| it.focused);
    let control = has_focus.or_else(|| look.controls.first())?;
    let mut keys = instead::keys_in(control, look, stroke, system)?;
    let arrow = match stroke {
        Stroke::Wanted(Wanted::Back | Wanted::PreviousPage) => Some("left"),
        Stroke::Wanted(Wanted::Forward) => Some("right"),
        _ => None,
    };
    // Many keyboards of a Mac have the brackets only with Option. In a text, the arrows would move the caret. Elsewhere than on
    // a Mac it is the arrow anyway.
    if let Some(arrow) = arrow.filter(|_| is_browser && !is_writing(look)) {
        keys.key = arrow.into();
    }
    // There, the shorter one closes only the tab.
    keys.shift |= is_browser && keys.main && *stroke == Stroke::Wanted(Wanted::CloseWindow);
    if stroke.is_only_delete() && has_focus.is_some() && is_about_files(look) && !in_dialog(look) {
        // The key alone does nothing to a file, and the person says yes to "Delete it?".
        keys = Keys {
            key: "backspace".into(),
            main: true,
            ..Keys::default()
        };
    }
    Some(Action::Key(control.id, keys))
}

/// In a document they can change the size of the letters, and in a sheet they delete cells.
fn zooms_by_keys(app: &str) -> bool {
    let is_plain = app.to_lowercase().contains("notepad");
    is_plain || !is_for_documents(app) && !is_for_sheets(app)
}

/// Without those of this name that something else covers, such as a pop-up of the page. If there is nothing else, the app does not
/// tell the truth.
fn in_sight(
    name: &str,
    controls: Vec<Control>,
    look: &Look,
    desktop: &mut dyn Desktop,
) -> Vec<Control> {
    const TRIES: usize = 4;
    let mut left = controls.clone();
    for _ in 0..TRIES {
        let found = names::to_click(name, &left);
        let ids: Vec<_> = found.iter().map(|it| it.id).collect();
        if ids.is_empty() {
            break;
        }
        let hidden = desktop.out_of_sight(look, &ids);
        if !ids.iter().any(|id| hidden.contains(id)) {
            return left;
        }
        left.retain(|it| !(ids.contains(&it.id) && hidden.contains(&it.id)));
    }
    controls
}

/// All that a person could press, as they stand on the screen.
fn numbered(look: &Look, desktop: &mut dyn Desktop) -> Vec<Control> {
    let is_for_pressing = |control: &&Control| {
        let area = look.window.as_ref().map(|window| window.place);
        names::is_for_pressing(control)
            && (control.in_menu || area.is_none_or(|area| area.holds_middle_of(control.place)))
    };
    let mut all: Vec<&Control> = look.controls.iter().filter(is_for_pressing).collect();
    let ids: Vec<_> = all.iter().map(|it| it.id).collect();
    // The number of a link under a banner would stand on the banner. If there is nothing else, the app does not tell the truth.
    let hidden = desktop.out_of_sight(look, &ids);
    if !ids.iter().all(|id| hidden.contains(id)) {
        all.retain(|it| !hidden.contains(&it.id));
    }
    let mut found: Vec<&Control> = Vec::new();
    for control in all {
        // A row and the only link in it, for example. The box around an entry can be wider than its link.
        let is_known = |other: &&Control| {
            let is_box = !names::can_be_pressed(control.role) && other.name == control.name;
            other.place.is_nearly(control.place)
                || is_box && control.place.holds_middle_of(other.place)
        };
        if found.len() < MOST_NUMBERS && !found.iter().any(is_known) {
            found.push(control);
        }
    }
    in_order(found)
}

/// From the top left to the bottom right, line by line.
fn in_order(mut controls: Vec<&Control>) -> Vec<Control> {
    const LINE: f32 = 16.0;
    let top = |it: &Control| it.place.y + it.place.height / 2.0;
    controls.sort_by(|a, b| top(a).total_cmp(&top(b)));
    let mut lines: Vec<Vec<&Control>> = Vec::new();
    for control in controls {
        match lines.last_mut() {
            Some(line) if top(control) - top(line[0]) < LINE => line.push(control),
            _ => lines.push(vec![control]),
        }
    }
    for line in &mut lines {
        line.sort_by(|a, b| a.place.x.total_cmp(&b.place.x));
    }
    lines.into_iter().flatten().cloned().collect()
}

/// The one that had the number, in a newer look.
fn same<'a>(before: &Control, now: &'a [Control]) -> Option<&'a Control> {
    let is_same = |it: &&Control| {
        it.role == before.role
            && it.name == before.name
            && it.row == before.row
            && it.place.is_nearly(before.place)
    };
    now.iter().find(is_same)
}

impl Numbered {
    /// Where the numbers belong.
    pub fn places(&self) -> Vec<Place> {
        match self {
            Numbered::Controls(controls) => controls.iter().map(|control| control.place).collect(),
            Numbered::Points(grid) => grid.points().collect(),
        }
    }
}

impl Place {
    /// So close that a person sees no difference.
    fn is_nearly(self, other: Place) -> bool {
        const NEAR: f32 = 4.0;
        let differences = [
            self.x - other.x,
            self.y - other.y,
            self.width - other.width,
            self.height - other.height,
        ];
        differences.iter().all(|it| it.abs() <= NEAR)
    }

    /// Nothing holds something without a size.
    fn holds_middle_of(self, other: Place) -> bool {
        let (x, y) = (other.x + other.width / 2.0, other.y + other.height / 2.0);
        other.width > 0.0
            && other.height > 0.0
            && (self.x..self.x + self.width).contains(&x)
            && (self.y..self.y + self.height).contains(&y)
    }
}

#[cfg(test)]
mod tests;
