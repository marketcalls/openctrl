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
//! - [`Cutter::finished`] and [`Cutter::in_recording`] are the only way between the time of the recording and that of the finished
//!   video. Everything in the window shows the first one, as all orders mean it. So a moment keeps its time after a cut, and what stands
//!   under the picture is what one can say. Only "After the cut" is a length of the finished video.
//!
//! What each file does:
//!
//! - `give.rs` is where every order comes through, whoever gives it, and `pull.rs` tries out what somebody pulls until they let go.
//! - `desk.rs` has the picture, `place.rs` says where it lies, and `screen.rs` gets one after the other from the player.
//! - `timeline.rs` and its folder are the card below it, `mouse.rs` and `keys.rs` what somebody does with it.
//! - `tools.rs` are the tools on the left, `rows.rs` says what stands in the settings on the right, and `panel.rs` draws that.
//! - `title.rs` is the bar at the top, and `tip.rs` shows what one can say instead of pressing something.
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

mod desk;
mod give;
mod host;
mod keys;
mod mouse;
#[cfg(feature = "test-support")]
mod on_stage;
mod panel;
mod place;
mod pull;
mod reading;
mod rows;
mod screen;
#[cfg(test)]
pub mod tests;
mod timeline;
mod tip;
mod title;
mod tools;

pub use host::{Files, Frame, Host, HowLarge, Player, Read, Strip, StripNow, ToCut};

use crate::editors::{self, Small, State, drop_all, small_pictures};
use crate::home::{Changed, Preferences};
use crate::theme::Theme;
use crate::window_bar;
use futures::channel::oneshot;
use gpui::{
    App, AppContext, ClickEvent, Context, DisplayId, Entity, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, Render, Styled, Subscription, Task, Window, WindowHandle, div,
};
use mouse::Mouse;
use openctrl_core::film::{Millis, Recorded, Seen};
use openctrl_picture::film::Cutter;
use pull::Trial;
use rows::Ways;
use screen::Screen;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use timeline::Timeline;
use tools::Tool;

pub struct FilmWindow {
    cutter: Cutter,
    /// The same one that the cutter has.
    recorded: Arc<Recorded>,
    /// What somebody pulls at the moment, on a copy.
    trial: Option<Trial>,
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
    screen: Screen,
    timeline: Timeline,
    tool: Tool,
    ways: Ways,
    mouse: Mouse,
    /// How large the saved file will be, in words, if somebody knows it already.
    large: Option<String>,
    asks_size: Option<Task<()>>,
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
    /// Where it was when it stopped, which is a little later. In the recording.
    stopped: Millis,
    played: bool,
}

/// So long nothing changes before anybody asks what is in the picture, or how large the file will be. Both take the computer a second or
/// more, and a held key or a button that is pressed again comes sooner.
const AT_REST: Duration = Duration::from_millis(300);

/// In the finished video, and at the speed at which it plays.
fn before(at: Millis, by: Duration, speed: f32) -> Millis {
    Millis(at.0.saturating_sub(Millis::from(by.mul_f32(speed)).0))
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
                this.settle_for_good();
                drop_all(&mut this.last, cx);
                this.screen.clear(cx);
                this.timeline.clear(cx);
                if let Some(files) = this.files.take() {
                    this.host.closed(files);
                }
            }),
        ];
        let last = small_pictures(host.last_pictures());
        let mut it = FilmWindow {
            cutter: Cutter::new(film.recorded.clone(), film.changes, film.steps),
            recorded: film.recorded,
            trial: None,
            name: film.name,
            taken: film.taken,
            files: Some(Files {
                player: film.player,
                strip: film.strip,
            }),
            speed: 1.0,
            began: None,
            reads: None,
            screen: Screen::default(),
            timeline: Timeline::default(),
            tool: Tool::default(),
            ways: Ways::default(),
            mouse: Mouse::default(),
            large: None,
            asks_size: None,
            host,
            preferences,
            theme,
            state: State::default(),
            last,
            focus,
            _subscriptions: subscriptions,
        };
        it.begins(cx);
        it
    }

    /// A video that was not shown before.
    fn begins(&mut self, cx: &mut Context<Self>) {
        self.look(cx);
        self.looks(cx);
        self.follows_strip(cx);
        self.asks_how_large(cx);
    }

    /// Another video in the same window. The app gets the files of the one before as if its window was closed.
    pub fn show(&mut self, film: ToCut, host: Rc<dyn Host>, cx: &mut Context<Self>) {
        let files = Files {
            player: film.player,
            strip: film.strip,
        };
        self.settle_for_good();
        if let Some(before) = self.files.replace(files) {
            self.host.closed(before);
        }
        self.screen.clear(cx);
        self.timeline.clear(cx);
        self.cutter = Cutter::new(film.recorded.clone(), film.changes, film.steps);
        self.recorded = film.recorded;
        (self.name, self.taken) = (film.name, film.taken);
        self.host = host;
        (self.speed, self.began) = (1.0, None);
        (self.ways, self.mouse) = (Ways::default(), Mouse::Free);
        self.state = State::default();
        self.begins(cx);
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
        self.cutter.seen(self.here(), self.plays())
    }

    /// The person began to speak then, and the next words are about what they saw at that moment. So it makes no sound any more, and goes
    /// back to there. If it is called again with an earlier time, somebody knows it better.
    pub fn speaks_since(&mut self, began: Instant, cx: &mut Context<Self>) {
        let Some(files) = &mut self.files else { return };
        match &mut self.began {
            Some(known) if began < known.since => {
                if known.played {
                    known.at = before(known.at, known.since - began, self.speed);
                }
                known.since = began;
            }
            Some(_) => return,
            None => {
                let played = files.player.plays();
                let (now, _) = files.player.finished();
                let at = match played {
                    true => before(now, began.elapsed(), self.speed),
                    false => now,
                };
                files.player.pause();
                self.began = Some(Began {
                    since: began,
                    at,
                    stopped: files.player.time(),
                    played,
                });
            }
        }
        if let Some(Began {
            at, played: true, ..
        }) = self.began
        {
            files.player.go_to(self.cutter.in_recording(at));
            self.look(cx);
            self.looks(cx);
            cx.notify();
        }
    }

    /// What they said is carried out, or it was for somebody else. It plays on only when they say so.
    pub fn speaks_no_more(&mut self, cx: &mut Context<Self>) {
        if self.began.take().is_some() {
            cx.notify();
        }
    }

    /// It was nothing but a noise. So it plays on if it did, and from where it stopped: the noise may have come from the video, and then it
    /// would never get any further.
    pub fn goes_on(&mut self, cx: &mut Context<Self>) {
        let began = self.began.take().filter(|it| it.played);
        if let (Some(began), Some(files)) = (began, &mut self.files)
            && !files.player.plays()
        {
            files.player.go_to(began.stopped);
            files.player.play();
            self.look(cx);
            self.looks(cx);
        }
        cx.notify();
    }

    pub fn plays(&self) -> bool {
        self.files.as_ref().is_some_and(|it| it.player.plays())
    }

    /// Whether it plays, or did until they began to speak. "Stop" is for that then, and for nothing else.
    pub fn was_playing(&self) -> bool {
        self.plays() || self.began.as_ref().is_some_and(|began| began.played)
    }

    /// Closes the files, because their folder goes away or changes its place. The window shows nothing any more, so it has to go, too.
    /// Wait for the answer in the background.
    pub fn lets_go(&mut self) -> Option<Files> {
        self.settle_for_good();
        self.files.take()
    }

    /// In the recording.
    pub fn here(&self) -> Millis {
        match (&self.began, &self.files) {
            (Some(began), _) if began.played => self.cutter.in_recording(began.at),
            (_, Some(files)) => files.player.time(),
            (_, None) => Millis(0),
        }
    }

    /// Asks what can be read where it stands still, so that "hide the address" finds it.
    fn looks(&mut self, cx: &mut Context<Self>) {
        let plays = |files: &Files| files.player.plays();
        let pulls = self.trial.is_some() || !matches!(self.mouse, Mouse::Free);
        // Without knowing what is hidden, nobody else gets to see the picture, and nothing could be done with the answer.
        if pulls || self.unclear().is_some() || self.files.as_ref().is_none_or(plays) {
            self.reads = None;
            return;
        }
        let (at, changes) = (self.here(), self.cutter.changes().clone());
        self.reads = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(AT_REST).await; // and the next step takes this back
            let (answer, comes) = oneshot::channel();
            let _ = this.update(cx, |this, _| this.host.read(at, changes, answer));
            if let Ok(things) = comes.await {
                let _ = this.update(cx, |this, _| this.cutter.sees(things));
            }
        }));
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
        let strip = editors::strip(&self.last, &theme, |number| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, _| this.host.open_picture(number))
        });
        let middle = div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.tools(cx))
            .child(self.desk(window, cx))
            .child(self.panel(cx));
        div()
            .id("film")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .text_color(theme.text)
            .child(self.title_bar(window, cx))
            .child(middle)
            .child(strip)
    }
}
