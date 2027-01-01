//! What the person says, types or answers while the window for cutting is in front. Most of it `film::understand` knows, and the AI is
//! asked only for the rest. It hears the words, times and numbers, and never the video.

use crate::engine::{AboutVideo, AskedOfFilm};
use crate::studio::{InFront, Part, Studio};
use gpui::{App, Context};
use openctrl_core::Wish;
use openctrl_core::album::Id;
use openctrl_core::film::{By, Order, Said, Seen, Use, answer, understand};
use openctrl_picture::film::Done;

const GONE: &str = "The video is not open any more, so I changed nothing.";
const NOT_DONE: &str = "I could not do that";

/// The AI was asked about this video, as it was then. "Here" is where the person was when they spoke.
pub struct Asked {
    id: Id,
    seen: Seen,
}

impl Studio {
    /// Whether it was something for the video in the window, which is in front.
    pub(in crate::studio) fn cutting_hears(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let Some((id, seen)) = self.video_seen(cx) else {
            return false;
        };
        match said(wish, &seen) {
            Said::Orders(orders) => self.cutting_does(&orders, &seen, By::Person, cx),
            Said::ForTheAi => {
                let asked = AskedOfFilm {
                    words: wish.in_english().into(),
                    seen: seen.clone(),
                };
                self.cutting.asked = Some(Asked { id, seen });
                let show = self.show();
                self.engine.video(AboutVideo::Orders(asked), show);
            }
            Said::NotForTheVideo => return false,
        }
        true
    }

    /// Only the engine asks the AI, and brings the video into another app.
    pub(in crate::studio) fn cutting_needs_engine(&self, wish: &Wish, cx: &App) -> bool {
        let Some((_, seen)) = self.video_seen(cx) else {
            return false;
        };
        match said(wish, &seen) {
            Said::Orders(orders) => orders.contains(&Order::Use(Use::Insert)),
            Said::ForTheAi => true,
            Said::NotForTheVideo => false,
        }
    }

    /// What the AI answered. It may be anything.
    pub(in crate::studio) fn cutting_gets(&mut self, text: &str, cx: &mut Context<Self>) {
        let now = self.cutting.id.clone();
        let asked = self.cutting.asked.take();
        let Some(asked) = asked.filter(|asked| now.as_ref() == Some(&asked.id)) else {
            return self.regrets(NOT_DONE, GONE.into(), cx);
        };
        match answer(text, &asked.seen) {
            Ok(orders) => self.cutting_does(&orders, &asked.seen, By::Ai, cx),
            Err(why) => self.regrets(NOT_DONE, why, cx),
        }
    }

    /// The button below what was done last.
    pub(in crate::studio) fn cutting_takes_back(&mut self, cx: &mut Context<Self>) {
        if let Some((_, seen)) = self.video_seen(cx) {
            self.cutting_does(&[Order::Undo(1)], &seen, By::Person, cx);
        }
    }

    fn cutting_does(&mut self, orders: &[Order], seen: &Seen, by: By, cx: &mut Context<Self>) {
        let done = self.in_film_window(cx, |film, window, cx| {
            film.hear(orders, seen.here, by, window, cx)
        });
        match done {
            None => self.regrets(NOT_DONE, GONE.into(), cx),
            Some(Err(why)) => self.says(why.to_string()),
            Some(Ok(done)) => {
                let takes_back = matches!(orders, [Order::Undo(_) | Order::Redo(_)]);
                // The last one says it for all of them.
                let said = done.into_iter().rev().find_map(|done| match done {
                    Done::Changed(words) => Some((words, !takes_back)),
                    Done::Not(words) => Some((words, false)),
                    Done::Watch(_) | Done::Picture(_) | Done::ForTheApp(_) => None,
                });
                match said {
                    Some((words, true)) => self.offers(words, "Undo", Part::Cutting),
                    Some((words, false)) => self.says(words),
                    None => cx.emit(InFront), // the bar leaves, or it would wait for a line
                }
            }
        }
    }

    fn video_seen(&self, cx: &App) -> Option<(Id, Seen)> {
        let film = self.cutting.window?.read(cx).ok()?;
        Some((self.cutting.id.clone()?, film.seen()))
    }
}

/// As it was said, and then in English.
fn said(wish: &Wish, seen: &Seen) -> Said {
    let mut texts = std::iter::once(&wish.words).chain(&wish.english);
    let mut asks = false;
    let orders = texts.find_map(|text| match understand(text, seen) {
        Said::Orders(orders) => Some(orders),
        Said::ForTheAi => {
            asks = true;
            None
        }
        Said::NotForTheVideo => None,
    });
    match orders {
        Some(orders) => Said::Orders(orders),
        None if asks => Said::ForTheAi,
        None => Said::NotForTheVideo,
    }
}
