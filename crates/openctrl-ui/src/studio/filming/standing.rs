//! Holds the sign on the screen as long as it records. Nothing may be recorded without it: if it cannot be shown, or if it is gone for
//! whatever reason, the recording ends.
//!
//! Ten times a second it asks the recording how it is, whether the sign can still be seen, and once a second for the displays. The sign
//! is drawn only if something on it has changed.

use super::seen::{Mark, NOTE_STAYS, Seen, Sees, of_its_end};
use super::sign::{SMALLEST, Sign};
use super::spot::{Recorded, display_with, grows_up, sent};
use crate::home::Preferences;
use crate::note::{close, hidden_window};
use crate::own::SignGoes;
use crate::panel::{self, Panel};
use crate::place::{self, Display, Edge};
use crate::studio::{Became, RunningFilm, Studio};
use futures::future::{Either, select};
use gpui::{
    App, AppContext, AsyncApp, Bounds, Entity, Pixels, Point, Size, Task, WeakEntity, WindowHandle,
    point,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How often to look.
pub(super) const LOOK_AGAIN: Duration = Duration::from_millis(100);
/// Only each of so many looks asks the system for the displays, and brings the sign in front of everything once more.
const LOOKS_FOR_THE_REST: u32 = 10;
/// To find out where the recorded window is. Without an answer the sign stands at the lower edge of the screen.
pub(super) const LONGEST_LOOK: Duration = Duration::from_millis(500);
/// Both together are shorter than the countdown, so nothing is recorded before the sign is there.
pub(super) const LONGEST_OPENING: Duration = Duration::from_secs(2);

type Opening = Task<gpui::Result<WindowHandle<Sign>>>;

/// What the system says. Tests have a screen of their own.
pub(super) struct System {
    pub displays: fn() -> Vec<Display>,
    pub pointer: fn() -> Point<Pixels>,
    pub opens: fn(Sign, &mut App) -> Opening,
}

impl Default for System {
    fn default() -> System {
        System {
            displays: panel::displays,
            pointer: panel::pointer,
            opens: |sign, cx| cx.open_window(hidden_window(), |_, cx| cx.new(|_| sign)),
        }
    }
}

/// The sign on the screen.
struct Standing {
    window: WindowHandle<Sign>,
    sign: Entity<Sign>,
    displays: Vec<Display>,
    /// Where it was put, or where the person has dragged it.
    at: Bounds<Pixels>,
    /// Where it was put at first, and where it was before they sent it elsewhere.
    first: Bounds<Pixels>,
    before: Option<Bounds<Pixels>>,
    looks: u32,
}

/// What came of the recording, and whether it ended because there was no sign.
pub(super) struct End {
    pub became: Became,
    pub had_no_sign: bool,
}

/// Holds it until the recording is over and everything is where it belongs.
pub(super) async fn stands(
    studio: &WeakEntity<Studio>,
    film: &Arc<dyn RunningFilm>,
    cx: &mut AsyncApp,
) -> End {
    let mut sees = Sees::default();
    let mut standing = None;
    if film.became().is_none() {
        let seen = sees.look(&film.state(), cx.background_executor().now());
        standing = comes(studio, film, seen, cx).await;
    }
    let mut had_no_sign = false;
    loop {
        if let Some(became) = film.became() {
            if let Some(standing) = standing {
                standing.goes(studio, &became, cx);
            }
            return End {
                became,
                had_no_sign,
            };
        }
        let seen = sees.look(&film.state(), cx.background_executor().now());
        let can_record = seen.mark != Mark::Ends;
        let is_there = match &mut standing {
            Some(standing) => standing.looks(studio, seen, cx),
            None => false,
        };
        if can_record && !is_there && !had_no_sign {
            had_no_sign = true;
            film.set_unnoticed(Some(Instant::now())); // they may be explaining something
            film.stop();
        }
        cx.background_executor().timer(LOOK_AGAIN).await;
    }
}

/// Nothing if it could not be shown in time.
async fn comes(
    studio: &WeakEntity<Studio>,
    film: &Arc<dyn RunningFilm>,
    seen: Seen,
    cx: &mut AsyncApp,
) -> Option<Standing> {
    let shown = studio.update(cx, |studio, cx| studio.ask(|it| it.shown(), cx));
    let limit = cx.background_executor().timer(LONGEST_LOOK);
    let shown = match select(shown.ok()?, limit).await {
        Either::Left((shown, _)) => shown.ok(),
        Either::Right(_) => None,
    };
    let (displays, at, opening) = studio
        .update(cx, |studio, cx| {
            let system = &studio.filming.system;
            let displays = (system.displays)();
            let what = &film.record().what;
            let recorded = shown.and_then(|shown| Recorded::of(what, &shown, &displays));
            let recorded = recorded.or_else(|| Recorded::somewhere(&displays, (system.pointer)()));
            let at = recorded?.spot(SMALLEST);
            let preferences: Entity<Preferences> = studio.preferences.clone();
            let mut sign = Sign::new(film.clone(), preferences, seen);
            sign.grows_up = grows_up(&displays, at);
            Some((displays, at, (system.opens)(sign, cx)))
        })
        .ok()??;
    let limit = cx.background_executor().timer(LONGEST_OPENING);
    let window = match select(opening, limit).await {
        Either::Left((window, _)) => window.inspect_err(|error| {
            eprintln!("openctrl could not show that it records: {error}");
        }),
        Either::Right((_, opening)) => {
            goes_if_it_comes(opening, cx);
            return None;
        }
    };
    let window = window.ok()?;
    let sign = window.entity(cx).ok()?;
    if let Some(panel) = window.update(cx, |_, window, _| Panel::of(window)).ok()? {
        panel.prepare();
        panel.stays_if_app_hides();
        panel.show(at, false);
    }
    Some(Standing {
        window,
        sign,
        displays,
        at,
        first: at,
        before: None,
        looks: 0,
    })
}

/// The recording has ended by then, so this sign would be a lie.
fn goes_if_it_comes(opening: Opening, cx: &mut AsyncApp) {
    cx.spawn(async move |cx| {
        if let Ok(window) = opening.await {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    })
    .detach();
}

impl Standing {
    /// The bar says why it is over. But a task or an agent can have that for hours, and the person goes on showing something. So if they
    /// did not end it themselves, the sign says it then, for as long as one needs to read it, and until the bar has said it.
    fn goes(mut self, studio: &WeakEntity<Studio>, became: &Became, cx: &mut AsyncApp) {
        let has_bar = studio.read_with(cx, |studio, _| {
            studio.engine.is_working() || studio.engine.has_agent()
        });
        let window = self.window;
        let closes = move |studio: &WeakEntity<Studio>, cx: &mut AsyncApp| {
            let _ = studio.update(cx, |_, cx| close(&mut Some(window), cx));
        };
        let Some(seen) = of_its_end(became).filter(|_| has_bar.unwrap_or_default()) else {
            return closes(studio, cx);
        };
        let studio = studio.clone();
        cx.spawn(async move |cx| {
            let until = cx.background_executor().now() + NOTE_STAYS;
            // A new recording has a sign of its own.
            let is_alone = |cx: &AsyncApp| {
                let other = studio.read_with(cx, |studio, _| studio.is_recording());
                !other.unwrap_or(true)
            };
            let is_told = |cx: &AsyncApp| {
                let untold = studio.read_with(cx, |studio, _| studio.end_is_untold());
                !untold.unwrap_or_default()
            };
            while self.looks(&studio, seen.clone(), cx) {
                cx.background_executor().timer(LOOK_AGAIN).await;
                let is_read = cx.background_executor().now() >= until && is_told(cx);
                if is_read || !is_alone(cx) {
                    break;
                }
            }
            closes(&studio, cx);
        })
        .detach();
    }

    /// False if nobody can see it any more.
    fn looks(&mut self, studio: &WeakEntity<Studio>, seen: Seen, cx: &mut AsyncApp) -> bool {
        // No call of a panel inside an update, because the system calls back into GPUI at once.
        let Ok(panel) = self.window.update(cx, |_, window, _| Panel::of(window)) else {
            return false;
        };
        if panel.as_ref().is_some_and(|panel| !panel.is_shown()) {
            return false;
        }
        let size = self.sign.update(cx, |sign, cx| {
            sign.sees(seen, cx);
            sign.size()
        });
        let corner = panel.as_ref().and_then(Panel::corner);
        if let Some(corner) = corner
            && place::is_elsewhere(corner, self.at.origin)
        {
            self.at.origin = corner; // the person has dragged it there
        }
        self.looks += 1;
        let goes = studio.update(cx, |studio, _| studio.filming.sign_goes.take());
        let wanted = match goes {
            Ok(Some(goes)) => self.sent(&goes, size),
            _ => self.at,
        };
        let mut at = resized(&self.displays, wanted, size);
        if self.looks.is_multiple_of(LOOKS_FOR_THE_REST) {
            let displays = studio.update(cx, |studio, _| (studio.filming.system.displays)());
            let displays = displays.unwrap_or_default();
            // For a moment there can be none, for example while the computer wakes up.
            if displays != self.displays && !displays.is_empty() {
                self.displays = displays;
                at = moved(&self.displays, wanted, size);
            }
            if let Some(panel) = &panel {
                panel.stays_above_cover(); // and above everything else that came to the front meanwhile
            }
        }
        if at != self.at {
            self.at = at;
            let grows_up = grows_up(&self.displays, at);
            self.sign.update(cx, |sign, cx| sign.stands(grows_up, cx));
            if let Some(panel) = panel {
                panel.place(at);
                panel.renew_shadow();
            }
        }
        true
    }
}

impl Standing {
    /// Where they want it, and "undo that" brings it back from there.
    fn sent(&mut self, goes: &SignGoes, size: Size<Pixels>) -> Bounds<Pixels> {
        let there = |at| moved(&self.displays, at, size); // that display can be gone by now
        let to = match goes {
            SignGoes::Back => return self.before.take().map_or(self.at, there),
            SignGoes::To(edges) if edges.is_empty() => there(self.first),
            SignGoes::To(edges) => sent(&self.displays, self.at, edges),
            SignGoes::Away => {
                let away = match grows_up(&self.displays, self.at) {
                    true => Edge::Top,
                    false => Edge::Bottom,
                };
                sent(&self.displays, self.at, &[away])
            }
        };
        self.before = Some(self.at);
        to
    }
}

/// The edge at which it grows is the one that is nearer to the middle of the screen.
fn resized(displays: &[Display], at: Bounds<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    let Some(display) = display_with(displays, at.center()) else {
        return at;
    };
    let size = size.map(|side| side * display.scale);
    if size == at.size {
        return at;
    }
    let corner = match grows_up(displays, at) {
        true => point(at.left(), at.bottom() - size.height),
        false => at.origin,
    };
    Bounds::new(corner, size)
}

/// Another display is there, or one is gone. It stays where it is if that is on one of them, and nowhere beyond its edge.
fn moved(displays: &[Display], at: Bounds<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    match displays.iter().any(|it| it.all.contains(&at.center())) {
        true => place::fit(displays, at.origin, size),
        false => Recorded::somewhere(displays, at.center()).map_or(at, |first| first.spot(size)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{px, size};

    fn display(left: f32, scale: f32) -> Display {
        let all = Bounds::new(point(px(left), px(0.0)), size(px(1600.0), px(1000.0)));
        Display {
            area: all,
            all,
            scale,
        }
    }

    fn at(left: f32, top: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(left), px(top)), SMALLEST)
    }

    #[test]
    fn it_grows_to_where_there_is_room() {
        let displays = [display(0.0, 1.0)];
        let larger = size(SMALLEST.width, px(96.0));
        let high = resized(&displays, at(100.0, 200.0), larger);
        assert_eq!(high, Bounds::new(at(100.0, 200.0).origin, larger));
        let low = resized(&displays, at(100.0, 930.0), larger);
        assert_eq!(low.bottom(), at(100.0, 930.0).bottom());
        assert_eq!(resized(&displays, low, SMALLEST), at(100.0, 930.0));
    }

    /// Somebody has unplugged the display that is recorded.
    #[test]
    fn it_moves_if_its_display_is_gone() {
        let (main, second) = (display(0.0, 1.0), display(1600.0, 2.0));
        let on_second = Bounds::new(at(2000.0, 800.0).origin, SMALLEST.map(|it| it * 2.0));
        assert_eq!(moved(&[main, second], on_second, SMALLEST), on_second);
        let now = moved(&[main], on_second, SMALLEST);
        assert!(main.all.contains(&now.origin) && main.all.contains(&now.bottom_right()));
        assert_eq!(now.size, SMALLEST, "in the units of that display");
        // The same one, but smaller: it is not left beyond the edge.
        let mut small = main;
        small.all.size.height = px(980.0);
        small.area = small.all;
        let now = moved(&[small], at(1100.0, 940.0), SMALLEST);
        assert_eq!(now.bottom_right(), small.area.bottom_right());
    }
}
