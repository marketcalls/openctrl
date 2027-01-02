//! What the person says, types or answers while the window for cutting is in front.
//!
//! [`meant`] decides what a sentence is, without doing anything. Most of it `film::understand` knows, and the AI is asked only for the
//! rest. It hears the words, times and numbers, and never the video. Whatever is not about the video goes the ordinary way.
//!
//! - One sentence after the other. Hiding something by its name needs what stands in the picture, and that takes a moment to read. What
//!   is said meanwhile waits for it, so "hide the address" and then "save it" saves nothing that shows the address.
//! - If one of them does not work, what waits for its turn is not done either: whoever said it counted on the one before.
//! - "Here" is where the person was when they began to speak, also if it is their turn later.

use crate::engine::{AboutVideo, AskedOfFilm};
use crate::film::FilmWindow;
use crate::studio::library::{Act, open_one};
use crate::studio::sending::{ASKS_LATER, Sending};
use crate::studio::{Films, InFront, Part, Studio};
use gpui::{App, Context};
use openctrl_core::Wish;
use openctrl_core::album::{self, Does, Id, Kind, Which};
use openctrl_core::film::{
    By, Changes, Millis, Order, Said, Seen, Use, answer, is_only_for_a_video, understand,
};
use openctrl_core::indian::library;
use openctrl_core::short::Short;
use openctrl_core::spoken::plain_words;
use openctrl_picture::Thing;
use openctrl_picture::film::{Done, NotDone};
use std::collections::VecDeque;

const GONE: &str = "The video is not open any more, so I changed nothing.";
const NOT_DONE: &str = "I could not do that";
const OTHER_VIDEO: &str = "The video has changed in the meantime. Say it once more.";
pub(super) const NOR_THE_REST: &str = "So I did nothing of what you said after that.";

/// What a sentence is for the video.
#[derive(Debug, PartialEq)]
enum Meant {
    Orders(Vec<Order>),
    Send(Sending),
    /// Something that the library does, and here it is about the video that is open.
    InLibrary(Act),
    /// Only an AI can know what to do.
    Ask(Wish),
}

/// What was said and is not done yet.
#[derive(Default)]
pub struct Hearing {
    waits: VecDeque<Heard>,
    /// A picture is being read for the one before these.
    reads: bool,
    /// Counts up when nobody wants to know any more what is in it.
    turn: usize,
    asked: Option<Asked>,
}

struct Heard {
    wish: Wish,
    here: Millis,
}

/// The AI was asked about this video, as it was then. "Here" is where the person was when they spoke.
struct Asked {
    id: Id,
    seen: Seen,
    changes: Changes,
    /// Who gets it after that.
    sends: Option<Sending>,
}

/// The finished pictures that orders are about, with what stands in them.
type Pictures = Vec<(Millis, Vec<Thing>)>;

impl Hearing {
    /// The video is not open any more, or another one is.
    pub fn forgets(&mut self) {
        self.turn += 1;
        *self = Hearing {
            turn: self.turn,
            ..Hearing::default()
        };
    }

    fn is_busy(&self) -> bool {
        self.reads || !self.waits.is_empty()
    }
}

/// Nothing if it is not about the video.
fn meant(wish: &Wish, seen: &Seen) -> Option<Meant> {
    let texts = || std::iter::once(&wish.words).chain(&wish.english);
    // In Hindi and in Tamil, "close" alone is for this window, and elsewhere it needs the name of an app.
    const OF_WINDOW: [&str; 3] = ["close it", "save it", "select nothing"];
    let of_window = texts().filter_map(|text| library::in_english(text));
    let of_window = of_window.filter(|it| OF_WINDOW.contains(&it.as_str()));
    let all = texts().cloned().chain(of_window);
    let said: Vec<Said> = all.map(|text| understand(&text, seen)).collect();
    let asks = said.contains(&Said::ForTheAi);
    let orders = said.into_iter().find_map(|said| match said {
        Said::Orders(orders) => Some(orders),
        Said::ForTheAi | Said::NotForTheVideo => None,
    });
    if let Some(orders) = orders {
        return Some(Meant::Orders(orders));
    }
    if let Some(act) = texts().find_map(|text| for_the_library(text)) {
        return Some(Meant::InLibrary(act));
    }
    if let Some(sending) = Sending::of_video(wish) {
        return Some(Meant::Send(sending));
    }
    asks.then(|| Meant::Ask(wish.clone()))
}

/// "Delete this video", "add the word tax to it". Only if it is about the one that is open: "delete my last video" says which one, and
/// is understood wherever somebody is.
fn for_the_library(text: &str) -> Option<Act> {
    if let Some(act) = open_one::notes_a_word(text) {
        return Some(act);
    }
    let find = album::read(text).filter(|find| find.only_here)?;
    // "Delete it" may be about a part of it, and then the whole video would be gone.
    let is_named = match &find.does {
        Does::Delete(Which::Found(search)) => search.kind == Some(Kind::Video),
        Does::Delete(_) => plain_words(text)
            .iter()
            .any(|word| ["video", "recording", "film"].contains(&word.as_str())),
        _ => true,
    };
    open_one::can_do(find.does).filter(|_| is_named)
}

impl Studio {
    /// Whether it was something for the video in the window, which is in front.
    pub(in crate::studio) fn cutting_hears(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let Some(seen) = self.video_seen(cx) else {
            return false;
        };
        if wish.short() == Some(Short::Stop) && self.savings.is_any() && !self.was_playing(cx) {
            return false; // it is for the file that is being made
        }
        let is_meant = meant(wish, &seen).is_some();
        if is_meant {
            self.cutting.hearing.waits.push_back(Heard {
                wish: wish.clone(),
                here: seen.here,
            });
            self.cutting_hears_what_waits(cx);
        }
        is_meant
    }

    /// Whether it makes the video silent that plays in the window in front.
    pub(in crate::studio) fn is_pause_of_video(&self, wish: &Wish, cx: &mut App) -> bool {
        let is_pause = |seen: Seen| meant(wish, &seen) == Some(Meant::Orders(vec![Order::Pause]));
        wish.short() == Some(Short::Wait)
            && self.was_playing(cx)
            && self.in_use(cx) == Some(Part::Cutting)
            && self.video_seen(cx).is_some_and(is_pause)
    }

    /// Only the engine asks the AI. What it brings into another app waits for the task, see `sending.rs`.
    pub(in crate::studio) fn cutting_needs_engine(&self, wish: &Wish, cx: &App) -> bool {
        let meant = self.video_seen(cx).and_then(|seen| meant(wish, &seen));
        matches!(meant, Some(Meant::Ask(_)))
    }

    /// Whether it is something that counts although the video may have said it. All of this can be taken back, or said once more, and
    /// nobody else gets anything.
    pub(super) fn cutting_may_do(&self, wish: &Wish, cx: &App) -> bool {
        let seen = self.video_seen(cx);
        match seen.and_then(|seen| meant(wish, &seen)) {
            Some(Meant::Orders(orders)) => !orders.contains(&Order::Use(Use::Insert)),
            Some(Meant::Send(_) | Meant::InLibrary(_) | Meant::Ask(_)) | None => false,
        }
    }

    /// Whether only a video can be meant, so that it is for this window although another one is in front.
    pub(in crate::studio) fn cutting_alone_can(&self, wish: &Wish, cx: &App) -> bool {
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        let seen = self.video_seen(cx);
        seen.is_some_and(|seen| texts.any(|text| is_only_for_a_video(text, &seen)))
    }

    /// Something that was said has not happened yet.
    pub(in crate::studio) fn cutting_goes_on(&self) -> bool {
        self.cutting.hearing.is_busy()
    }

    /// None of that happens any more.
    pub(in crate::studio) fn cutting_forgets_the_rest(&mut self) {
        self.cutting.hearing.forgets();
    }

    fn cutting_hears_what_waits(&mut self, cx: &mut Context<Self>) {
        while !self.cutting.hearing.reads
            && let Some(Heard { wish, here }) = self.cutting.hearing.waits.pop_front()
        {
            let Some(mut seen) = self.video_seen(cx) else {
                return self.cutting.hearing.waits.clear();
            };
            seen.here = here;
            // The video is another one than when they said it, so it can mean something else by now.
            match meant(&wish, &seen).unwrap_or(Meant::Ask(wish)) {
                Meant::Orders(orders) => self.cutting_does(orders, None, By::Person, here, cx),
                Meant::Send(sending) => self.cutting_does_and_sends(sending, seen, cx),
                Meant::InLibrary(act) => {
                    if let Some(id) = self.cutting.id.clone() {
                        self.library_does_with(act, id, cx);
                    }
                }
                Meant::Ask(wish) => self.asks_about_video(wish, None, seen, cx),
            }
        }
    }

    fn cutting_does_and_sends(&mut self, mut sending: Sending, seen: Seen, cx: &mut Context<Self>) {
        let here = seen.here;
        match sending.before.take() {
            None => self.cutting_does(Vec::new(), Some(sending), By::Person, here, cx),
            Some(before) => match meant(&before, &seen) {
                Some(Meant::Orders(orders)) => {
                    self.cutting_does(orders, Some(sending), By::Person, here, cx);
                }
                _ => self.asks_about_video(before, Some(sending), seen, cx),
            },
        }
    }

    fn asks_about_video(
        &mut self,
        wish: Wish,
        sends: Option<Sending>,
        seen: Seen,
        cx: &mut Context<Self>,
    ) {
        let (way, id) = (self.leaving.begins(), self.cutting.id.clone());
        self.after_the_task(ASKS_LATER, way, cx, move |this, cx| {
            match this.video_seen(cx).filter(|_| this.cutting.id == id) {
                Some(now) => {
                    let here = seen.here;
                    this.asks_about_it(&wish, sends, Seen { here, ..now }, cx);
                }
                None => this.regrets(NOT_DONE, GONE.into(), cx),
            }
        });
    }

    fn asks_about_it(
        &mut self,
        wish: &Wish,
        sends: Option<Sending>,
        seen: Seen,
        cx: &mut Context<Self>,
    ) {
        let changes = self.in_film_window(cx, |film, _, _| film.changes().clone());
        let (Some(id), Some(changes)) = (self.cutting.id.clone(), changes) else {
            return;
        };
        let asked = AskedOfFilm {
            words: wish.in_english().into(),
            seen: seen.clone(),
        };
        self.cutting.hearing.asked = Some(Asked {
            id,
            seen,
            changes,
            sends,
        });
        let show = self.show();
        self.engine.video(AboutVideo::Orders(asked), show);
    }

    /// What the AI answered. It may be anything, but it can only change the video. Who gets it then, the person has said.
    pub(in crate::studio) fn cutting_gets(&mut self, text: &str, cx: &mut Context<Self>) {
        let asked = self.cutting.hearing.asked.take();
        let asked = asked.filter(|asked| self.cutting.id.as_ref() == Some(&asked.id));
        let now = self.in_film_window(cx, |film, _, _| film.changes().clone());
        let (Some(asked), Some(now)) = (asked, now) else {
            return self.regrets(NOT_DONE, GONE.into(), cx);
        };
        if now != asked.changes {
            return self.regrets(NOT_DONE, OTHER_VIDEO.into(), cx);
        }
        match answer(text, &asked.seen) {
            Ok(orders) => self.cutting_does(orders, asked.sends, By::Ai, asked.seen.here, cx),
            Err(why) => self.regrets(NOT_DONE, why, cx),
        }
    }

    pub(super) fn takes_back_last_cut(&mut self, cx: &mut Context<Self>) {
        match self.video_seen(cx) {
            Some(seen) => {
                self.cutting_does(vec![Order::Undo(1)], None, By::Person, seen.here, cx);
            }
            None => self.regrets(NOT_DONE, GONE.into(), cx),
        }
    }

    /// Carries them out, all or nothing, after the pictures are read that they need. Somebody gets the video only if all of it worked.
    fn cutting_does(
        &mut self,
        orders: Vec<Order>,
        sends: Option<Sending>,
        by: By,
        here: Millis,
        cx: &mut Context<Self>,
    ) {
        let about = self.in_film_window(cx, |film, _, _| {
            (film.has_to_read(&orders, here), film.changes().clone())
        });
        let (Some((pictures, changes)), Some(id)) = (about, self.cutting.id.clone()) else {
            return self.regrets(NOT_DONE, GONE.into(), cx);
        };
        if pictures.is_empty() {
            return self.cutting_carries_out(&orders, Vec::new(), sends, by, here, cx);
        }
        let read = move |films: &dyn Films| {
            let pictures = pictures.into_iter();
            let read = pictures.map(|at| Ok((at, films.read(&id, &changes, at)?)));
            read.collect::<Result<Pictures, String>>()
        };
        let read = self.ask_films(read, cx);
        self.cutting.hearing.reads = true;
        let turn = self.cutting.hearing.turn;
        cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                if this.cutting.hearing.turn != turn {
                    return;
                }
                this.cutting.hearing.reads = false;
                match read {
                    Ok(read) => this.cutting_carries_out(&orders, read, sends, by, here, cx),
                    Err(why) => this.cutting_regrets(why, cx),
                }
                this.cutting_hears_what_waits(cx);
            });
        })
        .detach();
    }

    fn cutting_carries_out(
        &mut self,
        orders: &[Order],
        read: Pictures,
        sends: Option<Sending>,
        by: By,
        here: Millis,
        cx: &mut Context<Self>,
    ) {
        self.cutting.closes_by_word = orders.contains(&Order::Use(Use::Close));
        let done = self.in_film_window(cx, |film, window, cx| {
            for (at, things) in read {
                film.sees_at(at, things);
            }
            film.hear(orders, here, by, window, cx)
        });
        match (done, sends, self.cutting.id.clone()) {
            (None, ..) => self.cutting_regrets(GONE.into(), cx),
            (Some(Err(why)), ..) => self.cutting_says_no(&why, cx),
            (Some(Ok(_)), Some(sends), Some(id)) => self.hands_over_video(sends.to, id, cx),
            (Some(Ok(done)), ..) => self.cutting_tells(&done, orders, cx),
        }
    }

    /// The person hears in one line what became of their sentence, or the bar leaves.
    fn cutting_tells(&mut self, done: &[Done], orders: &[Order], cx: &mut Context<Self>) {
        // The last one says it for all of them.
        let said = done.iter().rev().find_map(|done| match done {
            Done::Changed(words) => Some((words, true)),
            Done::Not(words) => Some((words, false)),
            Done::Watch(_) | Done::Picture(_) | Done::ForTheApp(_) => None,
        });
        let takes_back = matches!(orders, [Order::Undo(_) | Order::Redo(_)]);
        let app_tells = |done: &Done| matches!(done, Done::Picture(_) | Done::ForTheApp(_));
        match said {
            _ if done.iter().any(app_tells) => {} // what comes of that says more than what was changed before
            Some((words, true)) if !takes_back => self.offers(words, "Undo", Part::Cutting, cx),
            Some((words, _)) => self.says(words, cx),
            None => cx.emit(InFront), // the bar leaves, or it would wait for a line
        }
    }

    fn cutting_says_no(&mut self, why: &NotDone, cx: &mut Context<Self>) {
        let why = why.to_string();
        if self.cutting.hearing.waits.is_empty() {
            return self.says(why, cx);
        }
        self.cutting_regrets(why, cx);
    }

    fn cutting_regrets(&mut self, why: String, cx: &mut Context<Self>) {
        let waited = std::mem::take(&mut self.cutting.hearing.waits);
        let why = match waited.is_empty() {
            true => why,
            false => format!("{why}\n{NOR_THE_REST}"),
        };
        self.regrets(NOT_DONE, why, cx);
    }

    fn was_playing(&self, cx: &App) -> bool {
        let film = self.cutting.window.and_then(|it| it.read(cx).ok());
        film.is_some_and(FilmWindow::was_playing)
    }

    fn video_seen(&self, cx: &App) -> Option<Seen> {
        let film = self.cutting.window?.read(cx).ok()?;
        Some(film.seen())
    }
}
