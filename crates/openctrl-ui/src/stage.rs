//! The bar, the editor and the library without a screen, so that the app can test them with what is really behind them: its library
//! of pictures and its engine. Only for tests, see the feature `test-support`.
//!
//! The engine works on threads of its own, and the windows of a test only ever work on that of the test. So what the engine shows
//! waits here until [`Stage::until`] brings it over.
#![allow(clippy::unwrap_used, clippy::panic, reason = "a test ends with them")]

mod videos;

use crate::app;
use crate::bar::Bar;
use crate::engine::{AboutVideo, AskedOfEditor, Engine, Show, Suggestion};
use crate::home::fake::{FakeHome, preferences};
use crate::overlay::{Options, Overlay};
use crate::photo::PhotoWindow;
use crate::quit;
use crate::studio::{Films, Finished, LibraryWindow, Pictures, Studio};
use crate::voice::{Moment, NoService};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, MouseDownEvent, MouseUpEvent, Render,
    TestAppContext, VisualTestContext, Window, WindowHandle, px, size,
};
use openctrl_core::taking::Take;
use openctrl_core::{Action, Scene, Wish};
use openctrl_picture::Sheet;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

/// Loading the fonts alone can take many seconds on a busy computer.
const LONGEST: Duration = Duration::from_secs(120);
/// Between two looks whether something has come.
const STEP: Duration = Duration::from_millis(2);

pub struct Stage {
    cx: TestAppContext,
    overlay: Entity<Overlay>,
    studio: Entity<Studio>,
    engine: Rc<Bridge>,
}

/// What the bar asks.
#[derive(Debug)]
pub struct Question {
    pub title: String,
    pub about: String,
    /// The buttons below it.
    pub answers: Vec<String>,
}

impl Stage {
    pub fn new(
        pictures: Arc<dyn Pictures>,
        films: Arc<dyn Films>,
        engine: impl Engine + 'static,
    ) -> Stage {
        let cx = TestAppContext::single();
        let engine = Rc::new(Bridge {
            engine: Box::new(engine),
            on_their_way: RefCell::default(),
            visits: RefCell::default(),
            waits: RefCell::default(),
        });
        let (for_bar, for_studio) = (engine.clone(), engine.clone());
        let (overlay, studio) = cx.update(|cx| {
            let home = preferences(Rc::new(FakeHome::default()), cx);
            let options = Options { events: false };
            let overlay = cx.new(|cx| Overlay::new(&options, for_bar, home.clone(), Ok(()), cx));
            let studio = cx.new(|_| Studio::new(pictures, films, for_studio, home));
            studio.update(cx, |studio, _| videos::has_one_display(studio));
            app::connect(studio.clone(), &overlay, cx);
            (overlay, studio)
        });
        cx.run_until_parked();
        Stage {
            cx,
            overlay,
            studio,
            engine,
        }
    }

    /// Typed into the bar, which is for the app behind it and never for a window of openctrl.
    pub fn types(&mut self, words: &str) {
        let words = words.to_owned();
        self.overlay
            .update(&mut self.cx, |overlay, cx| overlay.open_with(words, cx));
        self.cx.run_until_parked();
        let bar = self.bar().unwrap();
        self.cx.simulate_keystrokes(bar.into(), "enter");
        self.goes_on();
    }

    /// Said aloud. If one of its windows is in front, that one hears it first.
    pub fn hears(&mut self, words: impl Into<Wish>) {
        self.hears_words(words.into());
        self.goes_on();
    }

    /// Nothing that the engine shows has arrived yet.
    fn hears_words(&mut self, wish: Wish) {
        let front = self.cx.update(|cx| cx.active_window());
        self.hear(Moment::Starting);
        // The bar only floats above the others, but here every new window is the active one.
        if let Some(front) = front {
            let _ = front.update(&mut self.cx, |_, window, _| window.activate_window());
            self.cx.run_until_parked();
        }
        self.hear(Moment::Over(wish));
    }

    fn hear(&mut self, moment: Moment) {
        self.overlay.update(&mut self.cx, |overlay, cx| {
            assert!(overlay.hear(moment, cx), "nobody listens");
        });
        self.cx.run_until_parked();
    }

    /// Said with the keys held. The speech service does not take its key any more, and this computer has understood the words.
    pub fn hears_without_the_service(&mut self, words: &str) {
        self.hears_words(words.into());
        self.hear(Moment::Instead(NoService::KeyRefused));
        self.goes_on();
    }

    /// Whether the person can read that the speech service does not work.
    pub fn tells_of_the_service(&mut self) -> bool {
        self.goes_on();
        let Some(bar) = self.bar() else {
            return false;
        };
        let mut view = VisualTestContext::from_window(bar.into(), &self.cx);
        let mut stands = |name| view.debug_bounds(name).is_some();
        // While a task runs, it is the line below that.
        stands("about the words") || stands("why it does not listen")
    }

    /// Presses what has this name in the window in front, such as "Copy".
    pub fn clicks(&mut self, name: &'static str) {
        self.clicks_times(name, 1);
    }

    pub fn double_clicks(&mut self, name: &'static str) {
        self.clicks_times(name, 2);
    }

    fn clicks_times(&mut self, name: &'static str, times: usize) {
        let window = self.cx.update(|cx| cx.active_window()).unwrap();
        let mut view = VisualTestContext::from_window(window, &self.cx);
        // High enough for everything in it, so nobody has to scroll.
        view.simulate_resize(size(px(1440.0), px(2000.0)));
        let bounds = view.debug_bounds(name);
        let middle = bounds.unwrap_or_else(|| panic!("no {name}")).center();
        for click_count in 1..=times {
            view.simulate_event(MouseDownEvent {
                position: middle,
                click_count,
                ..MouseDownEvent::default()
            });
            view.simulate_event(MouseUpEvent {
                position: middle,
                click_count,
                ..MouseUpEvent::default()
            });
        }
        self.goes_on();
    }

    /// With the button of the window.
    pub fn closes_editor(&mut self) {
        let window = self.window::<PhotoWindow>().expect("the editor is open");
        let close = |_: &mut PhotoWindow, window: &mut Window, _: &mut Context<PhotoWindow>| {
            window.remove_window();
        };
        window.update(&mut self.cx, close).unwrap();
        self.goes_on();
    }

    /// The person chooses this one in the window of the system.
    pub fn chooses_file(&mut self, file: PathBuf) {
        assert!(self.cx.did_prompt_for_paths(), "nobody asked for a file");
        self.cx.simulate_path_prompt_response(|_| Some(vec![file]));
        self.goes_on();
    }

    /// Waits for what the engine does on its own threads.
    #[track_caller]
    pub fn until(&mut self, what: &str, is_so: impl Fn(&mut Stage) -> bool) {
        let end = Instant::now() + LONGEST;
        while !is_so(self) {
            if Instant::now() >= end {
                let (line, rests) = (self.line(), self.is_at_rest());
                panic!("never: {what}. The bar says: {line}. Nothing is under way: {rests}");
            }
            if !self.goes_on() {
                sleep(STEP);
                // Recordings go on in the time of the computer, and the windows only in that of the test.
                self.cx.executor().advance_clock(STEP);
            }
        }
    }

    /// Everything that can go on does. Returns whether the engine had something to show.
    fn goes_on(&mut self) -> bool {
        self.cx.run_until_parked();
        let mut came = false;
        while self.engine.brings() {
            came = true;
            self.cx.run_until_parked();
        }
        came
    }

    fn window<V: Render>(&self) -> Option<WindowHandle<V>> {
        let windows = self.cx.windows().into_iter();
        let mut windows = windows.filter_map(|window| window.downcast());
        let only = windows.next();
        assert!(windows.next().is_none(), "one at a time");
        only
    }

    fn bar(&self) -> Option<WindowHandle<Bar>> {
        self.window()
    }

    fn is_in_front(&mut self, window: Option<AnyWindowHandle>) -> bool {
        let front = self.cx.update(|cx| cx.active_window());
        window.is_some() && window.map(|it| it.window_id()) == front.map(|it| it.window_id())
    }

    /// What stands in the bar. Nothing if it shows something else than a line.
    pub fn line(&mut self) -> String {
        match self.scene() {
            Some(Scene::Done { text, .. } | Scene::Offer { text, .. }) => text,
            Some(Scene::Answer { title, text, .. } | Scene::Problem { title, text, .. }) => {
                format!("{title}: {text}")
            }
            Some(Scene::Question { title, .. }) => title,
            _ => String::new(),
        }
    }

    /// What a task waits for until it goes on by itself.
    pub fn waits_for(&mut self) -> Option<String> {
        match self.scene() {
            Some(Scene::Paused(progress)) => progress.waits_for,
            _ => None,
        }
    }

    fn scene(&mut self) -> Option<Scene> {
        let bar = self.bar()?;
        let scene = bar.update(&mut self.cx, |bar, _, _| bar.scene().cloned());
        scene.ok().flatten()
    }

    /// Whether a command still runs. What it does can be there a moment before it ends. Once it has, the bar shows what came of it.
    pub fn works(&mut self) -> bool {
        let works = self.engine.is_working();
        self.goes_on();
        works
    }

    /// What it asks right now.
    pub fn question(&mut self) -> Option<Question> {
        match self.scene()? {
            Scene::Question {
                title,
                about,
                choices,
                ..
            } => Some(Question {
                title,
                about,
                answers: choices.into_iter().map(|it| it.label).collect(),
            }),
            _ => None,
        }
    }

    /// The titles of everything so far that did not go on without the person: each question, each pause and each problem. One that came
    /// back counts again.
    pub fn waited_for(&self) -> Vec<String> {
        self.engine.waits.borrow().clone()
    }

    /// How many steps the end of an order shows, and how many of them are done.
    pub fn steps(&mut self) -> Option<(usize, usize)> {
        match self.scene()? {
            Scene::Done { progress, .. } => Some((progress.finished(), progress.steps.len())),
            _ => None,
        }
    }

    pub fn has_editor(&mut self) -> bool {
        self.window::<PhotoWindow>().is_some()
    }

    pub fn editor_is_in_front(&mut self) -> bool {
        let window = self.window::<PhotoWindow>().map(Into::into);
        self.is_in_front(window)
    }

    pub fn library_is_in_front(&mut self) -> bool {
        let window = self.window::<LibraryWindow>().map(Into::into);
        self.is_in_front(window)
    }

    /// The person goes to another app, or one comes to the front by itself. Every window stays open behind it.
    pub fn another_app_comes_to_the_front(&mut self) {
        let front = self.cx.update(|cx| cx.active_window());
        if let Some(front) = front {
            VisualTestContext::from_window(front, &self.cx).deactivate_window();
        }
        self.goes_on();
    }

    fn in_editor<R>(&mut self, read: impl FnOnce(&PhotoWindow) -> R) -> R {
        let window = self.window::<PhotoWindow>().expect("the editor is open");
        window.read_with(&self.cx, |photo, _| read(photo)).unwrap()
    }

    /// Such as "Arrow Save" and "Hide Black out", as they stand in the list.
    pub fn marks(&mut self) -> Vec<String> {
        self.in_editor(PhotoWindow::marks_in_words)
    }

    /// As the editor would keep it now.
    pub fn sheet(&mut self) -> Sheet {
        self.in_editor(PhotoWindow::sheet_to_keep)
    }

    /// The names in the library, in the order of their numbers.
    pub fn library(&mut self) -> Vec<String> {
        let window = self.window::<LibraryWindow>();
        let window = window.expect("the library is open");
        window
            .read_with(&self.cx, |library, _| library.names())
            .unwrap()
    }

    /// By the clock of the windows, so nobody really waits.
    pub fn waits(&mut self, time: Duration) {
        // In steps, because what happens after one pause may wait for the next.
        for _ in 0..time.as_secs() {
            self.cx.executor().advance_clock(Duration::from_secs(1));
            self.goes_on();
        }
    }

    /// openctrl ends, as if the person quits with the menu.
    pub fn quits(mut self) {
        self.cx.update(quit::quit);
        self.goes_on();
        self.cx.quit();
    }
}

/// The engine, and what it shows on its way to the windows.
struct Bridge {
    engine: Box<dyn Engine>,
    on_their_way: RefCell<Vec<(Show, Scenes)>>,
    /// Where the work of others comes from, and where the bar waits for it.
    visits: RefCell<Option<(UnboundedReceiver<Scenes>, UnboundedSender<Scenes>)>>,
    /// See [`Stage::waited_for`].
    waits: RefCell<Vec<String>>,
}

/// What it says while it does not go on without the person.
fn waits_for(scene: &Scene) -> Option<String> {
    match scene {
        Scene::Question { title, .. } | Scene::Problem { title, .. } => Some(title.clone()),
        Scene::Paused(_) => Some("Paused".into()),
        Scene::Numbers(_) => Some("Which one?".into()),
        _ => None,
    }
}

type Scenes = UnboundedReceiver<Scene>;

impl Bridge {
    /// For the engine instead of this one.
    fn across(&self, show: Show) -> Show {
        let (ours, scenes) = Show::new();
        self.on_their_way.borrow_mut().push((show, scenes));
        ours
    }

    /// Whether there was anything. As soon as nobody looks at one any more, the engine notices that, too.
    fn brings(&self) -> bool {
        let mut came = self.brings_visits();
        self.on_their_way.borrow_mut().retain_mut(|(show, scenes)| {
            while let Ok(scene) = scenes.try_recv() {
                came = true;
                self.waits.borrow_mut().extend(waits_for(&scene));
                if !show.scene(scene) {
                    return false;
                }
            }
            true
        });
        came
    }

    fn brings_visits(&self) -> bool {
        let mut came = false;
        if let Some((visits, bar)) = &mut *self.visits.borrow_mut() {
            while let Ok(scenes) = visits.try_recv() {
                came = true;
                let (show, for_bar) = Show::new();
                let _ = bar.unbounded_send(for_bar); // without a bar nobody looks, and that is what the engine hears then
                self.on_their_way.borrow_mut().push((show, scenes));
            }
        }
        came
    }
}

impl Engine for Bridge {
    fn suggest(&self, text: &str) -> Vec<Suggestion> {
        self.engine.suggest(text)
    }

    fn submit(&self, wish: &Wish, show: Show) {
        self.engine.submit(wish, self.across(show));
    }

    fn press(&self, action: Action) {
        self.engine.press(action);
    }

    fn can_show(&self) -> bool {
        self.engine.can_show()
    }

    fn choose_aloud(&self, choice: usize) {
        self.engine.choose_aloud(choice);
    }

    fn is_working(&self) -> bool {
        self.engine.is_working()
    }

    fn has_agent(&self) -> bool {
        self.engine.has_agent()
    }

    fn answer(&self, wish: &Wish) {
        self.engine.answer(wish);
    }

    fn is_used(&self, used: bool) {
        self.engine.is_used(used);
    }

    fn hears(&self, words: &str, rests: bool) {
        self.engine.hears(words, rests);
    }

    fn is_unfinished(&self) -> bool {
        self.engine.is_unfinished()
    }

    fn asked_back(&self) -> bool {
        self.engine.asked_back()
    }

    fn app_asks(&self) -> bool {
        self.engine.app_asks()
    }

    fn has_typed(&self) -> bool {
        self.engine.has_typed()
    }

    fn numbers_left(&self) {
        self.engine.numbers_left();
    }

    fn wait(&self) -> bool {
        self.engine.wait()
    }

    fn answers_between(&self, wish: &Wish) -> bool {
        self.engine.answers_between(wish)
    }

    fn add(&self, wish: &Wish) -> bool {
        self.engine.add(wish)
    }

    fn beside(&self, wish: &Wish, show: Show) -> bool {
        self.engine.beside(wish, self.across(show))
    }

    fn visits(&self) -> Option<UnboundedReceiver<Scenes>> {
        let (send, for_bar) = unbounded();
        *self.visits.borrow_mut() = Some((self.engine.visits()?, send));
        Some(for_bar)
    }

    fn take(&self, take: &Take, more: &str, show: Show) {
        self.engine.take(take, more, self.across(show));
    }

    fn insert(&self, picture: &Finished, show: Show) {
        self.engine.insert(picture, self.across(show));
    }

    fn send(&self, wish: &Wish, picture: &Finished, show: Show) {
        self.engine.send(wish, picture, self.across(show));
    }

    fn orders(&self, asked: &AskedOfEditor, show: Show) {
        self.engine.orders(asked, self.across(show));
    }

    fn video(&self, about: AboutVideo, show: Show) {
        self.engine.video(about, self.across(show));
    }
}
