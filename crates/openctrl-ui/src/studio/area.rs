//! Choosing an area on the screen, and the bar with the ways to take a picture.
//!
//! What this part may rely on:
//!
//! - It gets a [`Take`] with everything that was said already, such as the pointer, the time to wait and what happens then. With
//!   [`What::Area`](openctrl_core::taking::What::Area) in it, it goes to [`Studio::takes`], as soon as no window of this part is on
//!   the screen any more. For a video it is a [`Record`], see `video.rs`. The person can change their mind which of both it is.
//! - `Pictures::shown` says what is on the screen, in points. Ask it through [`Studio::ask`] before the first window opens:
//!   afterwards it would still leave out the windows of openctrl.
//! - The presets stand in `Preferences::settings().presets`, and `Preferences::change` keeps a new one.
//! - While [`Choosing::is_open`] says so, every sentence comes to [`Studio::area_hears`], whatever is in front.
//!
//! What the others rely on: the screen is never dark for longer than somebody chooses. Every error, and a limit in time, closes all
//! windows. Then comes [`Studio::window_left`].
//!
//! Who does what: `taking::choose` in the core understands the sentences and knows what is chosen. `chooser.rs` holds that for all
//! windows, `window.rs` draws it over one display and hears the mouse and the keys, `bar.rs` is the bar with the buttons, and
//! `hear.rs` hears the sentences. For a video, `devices.rs` knows what can be recorded with it, and `video.rs` lets the system ask for
//! that and starts it. This file opens the windows, watches over them, and takes them away.

mod bar;
mod chooser;
mod devices;
mod hear;
#[cfg(all(test, target_os = "macos"))]
mod pictures;
#[cfg(test)]
pub mod tests;
mod video;
mod window;

pub use window::AreaWindow;

use super::{InFront, Studio};
use crate::bar::Bar;
use crate::panel::{self, Panel};
use crate::place::{self, Display};
use crate::scene_view::ECHO;
use chooser::{Chooser, Wants};
use futures::future::{Either, select};
use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, Context, Entity, Pixels, Point, Task, WeakEntity,
    WindowHandle, point,
};
use openctrl_core::Wish;
use openctrl_core::film::Record;
use openctrl_core::taking::{Shown, Take};
use std::time::Duration;

/// Somebody who does nothing for so long has forgotten the dark screen, or does not know how to leave it.
const STAY: Duration = Duration::from_secs(60);
/// Looking at the screen takes a few hundredths of a second. After this, something is wrong with it.
const LONGEST_LOOK: Duration = Duration::from_secs(3);
/// How often to look whether the windows are still right.
const LOOK_AGAIN: Duration = Duration::from_millis(100);
/// So often in a row to take the keyboard. A system that does not give it keeps it.
const TRIES: usize = 5;

const NO_AREA: &str = "No area could be chosen";
const TOO_SLOW: &str = "The system does not say what is on the screen. Say it once more.";
const NO_SCREEN: &str = "openctrl could not find your screen. Say it once more.";
const NO_WINDOW: [&str; 2] = [
    "openctrl could not open its window. Say “take a picture of this window”.",
    "openctrl could not open its window. Say “record this window”.",
];
const OTHER_SCREENS: [&str; 2] = [
    "The screens have changed. Say “take a picture of an area” once more.",
    "The screens have changed. Say “record an area” once more.",
];
const NO_KEYS: [&str; 2] = [
    "The system keeps the keys for another app. Say what you want to take, or draw it with the mouse.",
    "The system keeps the keys for another app. Say what you want to record, or draw it with the mouse.",
];
const TOO_LONG: [&str; 2] = [
    "No area was chosen, so there is no picture.",
    "No area was chosen, so nothing is recorded.",
];
/// The same two for only sound, which has no area.
const OTHER_SCREENS_SOUND: &str = "The screens have changed. Say “record only sound” once more.";
const NOT_STARTED: &str = "Nobody said “start”, so nothing is recorded.";

/// What the person wants of the area.
#[derive(Clone, Debug)]
enum Wanted {
    Picture(Take),
    Video(Record),
}

/// The first is for a picture, the second for a video.
fn words(all: [&'static str; 2], is_video: bool) -> &'static str {
    all[usize::from(is_video)]
}

type Opening = Task<gpui::Result<WindowHandle<AreaWindow>>>;

/// What the system says. Tests have a screen of their own.
struct System {
    displays: fn() -> Vec<Display>,
    pointer: fn() -> Point<Pixels>,
    opens: fn(Entity<Chooser>, usize, &mut App) -> Opening,
}

impl Default for System {
    fn default() -> System {
        System {
            displays: panel::displays,
            pointer: panel::pointer,
            opens: AreaWindow::open,
        }
    }
}

/// What the studio remembers while an area is chosen: one window for each display.
#[derive(Default)]
pub(super) struct Choosing {
    system: System,
    open: Option<Open>,
    /// How often an area was to be chosen.
    times: usize,
}

#[cfg(feature = "test-support")]
impl Choosing {
    pub fn stands_on(&mut self, displays: fn() -> Vec<Display>, pointer: fn() -> Point<Pixels>) {
        (self.system.displays, self.system.pointer) = (displays, pointer);
    }
}

struct Open {
    /// The place in [`Choosing::times`], so that nobody works on for one that is over.
    time: usize,
    windows: Vec<WindowHandle<AreaWindow>>,
    /// Nothing until it is known what is on the screen.
    chooser: Option<Entity<Chooser>>,
    /// What they have said until then.
    early: Vec<Wish>,
    /// For [`Studio::takes`].
    more: String,
}

impl Choosing {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    fn at(&mut self, time: usize) -> Option<&mut Open> {
        self.open.as_mut().filter(|open| open.time == time)
    }

    fn chooser(&mut self, time: usize) -> Option<Entity<Chooser>> {
        self.at(time)?.chooser.clone()
    }
}

/// What the loop has to know each time.
struct Now {
    /// How often the person has done something.
    touched: usize,
    displays: Vec<Display>,
    /// A task runs, and it needs the screen.
    is_working: bool,
    /// The system asks the person for something, and the windows are away until they have answered.
    is_asking: bool,
    is_video: bool,
    is_only_sound: bool,
}

impl Now {
    fn other_screens(&self) -> &'static str {
        match self.is_only_sound {
            true => OTHER_SCREENS_SOUND,
            false => words(OTHER_SCREENS, self.is_video),
        }
    }

    fn too_long(&self) -> &'static str {
        match self.is_only_sound {
            true => NOT_STARTED,
            false => words(TOO_LONG, self.is_video),
        }
    }
}

/// From outside.
impl Studio {
    /// The person shows the area for this picture. `more` goes back to [`Studio::takes`] as it is.
    pub(super) fn chooses_area(&mut self, take: Take, more: String, cx: &mut Context<Self>) {
        let shown = self.ask(|pictures| pictures.shown(), cx);
        self.area_opens_with(shown, Wanted::Picture(take), more, cx);
    }

    fn area_opens_with(
        &mut self,
        shown: Task<Result<Shown, String>>,
        wanted: Wanted,
        more: String,
        cx: &mut Context<Self>,
    ) {
        self.area_leaves(cx);
        self.area.times += 1;
        let time = self.area.times;
        self.area.open = Some(Open {
            time,
            windows: Vec::new(),
            chooser: None,
            early: Vec::new(),
            more,
        });
        cx.spawn(async move |this, cx| {
            match Self::area_opens(&this, time, shown, wanted, cx).await {
                Ok(displays) => Self::area_stays(&this, time, &displays, cx).await,
                Err(why) => {
                    let _ = this.update(cx, |this, cx| {
                        if this.area.at(time).is_some() {
                            this.area_closes(None, cx);
                            this.regrets(NO_AREA, why, cx);
                        }
                    });
                }
            }
        })
        .detach();
    }

    /// Where the bar stands while an area is chosen, so that both bars can be seen: the corner of its window, in units of the
    /// system.
    pub(crate) fn corner_of_bar(&self, cx: &App) -> Option<Point<Pixels>> {
        let chooser = self.area.open.as_ref()?.chooser.as_ref()?.read(cx);
        let display = chooser.display_with_bar()?;
        let size = display.all.size.map(|side| side / display.scale);
        let corner = point(
            (size.width - place::WIDTH) / 2.0 - ECHO,
            bar::top(size) - bar::HIGHER - ECHO,
        );
        Some(display.all.origin + corner.map(|side| side * display.scale))
    }
}

/// Opening, staying and closing.
impl Studio {
    pub(super) fn area_leaves(&mut self, cx: &mut Context<Self>) {
        self.area_closes(None, cx);
    }

    /// The picture, or the video.
    fn area_takes(&mut self, cx: &mut Context<Self>) {
        let time = self.area.times;
        let Some(chooser) = self.area.chooser(time) else {
            return;
        };
        match chooser.read(cx).wanted() {
            Ok(Wanted::Video(_)) => self.area_starts(time, cx),
            Ok(picture) => self.area_closes(Some(picture), cx),
            Err(why) => self.says(why, cx),
        }
    }

    /// Takes all windows away, and then the picture or the video. Not at once: hiding makes the system call back into GPUI, which must
    /// not be busy with an update then.
    fn area_closes(&mut self, wanted: Option<Wanted>, cx: &mut Context<Self>) {
        let Some(Open { windows, more, .. }) = self.area.open.take() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            for window in windows {
                leaves_screen(window, cx);
            }
            let _ = this.update(cx, |this, cx| {
                match wanted {
                    Some(Wanted::Picture(take)) => this.takes(&take, &more),
                    Some(Wanted::Video(record)) => this.records(record),
                    None => {}
                }
                this.window_left(cx);
            });
        })
        .detach();
    }

    /// Returns the displays that have a window now. Otherwise why there are none, and then whoever asked takes away those that
    /// are open already.
    async fn area_opens(
        this: &WeakEntity<Self>,
        time: usize,
        shown: Task<Result<Shown, String>>,
        wanted: Wanted,
        cx: &mut AsyncApp,
    ) -> Result<Vec<Display>, String> {
        let limit = cx.background_executor().timer(LONGEST_LOOK);
        let shown = match select(shown, limit).await {
            Either::Left((shown, _)) => shown?,
            Either::Right(_) => return Err(TOO_SLOW.into()),
        };
        let gone = || String::new(); // nobody is there to read it
        let is_video = matches!(wanted, Wanted::Video(_));
        let (chooser, displays) = this
            .update(cx, |this, cx| {
                this.area_has_chooser(time, &shown, &wanted, cx)
            })
            .map_err(|_| gone())??;
        for screen in 0..displays.len() {
            let chooser = chooser.clone();
            let window = this.update(cx, |this, cx| (this.area.system.opens)(chooser, screen, cx));
            let window = window.map_err(|_| gone())?.await.map_err(|error| {
                eprintln!("openctrl could not show an area: {error}");
                words(NO_WINDOW, is_video)
            })?;
            let is_kept = this.update(cx, |this, _| {
                let open = this.area.at(time);
                open.map(|open| open.windows.push(window)).is_some()
            });
            if !is_kept.unwrap_or(false) {
                leaves_screen(window, cx);
                return Err(gone());
            }
        }
        Self::area_comes(this, time, cx).ok_or_else(gone)?;
        Ok(displays)
    }

    /// All windows are made before one is shown, so that the displays become dark together.
    fn area_covers(this: &WeakEntity<Self>, time: usize, cx: &mut AsyncApp) {
        let windows = this.update(cx, |this, cx| {
            let displays = this.area.chooser(time)?.read(cx).displays().to_vec();
            let windows = this.area.at(time)?.windows.clone();
            Some(windows.into_iter().zip(displays).collect::<Vec<_>>())
        });
        for (window, display) in windows.ok().flatten().unwrap_or_default() {
            if let Ok(Some(panel)) = window.update(cx, |_, window, _| Panel::of(window)) {
                panel.cover(display.all);
            }
        }
    }

    /// Nothing if it is over.
    fn area_comes(this: &WeakEntity<Self>, time: usize, cx: &mut AsyncApp) -> Option<()> {
        Self::area_covers(this, time, cx);
        this.update(cx, |this, cx| {
            let chooser = this.area.chooser(time)?;
            chooser.update(cx, Chooser::looks);
            let early = std::mem::take(&mut this.area.at(time)?.early);
            cx.emit(InFront);
            for wish in early {
                if !this.area_hears(&wish, cx) {
                    let show = this.show();
                    this.engine.submit(&wish, show);
                }
            }
            Some(())
        })
        .ok()?
    }

    fn area_has_chooser(
        &mut self,
        time: usize,
        shown: &Shown,
        wanted: &Wanted,
        cx: &mut Context<Self>,
    ) -> Result<(Entity<Chooser>, Vec<Display>), String> {
        let displays = (self.area.system.displays)();
        let pointer = place::pointer(&displays, (self.area.system.pointer)(), cx);
        let preferences = self.preferences.clone();
        let chooser =
            Chooser::new(&displays, pointer, shown, wanted, preferences).ok_or(NO_SCREEN)?;
        let displays = chooser.displays().to_vec();
        let chooser = cx.new(|_| chooser);
        // What they did with the mouse or a key.
        cx.subscribe(&chooser, move |this, _, wants: &Wants, cx| {
            if this.area.at(time).is_none() {
                return;
            }
            match wants {
                Wants::Take => this.area_takes(cx),
                Wants::Look => this.area_looks(time, cx),
                Wants::Leave => this.area_leaves(cx),
                Wants::Word(why) => this.says(why.clone(), cx),
            }
        })
        .detach();
        let open = self.area.at(time).ok_or_else(String::new)?;
        open.chooser = Some(chooser.clone());
        Ok((chooser, displays))
    }

    /// Watches over the windows until they are gone. Whatever else goes wrong, they do not stay for long.
    async fn area_stays(
        this: &WeakEntity<Self>,
        time: usize,
        displays: &[Display],
        cx: &mut AsyncApp,
    ) {
        let (mut idle, mut touched) = (Duration::ZERO, 0);
        let (mut tries, mut was_free) = (0, false);
        let mut windows = Vec::new();
        loop {
            let now = this.update(cx, |this, cx| this.area_now(time, &mut windows, cx));
            let Ok(now) = now else {
                // Nobody else knows them any more.
                for window in windows {
                    leaves_screen(window, cx);
                }
                return;
            };
            let Some(now) = now else { return };
            if now.touched != touched || now.is_asking {
                (touched, idle) = (now.touched, Duration::ZERO);
            }
            let is_gone = |it: &WindowHandle<AreaWindow>| it.update(cx, |_, _, _| ()).is_err();
            let why = match () {
                () if windows.iter().any(is_gone) => Some(""),
                () if now.displays != displays => Some(now.other_screens()),
                () if was_free && now.is_working => Some(""),
                () if idle >= STAY => Some(now.too_long()),
                () => None,
            };
            if let Some(why) = why {
                let _ = this.update(cx, |this, cx| {
                    this.area_leaves(cx);
                    if !why.is_empty() {
                        this.says(why, cx);
                    }
                });
                return;
            }
            was_free |= !now.is_working;
            tries = match now.is_asking || has_keyboard(&windows, cx) {
                true => 0,
                false if tries < TRIES => {
                    takes_keyboard(this, &windows, cx);
                    if tries + 1 == TRIES && !has_keyboard(&windows, cx) {
                        let _ =
                            this.update(cx, |this, cx| this.says(words(NO_KEYS, now.is_video), cx));
                    }
                    tries + 1
                }
                false => tries,
            };
            cx.background_executor().timer(LOOK_AGAIN).await;
            idle += LOOK_AGAIN;
        }
    }

    /// Nothing if it is over.
    fn area_now(
        &mut self,
        time: usize,
        windows: &mut Vec<WindowHandle<AreaWindow>>,
        cx: &Context<Self>,
    ) -> Option<Now> {
        let displays = (self.area.system.displays)();
        let is_working = self.engine.is_working();
        let open = self.area.at(time)?;
        windows.clone_from(&open.windows);
        let chooser = open.chooser.as_ref()?.read(cx);
        Some(Now {
            touched: chooser.touched(),
            displays: chooser.in_order(&displays).unwrap_or_default(),
            is_working,
            is_asking: chooser.devices.is_asking,
            is_video: chooser.choice.is_video(),
            is_only_sound: chooser.choice.is_only_sound(),
        })
    }
}

/// Never inside an update, as everything of [`Panel`].
fn leaves_screen(window: WindowHandle<AreaWindow>, cx: &mut AsyncApp) {
    leaves_screen_for_now(window, cx);
    let _ = window.update(cx, |_, window, _| window.remove_window());
}

/// [`Studio::area_covers`] brings it back.
fn leaves_screen_for_now(window: WindowHandle<AreaWindow>, cx: &mut AsyncApp) {
    if let Ok(Some(panel)) = window.update(cx, |_, window, _| Panel::of(window)) {
        panel.uncover();
    }
}

/// Whether the keys arrive at one of these windows, or at the bar, which takes them for itself while somebody types.
fn has_keyboard(windows: &[WindowHandle<AreaWindow>], cx: &mut AsyncApp) -> bool {
    let areas = windows.iter().map(|it| AnyWindowHandle::from(*it));
    let mut all = areas.chain(bars(cx));
    all.any(|it| {
        let is_active = it.update(cx, |_, window, _| window.is_window_active());
        is_active.unwrap_or(false)
    })
}

/// The window with the bar for taking gets it, so that Tab goes through the buttons.
fn takes_keyboard(
    this: &WeakEntity<Studio>,
    windows: &[WindowHandle<AreaWindow>],
    cx: &mut AsyncApp,
) {
    let place = this.update(cx, |this, cx| {
        let chooser = this.area.open.as_ref()?.chooser.as_ref()?;
        Some(chooser.read(cx).with_bar())
    });
    if let Ok(Some(place)) = place
        && let Some(window) = windows.get(place)
    {
        gives_keyboard((*window).into(), cx);
    }
}

/// Never inside an update, as everything of [`Panel`].
fn gives_keyboard(window: AnyWindowHandle, cx: &mut AsyncApp) {
    if let Ok(Some(panel)) = window.update(cx, |_, window, _| Panel::of(window)) {
        panel.cover_takes_keyboard();
    }
    for bar in bars(cx) {
        if let Ok(Some(panel)) = bar.update(cx, |_, window, _| Panel::of(window)) {
            panel.stays_above_cover();
        }
    }
}

fn bars(cx: &mut AsyncApp) -> Vec<AnyWindowHandle> {
    let mut all = cx.update(|cx| cx.windows());
    all.retain(|it| it.downcast::<Bar>().is_some());
    all
}
