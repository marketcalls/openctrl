//! The window for cutting a video. It plays it, shows its timeline, takes the mouse and the keyboard, and hears orders. Whatever
//! changes the video is an [`Order`] for the [`Cutter`] in `openctrl-picture`, so a button, a key and a sentence always do the same.
//!
//! What this part may rely on:
//!
//! - It gets a [`ToCut`] with everything open: the [`Player`], the [`Strip`] of the timeline, and what was changed before. Both are
//!   made by the app and say nothing of files or of a system, so a test brings its own, see `tests.rs`.
//! - [`Host`] is the app around it. Each call returns at once.
//! - `editors.rs` has the title bar, the tools, the rows of the settings, the sliders and the last pictures, as the editor for
//!   pictures shows them. How that one is divided is the pattern for this folder, see `photo.rs`.
//! - [`Cutter::finished`] and [`Cutter::in_recording`] are the only way between the time of the recording, which all orders mean, and
//!   the time that stands under the picture.
//!
//! What the others rely on:
//!
//! - Every change goes to [`Host::keep`] before anything is made of the video.
//! - Whoever takes the folder of the recording away calls [`FilmWindow::lets_go`] before, and waits for what comes back.
//! - The sound stops as soon as the person begins to speak, and "here" in their words is where the word began: [`speaks_since`] and
//!   [`speaks_no_more`] say when.
//! - Nothing from outside shows a picture that was made before something was hidden. So no finished picture is kept here either.
//!
//! [`speaks_since`]: FilmWindow::speaks_since
//! [`speaks_no_more`]: FilmWindow::speaks_no_more

mod host;
mod reading;
#[cfg(test)]
pub mod tests;

pub use host::{Files, Frame, Host, HowLarge, Player, Read, Strip, StripNow, ToCut};

use crate::editors::{self, Small, State, drop_all, small_pictures};
use crate::home::{Changed, Preferences};
use crate::theme::Theme;
use crate::window_bar;
use futures::channel::oneshot;
use gpui::{
    App, AppContext, ClickEvent, Context, DisplayId, Entity, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, Subscription, Task,
    Window, WindowHandle, div,
};
use openctrl_core::film::{By, Millis, Order, Seen, Use};
use openctrl_picture::film::{Cutter, Done, NotDone, Watch};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub struct FilmWindow {
    cutter: Cutter,
    name: String,
    taken: [i32; 6],
    /// Nothing once they were let go, because the recording goes away.
    files: Option<Files>,
    /// How fast it plays. 1 is as usual.
    speed: f32,
    /// The person speaks.
    began: Option<Began>,
    /// What can be read in the picture that stands still now.
    reads: Option<Task<()>>,
    host: Rc<dyn Host>,
    preferences: Entity<Preferences>,
    theme: Theme,
    state: State,
    last: Vec<Small>,
    focus: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

/// Where the person was when they began to speak. This is "here" for what they say.
struct Began {
    since: Instant,
    /// In the finished video.
    at: Millis,
    played: bool,
}

/// Opens the window with this video, on this display or else on the first one.
pub fn open(
    film: ToCut,
    host: Rc<dyn Host>,
    preferences: Entity<Preferences>,
    display: Option<DisplayId>,
    cx: &mut App,
) -> Task<gpui::Result<WindowHandle<FilmWindow>>> {
    let options = window_bar::options("openctrl video", display, cx);
    cx.open_window(options, move |window, cx| {
        cx.new(|cx| FilmWindow::new(film, host, preferences, window, cx))
    })
}

impl FilmWindow {
    fn new(
        film: ToCut,
        host: Rc<dyn Host>,
        preferences: Entity<Preferences>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> FilmWindow {
        let theme = preferences.read(cx).theme(window);
        let focus = cx.focus_handle().tab_stop(true);
        window.focus(&focus, cx);
        let subscriptions = vec![
            cx.subscribe_in(&preferences, window, |this, _, _: &Changed, window, cx| {
                this.follow(window, cx);
            }),
            cx.observe_window_appearance(window, |this, window, cx| this.follow(window, cx)),
            cx.on_release(|this, cx| {
                drop_all(&mut this.last, cx);
                if let Some(files) = this.files.take() {
                    this.host.closed(files);
                }
            }),
        ];
        let last = small_pictures(host.last_pictures());
        let mut it = FilmWindow {
            cutter: Cutter::new(film.recorded, film.changes, film.steps),
            name: film.name,
            taken: film.taken,
            files: Some(Files {
                player: film.player,
                strip: film.strip,
            }),
            speed: 1.0,
            began: None,
            reads: None,
            host,
            preferences,
            theme,
            state: State::default(),
            last,
            focus,
            _subscriptions: subscriptions,
        };
        it.looks(cx);
        it
    }

    /// Another video in the same window. The app gets the files of the one before as if its window was closed.
    pub fn show(&mut self, film: ToCut, host: Rc<dyn Host>, cx: &mut Context<Self>) {
        let files = Files {
            player: film.player,
            strip: film.strip,
        };
        if let Some(before) = self.files.replace(files) {
            self.host.closed(before);
        }
        self.cutter = Cutter::new(film.recorded, film.changes, film.steps);
        (self.name, self.taken) = (film.name, film.taken);
        self.host = host;
        (self.speed, self.began) = (1.0, None);
        self.state = State::default();
        self.looks(cx);
        self.look_again(cx);
    }

    /// The library has changed.
    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        drop_all(&mut self.last, cx);
        self.last = small_pictures(self.host.last_pictures());
        cx.notify();
    }

    /// For [`film::understand`](openctrl_core::film::understand), and for the AI that hears what this does not understand. It has
    /// nothing but times and numbers.
    pub fn seen(&self) -> Seen {
        let plays = self.files.as_ref().is_some_and(|it| it.player.plays());
        self.cutter.seen(self.here(), plays)
    }

    /// Carries out what the person said or an AI answered, all of it or nothing. `here` is that of the [`seen`](FilmWindow::seen) with
    /// which the words were understood. What comes back is for the line of the bar. Only a "close it" ends the window.
    pub fn hear(
        &mut self,
        orders: &[Order],
        here: Millis,
        by: By,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Vec<Done>, NotDone> {
        let done = self.cutter.carry_out_all(orders, here, by)?;
        self.began = None;
        if !self.cutter.is_kept() {
            self.changed(cx);
        }
        for done in &done {
            match done {
                Done::Watch(watch) => self.watch(*watch),
                Done::Picture(at) => self.host.as_picture(*at, self.answered(cx)),
                Done::ForTheApp(Use::Close) => window.remove_window(),
                Done::ForTheApp(what) => self.host.use_it(what.clone(), self.answered(cx)),
                Done::Changed(_) | Done::Not(_) => {}
            }
        }
        self.looks(cx);
        cx.notify();
        Ok(done)
    }

    /// The person began to speak then, and the next words are about what they saw at that moment. So it makes no sound any more, and goes
    /// back to there. If it is called again with an earlier time, somebody knows it better.
    pub fn speaks_since(&mut self, began: Instant, cx: &mut Context<Self>) {
        let Some(files) = &mut self.files else { return };
        let back = |at: Millis, by: Duration| {
            Millis(at.0.saturating_sub(Millis::from(by.mul_f32(self.speed)).0))
        };
        match &mut self.began {
            Some(before) if began < before.since => {
                if before.played {
                    before.at = back(before.at, before.since - began);
                }
                before.since = began;
            }
            Some(_) => return,
            None => {
                let played = files.player.plays();
                let (now, _) = files.player.finished();
                let at = match played {
                    true => back(now, began.elapsed()),
                    false => now,
                };
                files.player.pause();
                self.began = Some(Began {
                    since: began,
                    at,
                    played,
                });
            }
        }
        if let Some(Began {
            at, played: true, ..
        }) = self.began
        {
            files.player.go_to(self.cutter.in_recording(at));
            self.looks(cx);
            cx.notify();
        }
    }

    /// What they said is carried out, or it was for somebody else, or nothing but a noise. It plays on only when they say so.
    pub fn speaks_no_more(&mut self, cx: &mut Context<Self>) {
        if self.began.take().is_some() {
            cx.notify();
        }
    }

    pub fn plays(&self) -> bool {
        self.files.as_ref().is_some_and(|it| it.player.plays())
    }

    /// Which moment of the recording one heard then. Nothing if it does not play.
    pub fn was_at(&self, then: Instant) -> Option<Millis> {
        let files = self.files.as_ref().filter(|it| it.player.plays())?;
        let (now, _) = files.player.finished();
        Some(self.cutter.in_recording(self.before(now, then.elapsed())))
    }

    /// In the finished video, and at the speed at which it plays.
    fn before(&self, at: Millis, by: Duration) -> Millis {
        Millis(at.0.saturating_sub(Millis::from(by.mul_f32(self.speed)).0))
    }

    /// Whether it plays, or did until they began to speak. "Stop" is for that then, and for nothing else.
    pub fn was_playing(&self) -> bool {
        self.plays() || self.began.as_ref().is_some_and(|began| began.played)
    }

    /// Closes the files, because their folder goes away or changes its place. The window shows nothing any more, so it has to go, too.
    /// Wait for the answer in the background.
    pub fn lets_go(&mut self) -> Option<Files> {
        self.files.take()
    }

    fn here(&self) -> Millis {
        match (&self.began, &self.files) {
            (Some(began), _) if began.played => self.cutter.in_recording(began.at),
            (_, Some(files)) => files.player.time(),
            (_, None) => Millis(0),
        }
    }

    /// Asks what can be read where it stands still, so that "hide the address" finds it.
    fn looks(&mut self, cx: &mut Context<Self>) {
        let plays = |files: &Files| files.player.plays();
        if self.files.as_ref().is_none_or(plays) {
            self.reads = None;
            return;
        }
        let (answer, comes) = oneshot::channel();
        self.host
            .read(self.here(), self.cutter.changes().clone(), answer);
        self.reads = Some(cx.spawn(async move |this, cx| {
            if let Ok(things) = comes.await {
                let _ = this.update(cx, |this, _| this.cutter.sees(things));
            }
        }));
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let (changes, steps) = (self.cutter.changes(), self.cutter.steps());
        self.host.keep(changes.clone(), steps);
        if let Some(files) = &mut self.files {
            files.player.change(changes);
        }
        self.cutter.keep();
        self.state = State::changed(self.host.now(), cx);
    }

    fn watch(&mut self, watch: Watch) {
        let Some(Files { player, .. }) = &mut self.files else {
            return;
        };
        match watch {
            Watch::Play => player.play(),
            Watch::Pause => player.pause(),
            Watch::GoTo(time) => player.go_to(time),
            Watch::Listen(part) => player.listen(part),
            Watch::Speed(speed) => match player.set_speed(speed) {
                Ok(()) => self.speed = speed,
                Err(why) => self.host.tell(&why),
            },
            Watch::Chosen(_) => {}
        }
    }

    /// Says in the bar why something did not begin.
    fn answered(&self, cx: &mut Context<Self>) -> editors::Answer {
        let (answer, comes) = oneshot::channel::<Result<(), String>>();
        cx.spawn(async move |this, cx| {
            if let Ok(Err(why)) = comes.await {
                let _ = this.update(cx, |this, _| this.host.tell(&why));
            }
        })
        .detach();
        answer
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.theme = self.preferences.read(cx).theme(window);
        cx.notify();
    }
}

impl Render for FilmWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let detail = self.state.in_words(&self.taken, &self.host.now());
        let strip = editors::strip(&self.last, &theme, |number| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, _| this.host.open_picture(number))
        });
        let library = window_bar::quiet("Library", editors::Sign::Library, true, &theme)
            .on_click(cx.listener(|this, _, _, _| this.host.show_library()));
        let take = window_bar::quiet("Take", editors::Sign::Camera, true, &theme)
            .on_click(cx.listener(|this, _, _, _| this.host.take_another()));
        div()
            .id("film")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .text_color(theme.text)
            .child(editors::title_bar(
                vec![library.into_any_element(), take.into_any_element()],
                &self.name,
                detail.unwrap_or_default(),
                Vec::new(),
                window,
                &theme,
            ))
            .child(div().flex_1().min_h_0().bg(theme.desk))
            .child(strip)
    }
}
