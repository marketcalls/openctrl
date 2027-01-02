//! What openctrl does about the sound of its own player. The ears have to know when it plays, because the microphone hears it as well. They
//! leave it out as well as they can, and tell at once when somebody else speaks. Then it becomes silent, so that the rest of the sentence is
//! heard.
//!
//! They can be wrong, and a video can say "openctrl, delete it". So not everything counts that was said beside it:
//!
//! - After a noise it goes on.
//! - What the window does by itself counts at once. Undo takes it back.
//! - Everything else has to be said once more. Nothing plays any more by then, so that is surely the person.
//! - If the ears were wrong twice in a row, it stops only for what counts, or the person could never watch this video.

use super::Studio;
use crate::film::FilmWindow;
use crate::voice::Spoke;
use gpui::{Context, EventEmitter, WindowHandle};
use openctrl_core::film::{Millis, makes_silent};
use openctrl_core::short::Short;
use std::time::{Duration, Instant};

pub const SAY_AGAIN: &str = "That may have been the video. Say it once more.";

/// The player says nothing when it comes to the end of the video.
const LOOK_AGAIN: Duration = Duration::from_millis(200);
/// Two words that began so close to each other are the same one, if it was played from there, and the video says it.
const SAME_WORD: u64 = 700;
const OFTEN_WRONG: u32 = 2;

/// Whether the own player of openctrl plays from now on, for the ears.
pub struct Plays(pub bool);

impl EventEmitter<Plays> for Studio {}

/// What is left to do for the bar.
#[derive(Debug, PartialEq, Eq)]
pub enum Beside {
    Done,
    /// It is for whatever else goes on as well.
    Stop,
    /// Somebody said something, and it does not count.
    Unclear,
}

#[derive(Default)]
pub(super) struct Aloud {
    plays: bool,
    /// The moment of the recording from which it plays.
    from: Millis,
    /// And the one at which a word made it silent.
    silent_at: Option<Millis>,
    /// Somebody speaks, and the ears tell later what it was.
    speaks: bool,
    /// So often in a row it stopped for nothing.
    in_vain: u32,
}

impl Studio {
    /// The ears heard somebody else than the video since then, while it played.
    pub fn speaks_beside(&mut self, since: Instant, cx: &mut Context<Self>) {
        self.cutting.aloud.speaks = true;
        if self.cutting.aloud.in_vain < OFTEN_WRONG {
            self.cutting_listens(since, cx);
        }
    }

    /// And this is what they said.
    pub fn spoke_beside(&mut self, spoke: &Spoke, cx: &mut Context<Self>) -> Beside {
        self.forgets_who_speaks();
        let Spoke { wish, by_name, .. } = spoke;
        let has_words = !wish.words.trim().is_empty();
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        let only_silences = match has_words {
            true => texts.any(|text| makes_silent(text)),
            false => *by_name,
        };
        let counts = only_silences || self.cutting_may_do(wish, cx);
        if !counts {
            let was_often_wrong = self.cutting.aloud.in_vain >= OFTEN_WRONG;
            self.cutting.aloud.in_vain += 1;
            if !has_words || was_often_wrong {
                self.in_film_window(cx, |film, _, cx| film.goes_on(cx));
                return Beside::Done;
            }
            self.cutting_listens_no_more(cx);
            return Beside::Unclear;
        }
        self.cutting.aloud.in_vain = 0;
        if only_silences {
            let is_heard = self.is_made_silent(spoke.since, cx);
            return match is_heard && wish.short() == Some(Short::Stop) {
                true => Beside::Stop,
                false => Beside::Done,
            };
        }
        self.cutting_listens(spoke.since, cx);
        self.cutting_hears(wish, cx);
        self.cutting_listens_no_more(cx);
        Beside::Done
    }

    /// Somebody said "stop", "here" or the name of openctrl then. That may have been the video, and if it played from there and says so at
    /// the same moment once more, it was. Then this is false, and the word counts for nothing: the video could never go on there.
    pub fn is_made_silent(&mut self, since: Instant, cx: &mut Context<Self>) -> bool {
        self.cutting_listens(since, cx);
        let heard = self.in_film_window(cx, |film, _, _| film.was_playing().then(|| film.here()));
        if let Some(at) = heard.flatten() {
            let Aloud { from, .. } = self.cutting.aloud;
            let before = self.cutting.aloud.silent_at.replace(at);
            let is_close = |it: Millis| it.0.abs_diff(at.0) <= SAME_WORD;
            if before.is_some_and(is_close) && is_close(from) {
                self.in_film_window(cx, |film, _, cx| film.goes_on(cx));
                return false;
            }
        }
        self.cutting_listens_no_more(cx);
        true
    }

    /// Whether the ears have not told yet what somebody says beside the video.
    pub(in crate::studio) fn waits_for_the_rest(&self) -> bool {
        self.cutting.aloud.speaks
    }

    pub(in crate::studio) fn forgets_who_speaks(&mut self) {
        self.cutting.aloud.speaks = false;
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
        (self.cutting.aloud.silent_at, self.cutting.aloud.in_vain) = (None, 0);
        self.may_play(cx);
    }

    fn may_play(&mut self, cx: &mut Context<Self>) {
        let film = self.cutting.window.and_then(|it| it.read(cx).ok());
        let now = film.filter(|film| film.plays()).map(|film| film.here());
        if std::mem::replace(&mut self.cutting.aloud.plays, now.is_some()) == now.is_some() {
            return;
        }
        cx.emit(Plays(now.is_some()));
        let Some(from) = now else { return };
        self.cutting.aloud.from = from;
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
