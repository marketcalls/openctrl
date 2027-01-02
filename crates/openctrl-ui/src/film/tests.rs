//! The window for cutting, with an app that writes down what it was asked for, and a video that is only numbers.

mod cutting;
mod fake;
mod hiding;
#[cfg(target_os = "macos")]
mod pictures;
mod playing;
mod settings;
mod speed;
mod telling;

use super::*;
use crate::editors::on_slide;
use crate::home::tests::preferences;
pub use fake::{FakeHost, Played, Plays, to_cut};
use fake::{cut_before, recorded};
use gpui::{
    AnyWindowHandle, Modifiers, MouseButton, Pixels, Point as Place, TestAppContext,
    VisualTestContext, point, px, size,
};
use openctrl_core::editor::{Area, At};
use openctrl_core::film::{
    By, Changes, Cut, Hidden, Moment, Order, Part, Said, Stretch, understand,
};
use openctrl_picture::film::{Done, NotDone};
use openctrl_picture::{Thing, ThingKind};

struct Desk {
    host: Rc<FakeHost>,
    played: Played,
    window: WindowHandle<FilmWindow>,
}

fn part(from: u64, to: u64) -> Part {
    Part::between(Millis(from), Millis(to))
}

impl Desk {
    /// As large as in the design, on a display with one pixel for a point.
    fn new(cx: &mut TestAppContext) -> Desk {
        let played = Played::default();
        Desk::with(to_cut("Our cabin", &played), played, cx)
    }

    /// One that somebody has changed before.
    fn changed(
        recorded: Recorded,
        change: impl FnOnce(&mut Changes),
        cx: &mut TestAppContext,
    ) -> Desk {
        let played = Played::default();
        let mut changes = Changes::first(&recorded);
        change(&mut changes);
        let film = cut_before("Our cabin", recorded, changes, &played);
        Desk::with(film, played, cx)
    }

    fn with(film: ToCut, played: Played, cx: &mut TestAppContext) -> Desk {
        let host = Rc::new(FakeHost::default());
        let for_it = host.clone();
        let home = cx.update(|cx| preferences(Rc::default(), cx));
        let window = cx.open_window(size(px(1440.0), px(900.0)), |window, cx| {
            FilmWindow::new(film, for_it, home, window, cx)
        });
        let view = VisualTestContext::from_window(window.into(), cx);
        view.simulate_scale_factor_change(1.0);
        view.run_until_parked();
        Desk {
            host,
            played,
            window,
        }
    }

    fn view(&self, cx: &mut TestAppContext) -> VisualTestContext {
        VisualTestContext::from_window(AnyWindowHandle::from(self.window), cx)
    }

    /// As the part of the studio does it that hears the sentences.
    fn says(&self, words: &str, cx: &mut TestAppContext) -> Result<Vec<Done>, NotDone> {
        let done = self.window.update(cx, |film, window, cx| {
            let seen = film.seen();
            let Said::Orders(orders) = understand(words, &seen) else {
                panic!("nobody understands {words}");
            };
            film.hear(&orders, seen.here, By::Person, window, cx)
        });
        cx.run_until_parked();
        done.unwrap()
    }

    fn read<R>(&self, cx: &mut TestAppContext, read: impl FnOnce(&FilmWindow) -> R) -> R {
        self.window.read_with(cx, |film, _| read(film)).unwrap()
    }

    fn cuts(&self, cx: &mut TestAppContext) -> Vec<Part> {
        let out = |it: &&Cut| it.is_out();
        self.read(cx, |film| {
            let cuts = film.cutter.changes().cuts.iter().filter(out);
            cuts.map(|it| it.part).collect()
        })
    }

    fn hidden(&self, cx: &mut TestAppContext) -> Vec<Hidden> {
        self.read(cx, |film| film.cutter.changes().hidden.to_vec())
    }

    fn chosen(&self, cx: &mut TestAppContext) -> Option<Part> {
        self.read(cx, |film| film.cutter.chosen())
    }

    fn time(&self) -> Millis {
        self.played.lock().time
    }

    /// Until the window asks what is in the picture, and how large the file will be.
    fn stands_still(&self, cx: &mut TestAppContext) {
        cx.executor().advance_clock(AT_REST);
        cx.run_until_parked();
    }

    fn goes_to(&self, seconds: u64, cx: &mut TestAppContext) {
        self.gives(Order::GoTo(Moment::At(Millis(seconds * 1_000))), cx);
    }

    fn gives(&self, order: Order, cx: &mut TestAppContext) {
        self.window
            .update(cx, |film, window, cx| film.give(&[order], window, cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn middle(&self, name: &'static str, cx: &mut TestAppContext) -> Place<Pixels> {
        let bounds = self.view(cx).debug_bounds(name);
        bounds
            .unwrap_or_else(|| panic!("{name} is not there"))
            .center()
    }

    fn shows(&self, name: &'static str, cx: &mut TestAppContext) -> bool {
        self.view(cx).debug_bounds(name).is_some()
    }

    fn click(&self, name: &'static str, cx: &mut TestAppContext) {
        let middle = self.middle(name, cx);
        let mut view = self.view(cx);
        view.simulate_click(middle, Modifiers::default());
        view.run_until_parked();
    }

    fn keys(&self, keys: &str, cx: &mut TestAppContext) {
        let mut view = self.view(cx);
        view.simulate_keystrokes(keys);
        view.run_until_parked();
    }

    /// Where a moment of the recording is in the timeline, in the middle of the small pictures.
    fn at(&self, millis: u64, cx: &mut TestAppContext) -> Place<Pixels> {
        let at = self.window.update(cx, |film, window, _| {
            let tracks = film.tracks(window);
            let x = film.scope(&tracks).x(Millis(millis));
            point(px(tracks.left + x), px(tracks.top + 40.0))
        });
        at.unwrap()
    }

    /// Where a pixel of the recording is in the window.
    fn on_picture(&self, x: f32, y: f32, cx: &mut TestAppContext) -> Place<Pixels> {
        let at = self.window.update(cx, |film, window, _| {
            let at = openctrl_core::editor::Point { x, y };
            film.place(window).on_desk(at)
        });
        let (x, y) = at.unwrap();
        point(px(x + editors::TOOLS), px(y + editors::TITLE))
    }

    fn down(&self, at: Place<Pixels>, keys: Modifiers, cx: &mut TestAppContext) {
        let mut view = self.view(cx);
        view.simulate_mouse_move(at, None, keys);
        view.simulate_mouse_down(at, MouseButton::Left, keys);
        view.run_until_parked();
    }

    fn pull(&self, at: Place<Pixels>, cx: &mut TestAppContext) {
        let mut view = self.view(cx);
        view.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
        view.run_until_parked();
    }

    fn up(&self, at: Place<Pixels>, cx: &mut TestAppContext) {
        let mut view = self.view(cx);
        view.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        view.run_until_parked();
    }

    /// From one place to another, with a stop between them.
    fn drag(&self, from: Place<Pixels>, to: Place<Pixels>, cx: &mut TestAppContext) {
        self.down(from, Modifiers::default(), cx);
        self.pull(point((from.x + to.x) / 2.0, (from.y + to.y) / 2.0), cx);
        self.pull(to, cx);
        self.up(to, cx);
    }

    fn click_at(&self, at: Place<Pixels>, cx: &mut TestAppContext) {
        self.down(at, Modifiers::default(), cx);
        self.up(at, cx);
    }

    /// Where a slider has this value, from 0 for its beginning to 1 for its end.
    fn on_slide(&self, name: &'static str, part: f32, cx: &mut TestAppContext) -> Place<Pixels> {
        let bounds = self.view(cx).debug_bounds(name);
        let bounds = bounds.unwrap_or_else(|| panic!("{name} is not there"));
        on_slide(bounds, part)
    }
}

#[gpui::test]
fn what_was_cut_is_kept_and_played_without_it(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("cut from 12 to 18 seconds", cx).unwrap();
    let kept = desk.host.kept.borrow();
    assert_eq!(kept.len(), 1, "once for one sentence");
    assert_eq!(kept[0].0.cuts.len(), 1);
    assert_eq!(kept[0].1.before.len(), 1, "one step can be taken back");
    assert_eq!(desk.played.lock().changes.as_ref(), Some(&kept[0].0));
}

/// The sentence takes its time, and the video stood still meanwhile.
#[gpui::test]
fn here_is_where_the_word_began(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let orders = [Order::GoTo(Moment::At(Millis(20_000))), Order::Play];
    let here = |cx: &mut TestAppContext| desk.window.update(cx, |it, _, _| it.seen().here).unwrap();
    let noticed = Instant::now();
    desk.window
        .update(cx, |film, window, cx| {
            film.hear(&orders, Millis(0), By::Person, window, cx)
                .unwrap();
            film.speaks_since(noticed, cx);
        })
        .unwrap();
    assert!(!desk.played.lock().plays, "it makes no sound");
    let at_first = here(cx);
    assert!(at_first <= Millis(20_000), "{at_first:?}");
    desk.window
        .update(cx, |film, _, cx| {
            film.speaks_since(noticed + Duration::from_secs(1), cx); // later in the same sentence
            assert_eq!(film.seen().here, at_first);
            film.speaks_since(noticed - Duration::from_secs(2), cx); // the ears know it better
            assert_eq!(film.seen().here, Millis(at_first.0 - 2_000));
            film.speaks_no_more(cx);
        })
        .unwrap();
    // Whoever says "stop" and then "cut off everything before here" means the same place.
    assert!(!desk.played.lock().plays, "it plays on when they say so");
    assert_eq!(here(cx), Millis(at_first.0 - 2_000));
    desk.window
        .update(cx, |film, _, cx| {
            film.speaks_since(Instant::now(), cx);
            film.speaks_no_more(cx);
        })
        .unwrap();
    assert_eq!(here(cx), Millis(at_first.0 - 2_000), "it stood still");
}

/// "Hide the address" needs the words of the picture that they mean, also if that is not the one they see.
#[gpui::test]
fn another_picture_can_be_read_before(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let price = Thing {
        name: "Price".into(),
        kind: ThingKind::Word { first: true },
        area: Area {
            x: 300.0,
            y: 200.0,
            width: 60.0,
            height: 20.0,
        },
    };
    let orders = [
        Order::GoTo(Moment::At(Millis(20_000))),
        Order::Hide(At::Named("price".into()), Stretch::Everything),
    ];
    let hides = |film: &mut FilmWindow, window: &mut Window, cx: &mut Context<FilmWindow>| {
        film.hear(&orders, Millis(0), By::Person, window, cx)
            .is_ok()
    };
    desk.window
        .update(cx, |film, window, cx| {
            assert!(!hides(film, window, cx), "nobody has read it");
            assert_eq!(film.has_to_read(&orders, Millis(0)), [Millis(20_000)]);
            film.sees_at(Millis(20_000), vec![price]);
            assert!(hides(film, window, cx));
            assert_eq!(film.changes().hidden.len(), 1);
        })
        .unwrap();
}

#[gpui::test]
fn its_files_go_back_to_the_app(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.says("close it", cx).unwrap();
    assert!(desk.window.update(cx, |_, _, _| ()).is_err());
    assert_eq!(desk.host.closed.get(), 1);
    assert_eq!(desk.played.lock().closed, 2, "the player and the strip");
}
