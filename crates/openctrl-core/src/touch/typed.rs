//! What was typed for the person a moment ago. They may go on with it: "type Hi Sam", and after a breath "the contract is wrong".

use super::instead::{ONLY_ONE_LINE, keys_in};
use super::keys::{Stroke, Wanted};
use super::signs::{self, Piece};
use super::{Edit, Touch, edit, names, text};
use crate::Wish;
use crate::action::{Action, Keys};
use crate::boxes;
use crate::dictation::behind;
use crate::indian::slides::says_to_make_some;
use crate::local;
use crate::passage::replaced;
use crate::safety::{Boxes, Told};
use crate::screen::{Control, Look, Role, Trouble, WindowId};
use crate::short::Short;
use crate::spoken::plain_words;
use crate::task::taken::took_all;
use crate::task::{Hands, Outcome, System};
use std::time::{Duration, SystemTime};

/// After a longer time, nobody goes on with the same text.
const STILL_MEANT: Duration = Duration::from_secs(60);

#[derive(Clone)]
pub struct Typed {
    app: String,
    window: WindowId,
    role: Role,
    name: String,
    pub(super) text: String,
    /// What was typed before it, right in front of it. Each with its dot.
    earlier: Vec<(String, Option<char>)>,
    /// The dot at the end of what the person said, if it was left out.
    dot: Option<char>,
    /// When it was typed, or when the person last had to do with it. By the clock, because no other time goes on while the computer
    /// sleeps.
    pub since: SystemTime,
    /// Keys or a click came after it, so nobody knows where the caret is.
    pub(super) is_left: bool,
    /// The AI wrote something after it, so this is not the last text any more.
    pub(super) is_followed: bool,
    /// The last command selected something in it.
    pub(super) has_selected: bool,
    /// What the person said after it. They went on before they had said whether it belongs to the text.
    pub unanswered: Option<Wish>,
}

/// What becomes of the sentences that the person was asked about, if they say something else instead of an answer.
#[derive(Debug, PartialEq)]
pub enum Waiting {
    /// They belong to the text, so they come before what was said now.
    Written(Wish),
    /// Only the person can tell, and has to do it before what was said now.
    Asked(Wish),
    /// They are what "scratch that" is about.
    LeftOut,
    /// What was said now does not tell.
    Kept,
}

/// Whether these words could belong to the text before them, as far as they tell. They are no command that openctrl knows.
pub fn may_go_on(wish: &Wish) -> bool {
    let takes_back = |words: &str| {
        let edit = edit::read(words);
        matches!(edit, Some(Edit::DeleteTyped | Edit::DeleteThat))
    };
    let is_order = |words: &str| text::says_type(words) || only_sends(words) || takes_back(words);
    let is_short = wish.short().is_some() && !says_thanks(wish);
    wish.spoken && !is_short && !is_order(wish.in_english()) && !is_order(&wish.words)
}

/// For somebody who does not want to be asked which of the two it is. "Scratch that" takes back a text that was not meant, but
/// nothing takes back what was deleted, bought or shared. So a sentence that begins with such a word is text.
pub fn sounds_like_an_order(wish: &Wish) -> bool {
    const BEFORE: &str = "please now then and ok okay so also hey";
    const ASKS: &str =
        "what whats who whos whom whose where wheres when whens why whys how hows which";
    const VERBS: &str = "open close go search find look click press show scroll play pause start stop make create draw switch \
                         turn set add move copy paste cut save select choose change replace fix correct translate summarize \
                         explain read check take visit launch download undo redo print minimize maximize zoom type write insert \
                         reply attach underline italicize highlight";
    let said = plain_words(wish.in_english());
    let is_in = |list: &str, word: &str| list.split_whitespace().any(|it| it == word);
    let said = said.iter().map(String::as_str);
    let said: Vec<_> = said.skip_while(|word| is_in(BEFORE, word)).collect();
    // "Delete the word maybe" is about the text itself, also if the word is not found in it.
    let corrects = |words: &str| edit::read(words).is_some();
    if says_what_was_meant(&said) || corrects(wish.in_english()) || corrects(&wish.words) {
        return true;
    }
    // The verbs below are English, and not every service for speech says what the words mean in English.
    if says_to_make_some(&wish.words) {
        return true;
    }
    let is_question = || {
        [wish.in_english(), &wish.words]
            .iter()
            .any(|it| it.trim().ends_with('?'))
    };
    match said[..] {
        ["can" | "could" | "will" | "would", "you", ref what @ ..] => {
            let what = what.strip_prefix(&["please"]).unwrap_or(what);
            // Whoever reads the text can be asked for everything else: "Can you check the numbers?"
            matches!(
                what,
                ["tell" | "show", "me", ..]
                    | ["explain" | "translate" | "summarize" | "scroll", ..]
            )
        }
        ["do", "you", "know", asks, ..] => is_in(ASKS, asks) && is_question(),
        ["tell", second, ..] => second == "me",
        // "Delete the old version" can be the next sentence for Sam, but this is about the text itself.
        ["delete" | "remove", ref what @ ..] => names_a_part_of_the_text(what),
        [first, ..] => is_in(ASKS, first) && is_question() || is_in(VERBS, first),
        [] => false,
    }
}

/// "No, I meant Kim", but not "Sorry, I meant to call you", which can be the next sentence for Sam.
fn says_what_was_meant(said: &[&str]) -> bool {
    const TAKES_BACK: [&str; 7] = ["no", "sorry", "oh", "wait", "actually", "wrong", "nope"];
    const NO_NAME: [&str; 16] = [
        "to", "that", "it", "this", "so", "i", "we", "you", "he", "she", "they", "yes", "no",
        "what", "every", "well",
    ];
    let rest = said.iter().position(|word| !TAKES_BACK.contains(word));
    let (before, rest) = said.split_at(rest.unwrap_or(said.len()));
    /// "Sorry, I mean, that's fine"
    const GOES_ON: [&str; 13] = [
        "thats", "its", "im", "if", "like", "really", "just", "not", "dont", "but", "and", "there",
        "was",
    ];
    let is_named = |what: &[&str]| what.first().is_some_and(|it| !NO_NAME.contains(it));
    match rest {
        ["i", "mean", what @ ..] => {
            !before.is_empty() && is_named(what) && !GOES_ON.contains(&what[0])
        }
        // "No, make that six"
        ["make", "that" | "it", _, ..] => !before.is_empty(),
        ["i", "meant", what @ ..] => !before.is_empty() && is_named(what),
        ["i", "said", what @ ..] => {
            before.iter().any(|it| ["no", "nope", "wrong"].contains(it)) && is_named(what)
        }
        _ => false,
    }
}

/// "The last sentence", "this line", "the first two paragraphs"
fn names_a_part_of_the_text(what: &[&str]) -> bool {
    const NUMBERS: [&str; 4] = ["two", "three", "four", "five"];
    let what = what.strip_prefix(&["the"]).unwrap_or(what);
    let [which, rest @ ..] = what else {
        return false;
    };
    let rest = match rest {
        [number, rest @ ..] if NUMBERS.contains(number) => rest,
        rest => rest,
    };
    let is_part = |part: &str| {
        let one = part.strip_suffix('s').unwrap_or(part);
        ["sentence", "paragraph", "line"].contains(&one)
    };
    let places = [
        "first", "second", "third", "last", "previous", "this", "these",
    ];
    places.contains(which) && matches!(rest, [part] if is_part(part))
}

/// Said to openctrl it needs no answer, but many messages end with it.
pub fn says_thanks(wish: &Wish) -> bool {
    thanks_with_a_no(wish) == Some(false)
}

/// "No, thank you."
pub fn says_no_thanks(wish: &Wish) -> bool {
    thanks_with_a_no(wish) == Some(true)
}

fn thanks_with_a_no(wish: &Wish) -> Option<bool> {
    let words = plain_words(wish.in_english());
    let has = |word: &str| words.iter().any(|it| it == word);
    let thanks = wish.short() == Some(Short::Kind) && (has("thank") || has("thanks"));
    thanks.then(|| has("no"))
}

/// "Send it", "okay, send the message now". "Can you send it?" can be the next sentence for Sam.
pub(super) fn only_sends(words: &str) -> bool {
    const WHAT: [&str; 12] = [
        "it", "this", "that", "the", "my", "message", "mail", "email", "reply", "now", "please",
        "off",
    ];
    const BEFORE: [&str; 17] = [
        "please", "okay", "ok", "now", "just", "then", "so", "and", "yes", "yeah", "yep",
        "alright", "well", "hey", "um", "uh", "oh",
    ];
    let words = plain_words(words);
    let mut words = words.iter().map(String::as_str);
    let is_order = words.find(|it| !BEFORE.contains(it)) == Some("send");
    is_order && words.all(|it| WHAT.contains(&it))
}

impl Typed {
    /// Nothing for a password, which is no text that anybody goes on with.
    pub(super) fn new(look: &Look, field: &Control, text: &str, told: &Told) -> Option<Typed> {
        let window = look.window.as_ref()?;
        let end = |text: &str| text.trim().chars().next_back();
        let said = told.words.as_deref().and_then(end);
        // Not behind another sign.
        let is_open = !end(text).is_some_and(|end| ".\u{964},?!:;".contains(end));
        let dot = said.filter(|dot| ['.', '\u{964}'].contains(dot) && is_open);
        (field.role != Role::PasswordField).then(|| Typed {
            app: window.app.id.clone(),
            window: window.id,
            role: field.role,
            name: field.name.clone(),
            text: text.trim().into(),
            earlier: Vec::new(),
            dot,
            since: SystemTime::now(),
            is_left: false,
            is_followed: false,
            has_selected: false,
            unanswered: None,
        })
    }

    /// The person was asked about the first words of a text and went on speaking. Nothing is written yet, but it belongs into the
    /// field with the caret.
    pub fn not_begun(look: &Look) -> Option<Typed> {
        let mut fields = look.controls.iter().filter(|it| names::takes_text(it.role));
        let field = fields.find(|it| it.focused && it.enabled)?;
        Typed::new(look, field, "", &Told::default())
    }

    /// "Not Sam, Kim", if Sam stands in the text. "Not today, but tomorrow" can be its next sentence.
    pub fn is_corrected_by(&self, wish: &Wish) -> bool {
        let words = wish.in_english();
        let Some((not, _)) = words
            .split_once(',')
            .filter(|(_, so)| !so.trim().is_empty())
        else {
            return false;
        };
        let not = plain_words(not);
        let what = not.strip_prefix(&["no".into()]).unwrap_or(&not);
        let Some(what) = what.strip_prefix(&["not".into()]) else {
            return false;
        };
        let earlier = self.earlier.iter().map(|(text, _)| text.as_str());
        let mut texts = earlier.chain([self.text.as_str()]).map(plain_words);
        !what.is_empty() && texts.any(|text| text.windows(what.len()).any(|it| it == what))
    }

    /// The AI does now what the person said. If that is about the text, what they say next can still belong to it.
    pub fn before_the_ai(self, wish: &Wish) -> Option<Typed> {
        let is_writing = text::says_type(&wish.words) || text::says_type(wish.in_english());
        is_writing.then_some(Typed {
            is_left: true,
            is_followed: true,
            has_selected: false,
            unanswered: None,
            ..self
        })
    }

    /// After these were written, with what was typed before them.
    pub(super) fn of(
        pieces: &[Piece],
        look: &Look,
        field: &Control,
        told: &Told,
        before: Option<Typed>,
    ) -> Option<Typed> {
        let all: String = pieces.iter().map(Piece::text).collect();
        let lines = all.len() - all.trim_end_matches('\n').len();
        let is_only_lines = all.trim().is_empty();
        let mut typed = match before {
            Some(before) if is_only_lines => before,
            Some(before) => Typed::new(look, field, &all, told)?.after(before),
            None => Typed::new(look, field, &all, told)?,
        };
        if lines > 0 {
            typed.begins_a_line(u8::try_from(lines).unwrap_or(u8::MAX));
        }
        Some(typed)
    }

    /// The field with the text, if the caret is still there. The person may have sent the text, deleted it or gone on elsewhere.
    pub fn field<'a>(&self, look: &'a Look) -> Option<&'a Control> {
        let window = look.window.as_ref()?;
        let is_same = window.app.id == self.app && window.id == self.window;
        let mut fields = look.controls.iter().filter(|it| names::takes_text(it.role));
        let field = fields.find(|it| it.focused && it.enabled)?;
        let is_called_so = (field.role, &field.name) == (self.role, &self.name);
        let has_text = match content(field) {
            Some(_) if self.text.is_empty() => is_called_so,
            Some(content) => holds(content, &self.text),
            // Of a long text, the list shows the beginning. Elsewhere nothing tells that there is one.
            None => is_called_so && (field.value.is_some() || !self.is_left),
        };
        let is_meant = is_same && has_text && field.role != Role::PasswordField;
        (is_meant && self.is_recent()).then_some(field)
    }

    /// What stands before the caret, as far as anybody can tell.
    fn before(&self, field: &Control) -> String {
        match content(field) {
            // Some fields end with an empty line, and in a mail there can be more below the text.
            Some(content) => match content.rsplit_once(&self.text) {
                Some((_, after)) => self.text.clone() + after.lines().next().unwrap_or_default(),
                None => content.into(),
            },
            None => self.text.clone(),
        }
    }

    /// With what was typed before it. What the AI wrote in between, nobody here can take back in its turn.
    pub(super) fn after(mut self, before: Typed) -> Typed {
        if before.is_followed {
            return self;
        }
        self.earlier = before.earlier;
        if !before.text.is_empty() {
            self.earlier.push((before.text, before.dot));
        }
        self
    }

    /// The person had something in it or before it changed, and the caret is behind it again. If nothing of it is left, the text
    /// before it counts.
    pub(super) fn changed(mut self, text: String, old: &str, new: &str) -> Option<Typed> {
        if text.is_empty() {
            (self.text, self.dot) = self.earlier.pop()?;
        } else {
            self.text = text;
            for (earlier, _) in &mut self.earlier {
                *earlier = replaced(earlier, old, new).unwrap_or_else(|| std::mem::take(earlier));
            }
        }
        self.since = SystemTime::now();
        (self.is_left, self.has_selected) = (false, false);
        Some(self)
    }

    /// After a new line, what comes next still belongs to it.
    pub(super) fn begins_a_line(&mut self, times: u8) {
        self.text.extend((0..times).map(|_| '\n'));
        self.dot = None; // it would come to the next line
        self.has_selected = false;
        self.since = SystemTime::now();
    }

    /// If one whole sentence follows another, the first one gets its dot back.
    fn missing_dot(&self, field: &Control, next: &str) -> Option<char> {
        let is_sentence = plain_words(&self.text).len() > 2;
        let begins = next.chars().next()?;
        let follows = begins.is_alphabetic() && !begins.is_lowercase();
        let is_next = !self.is_left && self.before(field) == self.text;
        self.dot.filter(|_| is_sentence && follows && is_next)
    }

    /// Whether the person may still go on with it, as far as the time tells.
    pub fn is_recent(&self) -> bool {
        self.since.elapsed().is_ok_and(|ago| ago < STILL_MEANT)
    }

    /// They begin to speak, and a long sentence takes its time.
    pub fn begins_to_go_on(&mut self) {
        if self.is_recent() {
            self.since = SystemTime::now();
        }
    }

    /// The person was asked about these words and went on speaking.
    pub fn is_unanswered(&mut self, wish: Wish) {
        self.unanswered = Some(wish);
        self.since = SystemTime::now();
    }

    /// The person has decided about the sentences that waited.
    pub fn answered(&mut self) {
        self.unanswered = None;
        self.since = SystemTime::now();
    }

    /// `touch` is what openctrl understood of `wish`, if it was that kind of command.
    pub fn what_waits(&self, touch: Option<&Touch>, wish: &Wish, look: &Look) -> Waiting {
        let Some(waiting) = &self.unanswered else {
            return Waiting::Kept;
        };
        let belongs = match touch {
            Some(Touch::Edit(Edit::DeleteTyped | Edit::DeleteThat)) => return Waiting::LeftOut,
            Some(Touch::Keys(stroke, _)) if stroke.begins_a_line() => Some(waiting.clone()),
            Some(Touch::Edit(edit)) if self.is_corrected(edit, waiting, look) => {
                Some(waiting.clone())
            }
            Some(Touch::Type(..)) => not_said_again(waiting, &wish.words),
            None if text::says_type(&wish.words) => not_said_again(waiting, &wish.words),
            _ if may_send(touch, wish) => return Waiting::Asked(waiting.clone()),
            _ => None,
        };
        // Only a text that is still there can go on, and only in the person's own words.
        let can_go_on = self.field(look).is_some() && waiting.translated_from.is_none();
        match belongs {
            Some(words) if can_go_on => Waiting::Written(words),
            Some(words) => Waiting::Asked(words),
            None => Waiting::Kept,
        }
    }

    /// Whether this changes something in the text or in the words that wait. Otherwise it may be the next sentence itself.
    fn is_corrected(&self, edit: &Edit, waiting: &Wish, look: &Look) -> bool {
        let there = self.field(look).and_then(content);
        let is_in = |text: &str| edit.finds_its_words(&format!("{text} {}", waiting.words));
        edit.changes_words() && !edit.names_a_field(&look.controls) && there.is_none_or(is_in)
    }

    /// The person said that these words belong to the text. By the same rules as everything else.
    pub fn go_on(
        mut self,
        words: &str,
        told: &Told,
        system: Option<System>,
        hands: &mut Hands,
    ) -> (Outcome, Option<Typed>) {
        self.since = SystemTime::now(); // they may have read the question for a while
        let look = match hands.desktop.look_at_front(false) {
            Ok(look) => look,
            Err(trouble) => return (local::stuck(trouble), Some(self)),
        };
        let Some(field) = self.field(&look) else {
            let why = "The text from before is not there any more.\nPut the caret where this belongs, and say it once more.";
            return (Outcome::Said(why.into()), None);
        };
        // Sentences that came one by one. In a chat, a new line would send the first one.
        let words = words.lines().collect::<Vec<_>>().join(" ");
        let pieces = signs::dictated(&words, told);
        let dot = self.missing_dot(field, pieces.first().map_or("", Piece::text));
        let dot = dot.map(String::from).unwrap_or_default();
        let told = (told, system);
        match write(&pieces, &dot, (&look, field), Some(&self), told, hands) {
            Ok(()) => {
                let typed = Typed::of(&pieces, &look, field, told.0, Some(self));
                (super::typed_it(), typed)
            }
            Err(end) => (end, Some(self)),
        }
    }
}

/// "Type" and one of these sentences is the answer to the question. It would stand there twice.
fn not_said_again(waiting: &Wish, now: &str) -> Option<Wish> {
    let lines = waiting.words.lines().filter(|line| !holds(now, line));
    let words = lines.collect::<Vec<_>>().join("\n");
    (!words.is_empty()).then(|| Wish {
        words,
        ..waiting.clone()
    })
}

/// "Send it", "press enter", "click send". In a chat, all of them send what is there by then.
fn may_send(touch: Option<&Touch>, wish: &Wish) -> bool {
    match touch {
        Some(Touch::Keys(stroke, _)) => stroke.named_key() == Some("return"),
        Some(Touch::Named(name, _)) => plain_words(name).iter().any(|word| word == "send"),
        Some(_) => false,
        None => only_sends(&wish.words) || only_sends(wish.in_english()),
    }
}

/// Types all of it into this field. `begin` comes right in front of it, and `last` is what was typed there before. A new line is
/// a key of its own, because in a text it would be Return, and that can send.
pub(super) fn write(
    pieces: &[Piece],
    begin: &str,
    (look, field): (&Look, &Control),
    last: Option<&Typed>,
    (told, system): (&Told, Option<System>),
    hands: &mut Hands,
) -> Result<(), Outcome> {
    let line = Stroke::Wanted(Wanted::NewLine);
    if pieces.contains(&Piece::Line) && field.role != Role::TextArea {
        return Err(Outcome::Said(ONLY_ONE_LINE.into()));
    }
    let mut now = None;
    for (at, piece) in pieces.iter().enumerate() {
        if at > 0 {
            // The step before may have changed what has the focus.
            let next = hands.desktop.look_at_front(false).map_err(local::stuck)?;
            let same = still_there(field, look, &next, &pieces[..at]).cloned();
            now = Some((next, same.ok_or(Outcome::Stuck(Trouble::Gone))?));
        }
        let (look, field) = now
            .as_ref()
            .map_or((look, field), |(look, field)| (look, field));
        let action = match piece {
            Piece::Text(words) if at == 0 => Action::Type(
                field.id,
                format!("{begin}{}", next(look, field, last, words)),
            ),
            Piece::Text(words) => Action::Type(field.id, words.clone()),
            Piece::Line => {
                let keys = keys_in(field, look, &line, system);
                Action::Key(field.id, keys.ok_or(Outcome::Stuck(Trouble::Gone))?)
            }
        };
        let boxes = boxes::steps(&look.controls, &action);
        if let (Action::Type(_, whole), false) = (&action, boxes.is_empty()) {
            let mut told = told.clone();
            for (at, step) in boxes.iter().enumerate() {
                told.boxes = Some(Boxes {
                    whole: whole.clone(),
                    has_begun: at > 0,
                });
                local::step(step, look, &told, hands)?;
            }
            continue;
        }
        local::step(&action, look, told, hands)?;
    }
    Ok(())
}

/// What stands in the field now, if a number was written into it. One that was cut is written once more without its gaps, if
/// nothing else stood there. The person looks at the words themselves, but hardly at the last digit of a long number.
pub(super) fn with_all_digits(
    pieces: Vec<Piece>,
    (look, field): (&Look, &Control),
    told: &Told,
    hands: &mut Hands,
) -> Result<Vec<Piece>, Outcome> {
    const NOT_ALL: &str = "This field did not take all of it.";
    let is_gap = |it: char| it == ' ' || it == '-';
    let [Piece::Text(text)] = &pieces[..] else {
        return Ok(pieces);
    };
    let is_number = text.contains(|it: char| it.is_ascii_digit())
        && text.chars().all(|it| it.is_ascii_digit() || is_gap(it));
    let is_spread =
        || !boxes::steps(&look.controls, &Action::Type(field.id, text.clone())).is_empty();
    if !is_number || field.role != Role::TextField || is_spread() {
        return Ok(pieces);
    }
    let was_empty = content(field).is_some_and(|it| it.trim().is_empty());
    let has_all = |now: &Look, pieces: &[Piece], text: &str| {
        let there = still_there(field, look, now, pieces).and_then(content);
        there.is_none_or(|value| took_all(value, text, was_empty))
    };
    let now = hands.desktop.look_at_front(false).map_err(local::stuck)?;
    if has_all(&now, &pieces, text) {
        return Ok(pieces);
    }
    let shorter = text.replace(is_gap, "");
    let same = still_there(field, look, &now, &pieces).filter(|_| was_empty && shorter != *text);
    let not_all = || Outcome::Said(NOT_ALL.into());
    let same = same.ok_or_else(not_all)?;
    let again = Action::SetValue(same.id, shorter.clone());
    local::step(&again, &now, told, hands).map_err(|end| match end {
        // Whatever is wrong with the second try, a part of the number is what stands there.
        Outcome::Said(_) | Outcome::Stuck(Trouble::Failed(_)) => not_all(),
        end => end,
    })?;
    let now = hands.desktop.look_at_front(false).map_err(local::stuck)?;
    let shorter = vec![Piece::Text(shorter)];
    match has_all(&now, &shorter, shorter[0].text()) {
        true => Ok(shorter),
        false => Err(not_all()),
    }
}

/// The field with the caret, if it is the one from before. Some lose their name as soon as something is written in them.
fn still_there<'a>(
    field: &Control,
    before: &Look,
    now: &'a Look,
    written: &[Piece],
) -> Option<&'a Control> {
    let window = |look: &Look| look.window.as_ref().map(|it| (it.app.id.clone(), it.id));
    let written: String = written.iter().map(Piece::text).collect();
    let has_it = |it: &Control| content(it).is_some_and(|content| holds(content, &written));
    let mut focused = now.controls.iter().filter(|it| it.focused && it.enabled);
    let same = focused.find(|it| it.role == field.role && (it.name == field.name || has_it(it)));
    same.filter(|_| window(before) == window(now))
}

/// Whether this field looks for something and still holds what it looked for last.
pub(super) fn searches(field: &Control) -> bool {
    let name = field.name.to_lowercase();
    let mut words = name.split(|it: char| !it.is_alphanumeric());
    field.role == Role::TextField
        && content(field).is_some_and(|it| !it.trim().is_empty())
        && words.any(|it| ["search", "find", "filter"].contains(&it))
}

/// The keys that select all of a field.
pub(super) fn everything() -> Keys {
    Keys {
        key: "a".into(),
        main: true,
        ..Keys::default()
    }
}

/// What to type into this field next, with a space in front if it needs one. `last` is what was typed there before.
pub(super) fn next(look: &Look, field: &Control, last: Option<&Typed>, words: &str) -> String {
    let told = match field.focused {
        true => look.before_caret.as_deref(),
        // Whoever comes to a field is at the end of its text.
        false => content(field),
    };
    let last = last.filter(|it| !it.is_left).map(|it| it.before(field));
    behind(told.or(last.as_deref()).unwrap_or_default(), words)
}

/// Nothing if the field does not tell, or not all.
pub(super) fn content(field: &Control) -> Option<&str> {
    let content = field.value.as_deref()?;
    (!content.ends_with('\u{2026}')).then_some(content)
}

/// By its words, because many fields change signs and spaces.
fn holds(content: &str, text: &str) -> bool {
    let (content, text) = (plain_words(content), plain_words(text));
    !text.is_empty() && content.windows(text.len()).any(|words| words == text)
}
