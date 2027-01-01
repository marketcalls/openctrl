//! What openctrl does about the sound of its own player. The microphone hears it as well, so the ears have to know when it plays: then
//! only a few words count, and all they do is to make it silent.

use super::Studio;
use crate::film::FilmWindow;
use gpui::{Context, EventEmitter, WindowHandle};
use openctrl_core::film::Millis;
use std::time::{Duration, Instant};

/// The player says nothing when it comes to the end of the video.
const LOOK_AGAIN: Duration = Duration::from_millis(200);
/// Two words that began so close to each other are the same one, and the video says it.
const SAME_WORD: u64 = 700;

/// Whether the own player of openctrl plays from now on, for the ears.
pub struct Plays(pub bool);

impl EventEmitter<Plays> for Studio {}

#[derive(Default)]
pub(super) struct Aloud {
    plays: bool,
    /// The moment of the video at which a word made it silent.
    silent_at: Option<Millis>,
}

impl Studio {
    /// Somebody said "stop", "here" or the name of openctrl then. While the player plays, that may have been the video, and if it says so
    /// at the same moment once more, it was. Then this is false, and the word counts for nothing: the video could never go on there.
    pub fn is_made_silent(&mut self, since: Instant, cx: &mut Context<Self>) -> bool {
        let at = self.in_film_window(cx, |film, _, _| film.was_at(since));
        let Some(at) = at.flatten() else {
            return true;
        };
        let before = self.cutting.aloud.silent_at.replace(at);
        if before.is_some_and(|before| before.0.abs_diff(at.0) <= SAME_WORD) {
            return false;
        }
        self.cutting_listens(since, cx);
        self.cutting_listens_no_more(cx);
        true
    }

    /// Whether the own player makes a sound right now.
    pub fn plays(&self) -> bool {
        self.cutting.aloud.plays
    }

    /// From now on the ears hear when this window plays something.
    pub(super) fn tells_when_it_plays(
        &mut self,
        window: WindowHandle<FilmWindow>,
        cx: &mut Context<Self>,
    ) {
        if let Ok(film) = window.entity(cx) {
            cx.observe(&film, |this, _, cx| this.may_play(cx)).detach();
        }
        self.may_play(cx);
    }

    pub(super) fn another_video_may_play(&mut self, cx: &mut Context<Self>) {
        self.cutting.aloud.silent_at = None;
        self.may_play(cx);
    }

    fn may_play(&mut self, cx: &mut Context<Self>) {
        let film = self.cutting.window.and_then(|it| it.read(cx).ok());
        let now = film.is_some_and(FilmWindow::plays);
        if std::mem::replace(&mut self.cutting.aloud.plays, now) == now {
            return;
        }
        cx.emit(Plays(now));
        if !now {
            return;
        }
        cx.spawn(async move |this, cx| {
            let plays = |this: &mut Studio, cx: &mut Context<Studio>| {
                this.may_play(cx);
                this.cutting.aloud.plays
            };
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                if !this.update(cx, plays).unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }
}
