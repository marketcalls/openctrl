//! What the person says, types or answers while the editor is in front.
//!
//! [`meant`] decides what a sentence is, without doing anything. Most of it `editor::understand` knows, and the AI is asked only for
//! the rest. Whatever is not about the picture goes the ordinary way, for example "open the calculator". If only the AI can tell that,
//! as of "explain what a mortgage is", it goes that way a moment later.
//!
//! Something can wait for the person: a number, because a name is there twice, or a place, because a name is not there at all. The
//! window remembers what was said after that, also if it is about sending.

use super::Studio;
use super::keep::OnDesk;
use crate::engine::AskedOfEditor;
use crate::photo::{Author, PhotoWindow};
use crate::studio::library::Act;
use crate::studio::sending::Sending;
use crate::studio::{InFront, Pictures};
use gpui::{App, Context};
use openctrl_core::album::{self, Does, NOT_THERE, Search, Which};
use openctrl_core::editor::{
    At, Order, Said, Seen, Use, Which as Marks, answer, answered_number, is_for_others,
    is_harmless, misses, place, shows_numbers, understand, wants_the_other,
};
use openctrl_core::indian::library;
use openctrl_core::short::Short;
use openctrl_core::spoken::plain_words;
use openctrl_core::{Meaning, Wish, understand as command};
use openctrl_picture::{Done, MarkId};
use std::rc::Rc;

const WHICH: &str = "Which one? Say its number.";
const NUMBERS: &str = "Say a number and what should be there, or only the number.";
const WHICH_OTHER: &str =
    "Which one do you mean? Say “show the numbers”, and then the number of it.";
const NOT_IN_LIBRARY: &str =
    "This picture is a file of yours and not in your pictures, so I leave the file as it is.";
pub(super) const GONE: &str = "The picture is not open any more, so I changed nothing.";
pub(super) const OTHER_MARKS: &str = "The picture has changed in the meantime. Say it once more.";

/// What a sentence is for the picture.
#[derive(Debug, PartialEq)]
enum Meant {
    /// Everything with a name gets one.
    ShowNumbers,
    Number(usize),
    /// They do not want to choose.
    NoNumber,
    /// Of what could not be done without it.
    Place(At),
    Orders(Vec<Order>),
    Send(Sending),
    ForgetOriginal,
    /// Something else that the library does, and here it is about the picture that is open.
    InLibrary(Act),
    /// "No, the other one".
    TheOther,
    /// It stops in the middle, and this is what is missing.
    Half(&'static str),
    /// Only an AI can know what to do.
    Ask(Wish),
}

/// What of the window is important for a sentence.
struct Now {
    seen: Seen,
    /// What can be read on it.
    things: Vec<String>,
    misses_a_place: bool,
    /// The sentence before this one stopped in the middle.
    half: Option<String>,
}

impl Now {
    /// "Add 3 to 5" is the step 3 beside a 5 on the picture, and without one it is a sum.
    fn has_places_of(&self, orders: &[Order]) -> bool {
        orders.iter().all(|order| match order {
            Order::Put {
                at: At::Named(name),
                ..
            } => self.things.contains(name),
            Order::Put {
                at: At::Mark(Marks::Numbers(all)),
                ..
            } => all.iter().all(|number| *number <= self.seen.marks),
            _ => true,
        })
    }
}

/// Nothing if it is not about the picture.
fn meant(wish: &Wish, now: &Now) -> Option<Meant> {
    let seen = &now.seen;
    let texts = || std::iter::once(&wish.words).chain(&wish.english);
    let short = wish.short();
    if seen.numbers > 0 {
        if let Some(number) = texts().find_map(|text| answered_number(text, seen)) {
            return Some(Meant::Number(number));
        }
        if matches!(short, Some(Short::Stop | Short::No)) {
            return Some(Meant::NoNumber);
        }
    }
    if texts().any(|text| shows_numbers(text)) {
        return Some(Meant::ShowNumbers);
    }
    if now.misses_a_place
        && let Some(place) = texts().find_map(|text| place(text, seen))
    {
        return Some(Meant::Place(place));
    }
    // "Delete the original" would otherwise be for a mark with this name.
    if texts().any(|text| forgets_original(text)) {
        return Some(Meant::ForgetOriginal);
    }
    // And "add the word tax to it" would write "tax to it".
    if let Some(act) = texts().find_map(|text| notes_a_word(text)) {
        return Some(Meant::InLibrary(act));
    }
    // "மூடு" alone is "close it" here, and elsewhere it needs the name of an app.
    let of_window = texts().filter_map(|text| library::in_english(text));
    let of_window = of_window.filter(|it| ["close it", "save it"].contains(&it.as_str()));
    let all = texts().cloned().chain(of_window);
    let said: Vec<Said> = all.map(|text| understand(&text, seen)).collect();
    let asks = said.contains(&Said::ForTheAi);
    let orders = said.into_iter().find_map(|said| match said {
        Said::Orders(orders) => Some(orders),
        Said::ForTheAi | Said::NotForTheEditor => None,
    });
    let is_sum = texts().any(|text| matches!(command(text, &[]), Meaning::Sum(_)));
    if let Some(orders) = orders.filter(|it| !is_sum || now.has_places_of(it)) {
        return Some(Meant::Orders(orders));
    }
    if is_sum {
        return None;
    }
    if let Some(sending) = Sending::read(wish) {
        return Some(Meant::Send(sending));
    }
    if texts().any(|text| wants_the_other(text)) {
        return Some(Meant::TheOther);
    }
    if let Some(find) = texts().find_map(|text| album::read(text)) {
        // "Delete my last picture" says which one, and is understood wherever somebody is.
        return of_the_library(find.does)
            .filter(|_| find.only_here)
            .map(Meant::InLibrary);
    }
    if let Some(half) = &now.half
        && let Said::Orders(orders) = understand(&format!("{half} {}", wish.words), seen)
    {
        return Some(Meant::Orders(orders));
    }
    if let Some(what) = texts().find_map(|text| misses(text)) {
        return Some(Meant::Half(what));
    }
    asks.then(|| Meant::Ask(wish.clone()))
}

/// "Add the word tax to it" and "take the word tax off it". Without "it", they are words to write, or to take out of the picture.
fn notes_a_word(text: &str) -> Option<Act> {
    const IT: [&str; 7] = [
        "it",
        "this",
        "that",
        "picture",
        "image",
        "screenshot",
        "photo",
    ];
    let words = plain_words(text);
    let names = |all: &[&str], word: Option<&String>| word.is_some_and(|it| all.contains(&&**it));
    let is_named = words
        .iter()
        .take(3)
        .any(|it| names(&["word", "words", "tag", "tags"], Some(it)));
    if !is_named || !names(&IT, words.last()) {
        return None;
    }
    match album::read(text)?.does {
        Does::Add(own, Which::It) => Some(Act::Add(own)),
        Does::TakeOff(own, Which::It) => Some(Act::TakeOff(own)),
        _ => None,
    }
}

/// What the library does with the picture that is open, and the editor knows nothing of.
fn of_the_library(does: Does) -> Option<Act> {
    let is_open_one = |which: &Which| match which {
        Which::It => true,
        Which::Found(search) => {
            let without_kind = Search {
                kind: None,
                ..search.clone()
            };
            without_kind.is_everything()
        }
        Which::Numbers(_) | Which::Shown => false,
    };
    match does {
        Does::Delete(which) if is_open_one(&which) => Some(Act::Delete),
        Does::ShowFile(which) if is_open_one(&which) => Some(Act::ShowFile),
        Does::Add(own, which) if is_open_one(&which) => Some(Act::Add(own)),
        Does::TakeOff(own, which) if is_open_one(&which) => Some(Act::TakeOff(own)),
        _ => None,
    }
}

/// Only of the one that is open. "The original of number 2" is for the library.
fn forgets_original(text: &str) -> bool {
    let does = album::read(text).map(|find| find.does);
    does == Some(Does::ForgetOriginal(Which::It))
}

/// The AI was asked about this picture, and the numbers that it knows mean these marks.
pub struct Asked {
    desk: Rc<OnDesk>,
    marks: Vec<MarkId>,
    words: String,
    rest: Rest,
}

/// What comes after the answer.
enum Rest {
    None,
    /// Somebody gets the picture.
    Sends(Sending),
    /// The AI may say that these words are not about the picture. Only if it does no harm should it be wrong: then the rest of
    /// openctrl carries them out.
    Alone(Wish),
}

/// Said, and not carried out yet.
pub struct Heard {
    wish: Wish,
    /// What was said together with taking the picture is about the picture, whatever it is.
    with_picture: bool,
}

impl Heard {
    pub fn with_picture(wish: Wish) -> Heard {
        Heard {
            wish,
            with_picture: true,
        }
    }
}

impl Studio {
    /// Whether it was something for the picture in the editor, which is in front.
    pub(in crate::studio) fn editor_hears(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let is_meant = self.meant(wish, cx).is_some();
        if is_meant {
            self.editor.heard.push_back(Heard {
                wish: wish.clone(),
                with_picture: false,
            });
            self.hears_what_waits(cx);
        }
        is_meant
    }

    /// Only the engine asks the AI, and brings the picture into another app.
    pub(in crate::studio) fn editor_needs_engine(
        &mut self,
        wish: &Wish,
        cx: &mut Context<Self>,
    ) -> bool {
        match self.meant(wish, cx) {
            Some(Meant::Orders(orders)) => orders.contains(&Order::Use(Use::Insert)),
            Some(Meant::Send(_) | Meant::Ask(_) | Meant::Half(_)) => true,
            // Without a number before it, they mean what the task just did.
            Some(Meant::TheOther) => {
                let knows = self.in_window(cx, |photo, _, _| photo.knows_the_other());
                !knows.unwrap_or_default()
            }
            _ => false,
        }
    }

    fn meant(&mut self, wish: &Wish, cx: &mut Context<Self>) -> Option<Meant> {
        let half = self.editor.half.clone();
        let now = self.in_window(cx, |photo, _, _| Now {
            seen: photo.seen(),
            things: photo.readable().into_iter().map(|it| it.name).collect(),
            misses_a_place: photo.misses_a_place(),
            half,
        })?;
        meant(wish, &now)
    }

    /// One sentence after the other, as soon as there is a window, the fonts and what belongs to the person.
    pub(super) fn hears_what_waits(&mut self, cx: &mut Context<Self>) {
        let ready = self.gets_ready(cx);
        if ready.peek().is_none() {
            if !std::mem::replace(&mut self.editor.waits, true) {
                cx.spawn(async move |this, cx| {
                    ready.await;
                    let _ = this.update(cx, |this, cx| {
                        this.editor.waits = false;
                        this.hears_what_waits(cx);
                    });
                })
                .detach();
            }
            return;
        }
        while self.editor.window.is_some()
            && !self.waits_for_a_picture(cx)
            && let Some(Heard { wish, with_picture }) = self.editor.heard.pop_front()
        {
            let meant = self.meant(&wish, cx);
            let is_half = matches!(meant, Some(Meant::Half(_)));
            self.editor.half = is_half.then(|| wish.words.trim_end_matches(['.', '…', ' ']).into());
            self.does(meant.unwrap_or(Meant::Ask(wish)), with_picture, cx);
        }
    }

    /// The next sentence may be about what is in it. The window says when it is there.
    fn waits_for_a_picture(&self, cx: &App) -> bool {
        let photo = self.editor.window.and_then(|it| it.read(cx).ok());
        photo.is_some_and(PhotoWindow::waits_for_a_picture)
    }

    /// Whether something that was said has not happened yet: the picture is not there, or another one has to come into it first.
    pub(in crate::studio) fn editor_goes_on(&self, cx: &App) -> bool {
        let more_comes = self.editor.next.iter().any(|next| next.more.is_some());
        let photo = self.editor.window.and_then(|it| it.read(cx).ok());
        more_comes
            || !self.editor.heard.is_empty()
            || photo.is_some_and(PhotoWindow::waits_with_more)
    }

    /// None of that happens any more. The picture itself comes, because it can be seen.
    pub(in crate::studio) fn editor_forgets_the_rest(&mut self, cx: &mut Context<Self>) {
        self.editor.heard.clear();
        if let Some(next) = &mut self.editor.next {
            next.more = None;
        }
        self.in_window(cx, |photo, _, _| photo.forgets_what_waits());
    }

    fn does(&mut self, meant: Meant, with_picture: bool, cx: &mut Context<Self>) {
        match meant {
            Meant::ShowNumbers => {
                let done = self.in_window(cx, |photo, _, cx| photo.show_numbers(cx));
                match done {
                    Some(Done::Not(why)) => self.says(why),
                    _ => self.says(NUMBERS),
                }
            }
            Meant::Number(number) => {
                let done = self.in_window(cx, |photo, window, cx| photo.answer(number, window, cx));
                self.came_of(&done.unwrap_or_default(), &[]);
            }
            Meant::NoNumber => {
                self.in_window(cx, |photo, _, cx| photo.forget_numbers(cx));
            }
            Meant::Place(place) => {
                let done =
                    self.in_window(cx, |photo, window, cx| photo.goes_to(&place, window, cx));
                self.came_of(&done.flatten().unwrap_or_default(), &[]);
            }
            Meant::Orders(orders) => {
                self.gives(orders, None, Author::Person, cx);
            }
            Meant::Send(sending) => self.does_and_sends(sending, cx),
            Meant::ForgetOriginal => self.editor_forgets_original(cx),
            Meant::InLibrary(act) => self.library_does_with_open_one(act, cx),
            Meant::TheOther => {
                let done = self.in_window(cx, |photo, window, cx| match photo.asks() {
                    true => Some(vec![Done::Not(WHICH.into())]),
                    false => photo.takes_the_other(window, cx),
                });
                let done = done.flatten();
                let done = done.unwrap_or_else(|| vec![Done::Not(WHICH_OTHER.into())]);
                self.came_of(&done, &[]);
            }
            Meant::Half(what) => self.says(what),
            Meant::Ask(wish) => {
                let texts = || std::iter::once(&wish.words).chain(&wish.english);
                let words = wish.words.clone();
                let is_alone = !with_picture && texts().all(|text| is_harmless(text));
                let rest = if is_alone {
                    Rest::Alone(wish)
                } else {
                    Rest::None
                };
                self.asks_the_ai(words, rest, cx);
            }
        }
    }

    /// As if somebody had chosen it there. First it goes into the library as it is now.
    fn library_does_with_open_one(&mut self, act: Act, cx: &mut Context<Self>) {
        let Some((desk, sheet)) = self.on_desk(cx) else {
            return;
        };
        if desk.is_file() {
            return self.says(NOT_IN_LIBRARY);
        }
        let left = self.leaves(&desk, sheet, cx);
        cx.spawn(async move |this, cx| {
            let _ = left.await; // what could not be kept is told elsewhere, and the picture itself may be there all the same
            let Some(id) = desk.id() else { return };
            let card = this.update(cx, |this, cx| {
                let all = |pictures: &dyn Pictures| pictures.search(&Search::default());
                this.ask(all, cx)
            });
            let Ok(card) = card else { return };
            let card = card.await;
            let _ = this.update(cx, |this, cx| {
                let card = card
                    .ok()
                    .and_then(|all| all.into_iter().find(|it| it.id == id));
                match card {
                    Some(card) => this.library_does(act, vec![card], cx),
                    None => this.says(NOT_THERE),
                }
            });
        })
        .detach();
    }

    /// Carries them out, and says whether the person hears something about it.
    fn gives(
        &mut self,
        mut orders: Vec<Order>,
        sends: Option<Sending>,
        author: Author,
        cx: &mut Context<Self>,
    ) -> bool {
        self.editor.closes_by_word = orders.contains(&Order::Use(Use::Close));
        let to_say: Vec<bool> = orders.iter().map(cannot_be_seen).collect();
        if sends.as_ref().is_some_and(|sends| sends.to.is_none()) {
            orders.push(Order::Use(Use::Insert));
        }
        let to = sends.and_then(|sends| sends.to);
        let done = self.in_window(cx, |photo, window, cx| {
            photo.hear_and_send(orders, to, author, window, cx)
        });
        self.came_of(&done.unwrap_or_default(), &to_say)
    }

    fn does_and_sends(&mut self, mut sending: Sending, cx: &mut Context<Self>) {
        self.editor.asked = None; // the engine does one thing at a time, so no answer comes any more
        let Some(before) = sending.before.take() else {
            self.gives(Vec::new(), Some(sending), Author::Person, cx);
            return;
        };
        match self.meant(&before, cx) {
            Some(Meant::Orders(orders)) => {
                self.gives(orders, Some(sending), Author::Person, cx);
            }
            _ => self.asks_the_ai(before.words, Rest::Sends(sending), cx),
        }
    }

    /// What came of orders, whoever gave the last number for them. `to_say` marks those whose words the person wants to hear also if
    /// nothing went wrong. Returns whether they hear something.
    pub(super) fn came_of(&mut self, done: &[Done], to_say: &[bool]) -> bool {
        let words = match done.last() {
            None => None,
            Some(Done::Not(why)) => Some(why.clone()),
            Some(Done::WhichPlace(_) | Done::WhichMark(_)) => Some(WHICH.into()),
            Some(Done::AddPicture(_)) => return false, // it goes on by itself
            Some(Done::ForTheApp(_)) => return true,   // the app says what came of it
            Some(Done::Changed(_) | Done::Zoom(_)) => {
                let to_say = to_say.iter().chain(std::iter::repeat(&false));
                let said = done
                    .iter()
                    .zip(to_say)
                    .filter_map(|(done, says)| match done {
                        Done::Changed(words) if *says => Some(words.as_str()),
                        done => done.warning(),
                    });
                said.last().map(String::from)
            }
        };
        let words = words.filter(|words| !words.is_empty());
        let says = words.is_some();
        if let Some(words) = words {
            self.says(words);
        }
        says
    }

    fn asks_the_ai(&mut self, words: String, rest: Rest, cx: &mut Context<Self>) {
        let Some(desk) = self.editor.desk.clone() else {
            return;
        };
        let about = self.in_window(cx, |photo, _, _| {
            let things = photo.readable().into_iter().map(|thing| thing.name);
            let asked = AskedOfEditor {
                words,
                seen: photo.seen(),
                things: things.collect(),
                marks: photo.marks_in_words(),
            };
            (asked, photo.marks())
        });
        let Some((asked, marks)) = about else {
            return;
        };
        self.editor.asked = Some(Asked {
            desk,
            marks,
            words: asked.words.clone(),
            rest,
        });
        let show = self.show();
        self.engine.orders(&asked, show);
    }

    /// What the AI answered to the last words. It can only change the picture. Who gets it then, the person has said.
    pub(in crate::studio) fn editor_gets(&mut self, text: &str, cx: &mut Context<Self>) {
        if is_for_others(text)
            && let Some(Rest::Alone(wish)) = self.editor.asked.as_ref().map(|asked| &asked.rest)
        {
            let wish = wish.clone();
            self.editor.asked = None;
            let show = self.show();
            return self.engine.submit(&wish, show);
        }
        let says = match self.orders_of(text, cx) {
            Ok((orders, sends)) => self.gives(orders, sends, Author::Ai, cx),
            Err(why) => {
                self.says(why);
                true
            }
        };
        if !says {
            // Not by force: the person may have gone on in another app.
            cx.emit(InFront);
        }
    }

    fn orders_of(
        &mut self,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Result<(Vec<Order>, Option<Sending>), String> {
        let asked = self.editor.asked.take();
        let asked = asked
            .filter(|asked| self.is_on_desk(&asked.desk))
            .ok_or(GONE)?;
        let now = self.in_window(cx, |photo, _, _| (photo.seen(), photo.marks()));
        let (seen, marks) = now.ok_or(GONE)?;
        if marks != asked.marks {
            return Err(OTHER_MARKS.into());
        }
        let sends = match asked.rest {
            Rest::Sends(sending) => Some(sending),
            Rest::None | Rest::Alone(_) => None,
        };
        Ok((answer(text, &asked.words, &seen)?, sends))
    }
}

/// The window shows nothing of it, or not enough.
fn cannot_be_seen(order: &Order) -> bool {
    matches!(
        order,
        Order::KeepStyle(_) | Order::Style(_) | Order::Snap(_) | Order::Fix(..) | Order::Group(..)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Now {
        Now {
            things: Vec::new(),
            seen: Seen::default(),
            misses_a_place: false,
            half: None,
        }
    }

    #[test]
    fn a_number_is_an_answer_only_if_somebody_asked() {
        let number = Wish::from("2");
        assert_eq!(meant(&number, &now()), None);
        let mut asks = now();
        asks.seen.numbers = 3;
        assert_eq!(meant(&number, &asks), Some(Meant::Number(2)));
        assert_eq!(meant(&Wish::from("no"), &asks), Some(Meant::NoNumber));
        // Whoever goes on with something else does not want to answer.
        let orders = meant(&Wish::from("undo"), &asks);
        assert_eq!(orders, Some(Meant::Orders(vec![Order::Undo(1)])));
    }
}
