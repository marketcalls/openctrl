//! "Send it to Mara" and "insert it", said about a picture or a video in its window or in the library. A picture is drawn before the engine
//! gets it, and a video is only written down: the engine makes the file of it, which can take minutes, and says how far it is.

use super::Studio;
use crate::engine::AboutVideo;
use gpui::Context;
use openctrl_core::Wish;
use openctrl_core::album::{Id, Kind};
use openctrl_core::editor::{Sends, sends};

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
                Ok(()) => {
                    let show = this.show();
                    let what = match to {
                        Some(wish) => AboutVideo::Send(wish, id),
                        None => AboutVideo::Insert(id),
                    };
                    this.engine.video(what, show);
                }
                Err(why) => this.regrets(failed, why, cx),
            });
        })
        .detach();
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
