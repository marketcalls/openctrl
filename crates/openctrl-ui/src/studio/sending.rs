//! "Send it to Mara" and "insert it", said about a picture or a video in its window or in the library. A picture is drawn before the engine
//! gets it, and a video is only written down: the engine makes the file of it, which can take minutes, and says how far it is.

use super::{Finished, Studio};
use crate::engine::AboutVideo;
use crate::on_its_way::OnItsWay;
use gpui::Context;
use openctrl_core::Wish;
use openctrl_core::album::{Id, Kind};
use openctrl_core::editor::{Sends, sends, sends_video};

/// The engine can only ask the AI when nothing else runs there.
pub(super) const ASKS_LATER: &str = "I do that when this is done";

/// Who gets the picture, and what has to be done to it before.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sending {
    pub before: Option<Wish>,
    /// Without somebody, it goes into the app that was used before, as with the button.
    pub to: Option<Wish>,
}

impl Sending {
    /// Nothing if nobody should get it.
    pub fn read(wish: &Wish) -> Option<Sending> {
        Sending::read_with(wish, sends)
    }

    /// Also "send the video to Mara", which means nothing for a picture.
    pub fn of_video(wish: &Wish) -> Option<Sending> {
        Sending::read_with(wish, sends_video)
    }

    fn read_with(wish: &Wish, sends: fn(&str) -> Option<Sends>) -> Option<Sending> {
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
        let of =
            |part: fn(&Sends) -> String| (own.map(|it| part(&it)), english.map(|it| part(&it)));
        let (before, before_in_english) = of(|it| it.before.into());
        let (words, words_in_english) = of(|it| it.words.into());
        Some(Sending {
            before: Some(part(before.as_deref(), before_in_english.as_deref())),
            to: first
                .to_somebody
                .then(|| part(words.as_deref(), words_in_english.as_deref())),
        })
    }
}

impl Studio {
    /// Without somebody, the video goes into the app that was used before.
    pub(super) fn hands_over_video(&mut self, to: Option<Wish>, id: Id, cx: &mut Context<Self>) {
        let failed = match to {
            Some(_) => "I could not send the video",
            None => "I could not insert the video",
        };
        if to.is_none() {
            self.inserted = Some((id.clone(), Kind::Video));
        }
        let way = self.leaving.begins();
        let goes = self.ask_films_as_left(&id, |_| Ok(()), cx);
        cx.spawn(async move |this, cx| {
            let goes = goes.await;
            let _ = this.update(cx, |this, cx| match goes {
                _ if way.is_stopped() => {} // the person heard that already
                // The engine says what came of it.
                Ok(()) => this.goes_out(Goes::Video(id), to, way, cx),
                Err(why) => this.regrets(failed, why, cx),
            });
        })
        .detach();
    }
}

/// "Put it on slide 2": nobody gets it.
fn is_for_slides(wish: &Wish) -> bool {
    let mut texts = std::iter::once(&wish.words).chain(&wish.english);
    texts.any(|text| {
        let sent = sends(text).or_else(|| sends_video(text));
        sent.is_some_and(|it| it.for_slides)
    })
}

/// What goes into another app.
pub(super) enum Goes {
    Picture(Finished),
    Video(Id),
}

impl Studio {
    /// To the engine, which goes on with it there: to somebody, or into the app that was used before.
    pub(super) fn goes_out(
        &mut self,
        what: Goes,
        to: Option<Wish>,
        way: OnItsWay,
        cx: &mut Context<Self>,
    ) {
        let says = match &to {
            Some(wish) if is_for_slides(wish) => ASKS_LATER,
            Some(_) => "I send it when this is done",
            None => "I insert it when this is done",
        };
        self.after_the_task(says, way, cx, |this, _| {
            let show = this.show();
            match (what, to) {
                (Goes::Picture(picture), Some(wish)) => this.engine.send(&wish, &picture, show),
                (Goes::Picture(picture), None) => this.engine.insert(&picture, show),
                (Goes::Video(id), Some(wish)) => {
                    this.engine.video(AboutVideo::Send(wish, id), show);
                }
                (Goes::Video(id), None) => this.engine.video(AboutVideo::Insert(id), show),
            }
        });
    }

    /// For what only the engine can do: it does one thing at a time, and whatever it begins would end its task. So this waits for that,
    /// also if the person has clicked. "Stop" takes it back meanwhile.
    pub(super) fn after_the_task(
        &mut self,
        says: &str,
        way: OnItsWay,
        cx: &mut Context<Self>,
        does: impl FnOnce(&mut Studio, &mut Context<Studio>) + 'static,
    ) {
        if !self.engine.is_working() {
            return does(self, cx);
        }
        self.says_beside_task(says, cx);
        self.orders_when_no_task_runs(cx, move |this, cx| {
            if !way.is_stopped() {
                this.fault_comes_back();
                does(this, cx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sending_takes_the_words_of_the_person_and_their_english_apart() {
        let wish = Wish::from("hide the price and send it to Mara");
        let sending = Sending::read(&wish).unwrap();
        assert_eq!(sending.before.unwrap().words, "hide the price");
        assert_eq!(sending.to.unwrap().words, "send it to Mara");
        assert_eq!(Sending::read(&Wish::from("hide the price")), None);
    }
}
