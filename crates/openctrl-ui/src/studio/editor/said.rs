//! What the person says, types or answers while the editor is in front.
//!
//! [`meant`] decides what a sentence is, without doing anything. Most of it `editor::understand` knows, and the AI is asked only for
//! the rest. Whatever is not about the picture goes the ordinary way, for example "open the calculator".
//!
//! Something can wait for the person: a number, because a name is there twice, or a place, because a name is not there at all. The
//! window remembers what was said after that, also if it is about sending.

use super::Studio;
use super::keep::OnDesk;
use crate::engine::AskedOfEditor;
use crate::photo::{Author, PhotoWindow};
use crate::studio::InFront;
use gpui::{App, Context};
use openctrl_core::Wish;
use openctrl_core::editor::{
    At, Order, Said, Seen, Use, answer, answered_number, place, sends, shows_numbers, understand,
};
use openctrl_core::short::Short;
use openctrl_picture::{Done, MarkId};
use std::rc::Rc;

const WHICH: &str = "Which one? Say its number.";
const NUMBERS: &str = "Say a number and what should be there, or only the number.";
pub(super) const GONE: &str = "The picture is not open any more, so I changed nothing.";
pub(super) const OTHER_MARKS: &str = "The picture has changed in the meantime. Say it once more.";

/// What a sentence is for the picture.
#[derive(Debug, PartialEq)]
enum Meant {
    StopPrinting,
    /// Everything with a name gets one.
    ShowNumbers,
    Number(usize),
    /// They do not want to choose.
    NoNumber,
    /// Of what could not be done without it.
    Place(At),
    Orders(Vec<Order>),
    Send(Sending),
    /// Only an AI can know what to do.
    Ask(Wish),
}

/// Who gets the picture, and what has to be done to it before.
#[derive(Clone, Debug, PartialEq)]
struct Sending {
    before: Option<Wish>,
    /// Without somebody, it goes into the app that was used before, as with the button.
    to: Option<Wish>,
}

/// What of the window is important for a sentence.
struct Now {
    seen: Seen,
    misses_a_place: bool,
    prints: bool,
}

/// Nothing if it is not about the picture.
fn meant(wish: &Wish, now: &Now) -> Option<Meant> {
    let seen = &now.seen;
    let texts = || std::iter::once(&wish.words).chain(&wish.english);
    let short = wish.short();
    if now.prints && short == Some(Short::Stop) {
        return Some(Meant::StopPrinting);
    }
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
    let said: Vec<Said> = texts().map(|text| understand(text, seen)).collect();
    let asks = said.contains(&Said::ForTheAi);
    let orders = said.into_iter().find_map(|said| match said {
        Said::Orders(orders) => Some(orders),
        Said::ForTheAi | Said::NotForTheEditor => None,
    });
    if let Some(orders) = orders {
        return Some(Meant::Orders(orders));
    }
    if let Some(sending) = sending(wish) {
        return Some(Meant::Send(sending));
    }
    asks.then(|| Meant::Ask(wish.clone()))
}

fn sending(wish: &Wish) -> Option<Sending> {
    let (own, english) = (sends(&wish.words), wish.english.as_deref().and_then(sends));
    let first = own.or(english)?;
    if first.before.is_empty() {
        return Some(Sending {
            before: None,
            to: first.to_somebody.then(|| wish.clone()),
        });
    }
    let part = |own: Option<&str>, english: Option<&str>| {
        let words = own.or(english).unwrap_or_default();
        Wish {
            words: words.into(),
            english: english.map(String::from),
            ..wish.clone()
        }
    };
    let of = |part: fn(&openctrl_core::editor::Sends) -> String| {
        (own.map(|it| part(&it)), english.map(|it| part(&it)))
    };
    let (before, before_in_english) = of(|it| it.before.into());
    let (words, words_in_english) = of(|it| it.words.into());
    Some(Sending {
        before: Some(part(before.as_deref(), before_in_english.as_deref())),
        to: first
            .to_somebody
            .then(|| part(words.as_deref(), words_in_english.as_deref())),
    })
}

/// The AI was asked about this picture, and the numbers that it knows mean these marks.
pub struct Asked {
    desk: Rc<OnDesk>,
    marks: Vec<MarkId>,
    /// Who gets the picture afterwards.
    sends: Option<Sending>,
}

impl Studio {
    /// Whether it was something for the picture in the editor, which is in front.
    pub(in crate::studio) fn editor_hears(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let is_meant = self.meant(wish, cx).is_some();
        if is_meant {
            self.editor.heard.push_back(wish.clone());
            self.hears_what_waits(cx);
        }
        is_meant
    }

    fn meant(&mut self, wish: &Wish, cx: &mut Context<Self>) -> Option<Meant> {
        let prints = self.editor.prints.strong_count() > 0;
        let now = self.in_window(cx, |photo, _, _| Now {
            seen: photo.seen(),
            misses_a_place: photo.misses_a_place(),
            prints,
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
            && let Some(wish) = self.editor.heard.pop_front()
        {
            // What was said together with taking the picture is about the picture, whatever it is.
            let meant = self.meant(&wish, cx).unwrap_or(Meant::Ask(wish));
            self.does(meant, cx);
        }
    }

    /// The next sentence may be about what is in it. The window says when it is there.
    fn waits_for_a_picture(&self, cx: &App) -> bool {
        let photo = self.editor.window.and_then(|it| it.read(cx).ok());
        photo.is_some_and(PhotoWindow::waits_for_a_picture)
    }

    fn does(&mut self, meant: Meant, cx: &mut Context<Self>) {
        self.editor.asked = None; // they go on with something else
        match meant {
            Meant::StopPrinting => {
                if let Some(signal) = self.editor.prints.upgrade() {
                    signal.stop();
                }
            }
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
            Meant::Ask(wish) => self.asks_the_ai(wish.words, None, cx),
        }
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
        let Some(before) = sending.before.take() else {
            self.gives(Vec::new(), Some(sending), Author::Person, cx);
            return;
        };
        match self.meant(&before, cx) {
            Some(Meant::Orders(orders)) => {
                self.gives(orders, Some(sending), Author::Person, cx);
            }
            _ => self.asks_the_ai(before.words, Some(sending), cx),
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

    fn asks_the_ai(&mut self, words: String, sends: Option<Sending>, cx: &mut Context<Self>) {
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
        self.editor.asked = Some(Asked { desk, marks, sends });
        self.engine.orders(&asked, self.show());
    }

    /// What the AI answered to the last words. It can only change the picture. Who gets it then, the person has said.
    pub(in crate::studio) fn editor_gets(&mut self, text: &str, cx: &mut Context<Self>) {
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
        Ok((answer(text, &seen)?, asked.sends))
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
            seen: Seen::default(),
            misses_a_place: false,
            prints: false,
        }
    }

    #[test]
    fn stop_is_for_the_printer_only_while_it_works() {
        let stop = Wish::from("stop");
        assert_eq!(meant(&stop, &now()), None);
        let prints = Now {
            prints: true,
            ..now()
        };
        assert_eq!(meant(&stop, &prints), Some(Meant::StopPrinting));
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

    #[test]
    fn sending_takes_the_words_of_the_person_and_their_english_apart() {
        let wish = Wish::from("hide the price and send it to Mara");
        let sending = sending(&wish).unwrap();
        assert_eq!(sending.before.unwrap().words, "hide the price");
        assert_eq!(sending.to.unwrap().words, "send it to Mara");
        assert_eq!(super::sending(&Wish::from("hide the price")), None);
    }
}
