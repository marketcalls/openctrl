//! What was typed for the person a moment ago. They may go on with it: "type Hi Sam", and after a breath "the contract is wrong".

use super::{names, text};
use crate::Wish;
use crate::action::Action;
use crate::dictation::behind;
use crate::local;
use crate::passage::replaced;
use crate::safety::Told;
use crate::screen::{Control, Look, Role, WindowId};
use crate::short::Short;
use crate::spoken::plain_words;
use crate::task::{Hands, Outcome};
use std::time::{Duration, Instant};

/// After a longer time, nobody goes on with the same text.
const STILL_MEANT: Duration = Duration::from_secs(60);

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
    /// When it was typed, or when the person last had to do with it.
    pub since: Instant,
    /// Keys or a click came after it, so nobody knows where the caret is.
    pub(super) is_left: bool,
    /// What the person said after it. They went on before they had said whether it belongs to the text.
    pub unanswered: Option<Wish>,
}

/// Whether these words could belong to the text before them, as far as they tell. They are no command that openctrl knows.
pub fn may_go_on(wish: &Wish) -> bool {
    let is_order = |words: &str| text::says_type(words) || only_sends(words);
    let is_short = wish.short().is_some() && !says_thanks(wish);
    wish.spoken && !is_short && !is_order(wish.in_english()) && !is_order(&wish.words)
}

/// Said to openctrl it needs no answer, but many messages end with it.
pub fn says_thanks(wish: &Wish) -> bool {
    let words = plain_words(wish.in_english());
    let has = |word: &str| words.iter().any(|it| it == word);
    wish.short() == Some(Short::Kind) && (has("thank") || has("thanks")) && !has("no")
}

/// "Send it", "send the message now". Before anything is sent, openctrl asks anyway.
fn only_sends(words: &str) -> bool {
    const WHAT: [&str; 12] = [
        "it", "this", "that", "the", "my", "message", "mail", "email", "reply", "now", "please",
        "off",
    ];
    let words = plain_words(words);
    let words = words.strip_prefix(&["please".into()]).unwrap_or(&words);
    matches!(words, [send, what @ ..] if send == "send" && what.iter().all(|it| WHAT.contains(&it.as_str())))
}

impl Typed {
    /// Nothing for a password, which is no text that anybody goes on with.
    pub(super) fn new(look: &Look, field: &Control, text: &str, told: &Told) -> Option<Typed> {
        let window = look.window.as_ref()?;
        let end = |text: &str| text.trim().chars().next_back();
        let said = told.words.as_deref().and_then(end);
        let dot = said.filter(|dot| ['.', '\u{964}'].contains(dot) && end(text) != Some(*dot));
        (field.role != Role::PasswordField).then(|| Typed {
            app: window.app.id.clone(),
            window: window.id,
            role: field.role,
            name: field.name.clone(),
            text: text.trim().into(),
            earlier: Vec::new(),
            dot,
            since: Instant::now(),
            is_left: false,
            unanswered: None,
        })
    }

    /// The field with the text, if the caret is still there. The person may have sent the text, deleted it or gone on elsewhere.
    pub fn field<'a>(&self, look: &'a Look) -> Option<&'a Control> {
        let window = look.window.as_ref()?;
        let is_same = window.app.id == self.app && window.id == self.window;
        let mut fields = look.controls.iter().filter(|it| names::takes_text(it.role));
        let field = fields.find(|it| it.focused && it.enabled)?;
        let has_text = match content(field) {
            Some(content) => holds(content, &self.text),
            None => !self.is_left && (field.role, &field.name) == (self.role, &self.name),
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

    /// With what was typed before it.
    pub(super) fn after(mut self, before: Typed) -> Typed {
        self.earlier = before.earlier;
        self.earlier.push((before.text, before.dot));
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
        (self.since, self.is_left) = (Instant::now(), false);
        Some(self)
    }

    /// After a new line, what comes next still belongs to it.
    pub(super) fn begins_a_line(&mut self, times: u8) {
        self.text.extend((0..times).map(|_| '\n'));
        self.dot = None; // it would come to the next line
        self.since = Instant::now();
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
        self.since.elapsed() < STILL_MEANT
    }

    /// They begin to speak, and a long sentence takes its time.
    pub fn begins_to_go_on(&mut self) {
        if self.is_recent() {
            self.since = Instant::now();
        }
    }

    /// The person was asked about these words and went on speaking.
    pub fn is_unanswered(&mut self, wish: Wish) {
        self.unanswered = Some(wish);
        self.since = Instant::now();
    }

    /// The person said that these words belong to the text. By the same rules as everything else.
    pub fn go_on(
        mut self,
        words: &str,
        told: &Told,
        hands: &mut Hands,
    ) -> (Outcome, Option<Typed>) {
        self.since = Instant::now(); // they may have read the question for a while
        let look = match hands.desktop.look(false) {
            Ok(look) => look,
            Err(trouble) => return (local::stuck(trouble), Some(self)),
        };
        let Some(field) = self.field(&look) else {
            let why = "The text from before is not there any more.\nPut the caret where this belongs, and say it once more.";
            return (Outcome::Said(why.into()), None);
        };
        // Sentences that came one by one. In a chat, a new line would send the first one.
        let words = words.lines().collect::<Vec<_>>().join(" ");
        let dot = self.missing_dot(field, &words).map(String::from);
        let text = dot.unwrap_or_default() + &next(&look, field, Some(&self), &words);
        let action = Action::Type(field.id, text);
        match local::step(&action, &look, told, hands) {
            Ok(_) => {
                let typed = Typed::new(&look, field, &words, told);
                (super::typed_it(), typed.map(|it| it.after(self)))
            }
            Err(end) => (end, Some(self)),
        }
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
