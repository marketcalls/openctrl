//! Looks for a new version once a day, and installs it when the person says so.

use crate::home::Preferences;
use crate::quit;
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{App, AppContext, Context, Entity, EventEmitter, Task};
use std::rc::Rc;
use std::time::Duration;

/// Takes a while, so it never runs on the main thread.
pub type Job<T> = Box<dyn FnOnce() -> T + Send>;

/// What the app does about new versions. Every problem is in words for the person.
pub trait Updater {
    /// The one that runs, such as `0.1.0`.
    fn version(&self) -> String;

    /// What went wrong when the last update was installed, if it was a moment ago.
    fn failed(&self) -> Option<String>;

    /// Within the last day, also before this start.
    fn looked_today(&self) -> bool;

    fn look(&self) -> Job<Result<Option<NewVersion>, String>>;

    /// Loads the version that was found and puts it in the place of this one. Tells how many percent are here.
    fn install(&self, so_far: Box<dyn Fn(u8) + Send>) -> Job<Result<(), String>>;

    /// Starts what is in this place now, and waits until it runs. Afterwards this process has to end. `listens` says that the
    /// person speaks to the bar without a key, so the next one has to bring it back.
    fn hand_over(&self, listens: bool) -> Job<()>;

    /// An update a moment ago ended the listening, and nobody may be able to press a key.
    fn comes_back(&self) -> bool {
        false
    }

    /// Starts this version once more, because a permission counts only then. It says whether that worked, and then this process has
    /// to end. `listens` is as for a new version.
    fn open_again(&self, listens: bool) -> Job<bool>;

    /// `open_again` has started this one.
    fn was_opened_again(&self) -> bool {
        false
    }

    /// This one goes on for one that had a fault a moment ago.
    fn had_a_fault(&self) -> bool {
        false
    }

    /// That one was in the middle of a task.
    fn broke_off(&self) -> bool {
        false
    }

    fn open_download_page(&self);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewVersion {
    pub version: String,
    pub notes: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Known {
    Nothing,
    Looking,
    /// There is no newer one.
    Newest,
    New(NewVersion),
    Loading(NewVersion, u8),
    /// It is in its place, and waits for the end of a task.
    Waiting(NewVersion),
    Problem(String),
}

/// What the bar says about new versions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    /// Found, and the person can have it now.
    Ready(String),
    Loading(String, u8),
    /// It is here, and starts when the task has ended.
    Waiting(String),
    /// Not installed, and why.
    Failed(String),
}

/// The new version starts in a moment. It needs the keys and the icon that this one still holds.
pub struct Leaving;

pub struct Updates {
    updater: Rc<dyn Updater>,
    known: Known,
    /// The problem is about an update that the person wanted, and not only about looking for one.
    not_installed: bool,
    /// Whether a task runs now.
    busy: Box<dyn Fn(&App) -> bool>,
    /// Whether the person speaks to the bar without a key.
    listens: Box<dyn Fn(&App) -> bool>,
    work: Task<()>,
    _daily: Task<()>,
}

impl EventEmitter<Leaving> for Updates {}

/// Not at once, because the first moments belong to the person.
const FIRST_LOOK: Duration = Duration::from_secs(60);
const NEXT_LOOK: Duration = Duration::from_secs(60 * 60);
const TASK_ENDED: Duration = Duration::from_millis(500);

impl Updates {
    pub fn new(
        updater: Rc<dyn Updater>,
        preferences: Entity<Preferences>,
        busy: impl Fn(&App) -> bool + 'static,
        listens: impl Fn(&App) -> bool + 'static,
        cx: &mut Context<Self>,
    ) -> Updates {
        let failed = updater.failed();
        let not_installed = failed.is_some();
        let known = failed.map_or(Known::Nothing, Known::Problem);
        Updates {
            updater,
            known,
            not_installed,
            busy: Box::new(busy),
            listens: Box::new(listens),
            work: Task::ready(()),
            _daily: Self::daily(preferences, cx),
        }
    }

    fn daily(preferences: Entity<Preferences>, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let mut wait = FIRST_LOOK;
            loop {
                cx.background_executor().timer(wait).await;
                wait = NEXT_LOOK;
                let looked = this.update(cx, |this, cx| {
                    let wanted = preferences.read(cx).settings().check_for_updates;
                    let free = match this.known {
                        Known::Nothing | Known::Newest | Known::New(_) => true,
                        // Without internet, for example. An update that the person wanted stays until they have seen what came of it.
                        Known::Problem(_) => !this.not_installed,
                        _ => false,
                    };
                    if wanted && free && !this.updater.looked_today() {
                        this.look_as(false, cx);
                    }
                });
                if looked.is_err() {
                    return; // the app quits
                }
            }
        })
    }

    pub fn known(&self) -> &Known {
        &self.known
    }

    /// It ends with a new start by itself.
    pub fn is_installing(&self) -> bool {
        matches!(self.known, Known::Loading(..) | Known::Waiting(_))
    }

    /// Only what the person should hear without having asked.
    pub fn news(&self) -> Option<News> {
        match &self.known {
            Known::New(new) => Some(News::Ready(new.version.clone())),
            Known::Loading(new, percent) => Some(News::Loading(new.version.clone(), *percent)),
            Known::Waiting(new) => Some(News::Waiting(new.version.clone())),
            Known::Problem(why) if self.not_installed => Some(News::Failed(why.clone())),
            _ => None,
        }
    }

    pub fn updater(&self) -> &Rc<dyn Updater> {
        &self.updater
    }

    /// The person wants to know now.
    pub fn look(&mut self, cx: &mut Context<Self>) {
        if self.known != Known::Looking && !self.is_installing() {
            self.look_as(true, cx);
        }
    }

    /// If nobody asked, nobody sees it either, and a problem changes nothing.
    fn look_as(&mut self, asked: bool, cx: &mut Context<Self>) {
        let look = self.updater.look();
        if asked {
            self.set(Known::Looking, cx);
        }
        self.work = cx.spawn(async move |this, cx| {
            let found = cx.background_spawn(async move { look() }).await;
            let known = match found {
                Ok(Some(new)) => Known::New(new),
                Ok(None) => Known::Newest,
                Err(problem) if asked => Known::Problem(problem),
                Err(_) => return,
            };
            let _ = this.update(cx, |this, cx| this.set(known, cx));
        });
    }

    /// Only ever after a click.
    pub fn install(&mut self, cx: &mut Context<Self>) {
        let Known::New(new) = self.known.clone() else {
            return;
        };
        let (send, mut parts) = unbounded();
        let install = self.updater.install(Box::new(move |percent| {
            let _ = send.unbounded_send(percent); // fails only while the app quits
        }));
        self.set(Known::Loading(new.clone(), 0), cx);
        self.work = cx.spawn(async move |this, cx| {
            let installed = cx.background_spawn(async move { install() });
            while let Some(percent) = parts.next().await {
                let known = Known::Loading(new.clone(), percent);
                let _ = this.update(cx, |this, cx| this.set(known, cx));
            }
            if let Err(problem) = installed.await {
                let _ = this.update(cx, |this, cx| {
                    this.set(Known::Problem(problem), cx);
                    this.not_installed = true;
                });
                return;
            }
            let _ = this.update(cx, |this, cx| this.set(Known::Waiting(new), cx));
            while let Ok(true) = this.read_with(cx, |this, cx| (this.busy)(cx)) {
                cx.background_executor().timer(TASK_ENDED).await;
            }
            cx.update(quit::keep).await;
            let hand_over = this.update(cx, |this, cx| {
                let listens = (this.listens)(cx);
                cx.emit(Leaving);
                this.updater.hand_over(listens)
            });
            if let Ok(hand_over) = hand_over {
                cx.background_spawn(async move { hand_over() }).await;
                cx.update(quit::quit);
            }
        });
    }

    pub fn not_now(&mut self, cx: &mut Context<Self>) {
        if matches!(self.known, Known::New(_) | Known::Problem(_)) {
            self.set(Known::Nothing, cx);
        }
    }

    fn set(&mut self, known: Known, cx: &mut Context<Self>) {
        self.known = known;
        self.not_installed = false;
        cx.notify();
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::home::tests::{FakeHome, preferences};
    use crate::studio::tests::FakePictures;
    use gpui::TestAppContext;
    use openctrl_core::settings::Settings;
    use std::cell::Cell;
    use std::sync::{Arc, Mutex};

    pub struct FakeUpdater {
        pub finds: Result<Option<NewVersion>, String>,
        pub installs: Result<(), String>,
        pub looked: Cell<bool>,
        pub failed: Option<String>,
        pub comes_back: bool,
        pub was_opened_again: bool,
        pub had_a_fault: bool,
        pub broke_off: bool,
        /// The system does not start it a second time.
        pub cannot_open_again: bool,
        /// Everything it did, in order.
        pub did: Arc<Mutex<Vec<&'static str>>>,
        /// A library that wants to know when there is another openctrl.
        pub library: Option<Arc<FakePictures>>,
    }

    impl FakeUpdater {
        /// "another openctrl" stands between what this one did before and afterwards.
        fn another(&self) -> impl FnOnce() + Send + use<> {
            let library = self.library.clone();
            move || {
                if let Some(library) = library {
                    library.did.lock().unwrap().push("another openctrl".into());
                }
            }
        }
    }

    impl Default for FakeUpdater {
        fn default() -> Self {
            FakeUpdater {
                finds: Ok(None),
                installs: Ok(()),
                looked: Cell::new(false),
                failed: None,
                comes_back: false,
                was_opened_again: false,
                had_a_fault: false,
                broke_off: false,
                cannot_open_again: false,
                did: Arc::default(),
                library: None,
            }
        }
    }

    impl Updater for FakeUpdater {
        fn version(&self) -> String {
            "0.1.0".into()
        }

        fn failed(&self) -> Option<String> {
            self.failed.clone()
        }

        fn comes_back(&self) -> bool {
            self.comes_back
        }

        fn was_opened_again(&self) -> bool {
            self.was_opened_again
        }

        fn had_a_fault(&self) -> bool {
            self.had_a_fault
        }

        fn broke_off(&self) -> bool {
            self.broke_off
        }

        fn looked_today(&self) -> bool {
            self.looked.get()
        }

        fn look(&self) -> Job<Result<Option<NewVersion>, String>> {
            self.looked.set(self.finds.is_ok()); // without an answer, the day does not count
            let (finds, did) = (self.finds.clone(), self.did.clone());
            Box::new(move || {
                did.lock().unwrap().push("look");
                finds
            })
        }

        fn install(&self, so_far: Box<dyn Fn(u8) + Send>) -> Job<Result<(), String>> {
            let (installs, did) = (self.installs.clone(), self.did.clone());
            Box::new(move || {
                so_far(40);
                did.lock().unwrap().push("install");
                installs
            })
        }

        fn hand_over(&self, listens: bool) -> Job<()> {
            let did = self.did.clone();
            let what = match listens {
                true => "hand over and listen",
                false => "hand over",
            };
            let another = self.another();
            Box::new(move || {
                another();
                did.lock().unwrap().push(what);
            })
        }

        fn open_again(&self, listens: bool) -> Job<bool> {
            let (did, works) = (self.did.clone(), !self.cannot_open_again);
            let what = match listens {
                true => "open again and listen",
                false => "open again",
            };
            let another = self.another();
            Box::new(move || {
                another();
                did.lock().unwrap().push(what);
                works
            })
        }

        fn open_download_page(&self) {
            self.did.lock().unwrap().push("page");
        }
    }

    pub fn new_version() -> NewVersion {
        NewVersion {
            version: "0.1.1".into(),
            notes: "Faster.".into(),
        }
    }

    /// For windows that show them. No task runs.
    pub fn updates(
        updater: Rc<FakeUpdater>,
        preferences: &Entity<Preferences>,
        cx: &mut App,
    ) -> Entity<Updates> {
        cx.new(|cx| Updates::new(updater, preferences.clone(), |_| false, |_| false, cx))
    }

    struct Desk {
        updates: Entity<Updates>,
        updater: Rc<FakeUpdater>,
        busy: Rc<Cell<bool>>,
        listens: Rc<Cell<bool>>,
        left: Rc<Cell<usize>>,
    }

    impl Desk {
        fn new(updater: FakeUpdater, settings: Settings, cx: &mut TestAppContext) -> Desk {
            let updater = Rc::new(updater);
            let busy = Rc::new(Cell::new(false));
            let listens = Rc::new(Cell::new(false));
            let left = Rc::new(Cell::new(0));
            let (for_updates, is_busy) = (updater.clone(), busy.clone());
            let is_heard = listens.clone();
            let updates = cx.update(|cx| {
                let home = FakeHome {
                    first: settings,
                    ..FakeHome::default()
                };
                let preferences = preferences(Rc::new(home), cx);
                let busy = move |_: &App| is_busy.get();
                let listens = move |_: &App| is_heard.get();
                cx.new(|cx| Updates::new(for_updates, preferences, busy, listens, cx))
            });
            let count = left.clone();
            cx.update(|cx| {
                cx.subscribe(&updates, move |_, _: &Leaving, _| {
                    count.set(count.get() + 1)
                })
                .detach();
            });
            Desk {
                updates,
                updater,
                busy,
                listens,
                left,
            }
        }

        fn known(&self, cx: &TestAppContext) -> Known {
            self.updates
                .read_with(cx, |updates, _| updates.known().clone())
        }

        fn did(&self) -> Vec<&'static str> {
            self.updater.did.lock().unwrap().clone()
        }

        fn wait(&self, time: Duration, cx: &mut TestAppContext) {
            cx.executor().advance_clock(time);
            cx.run_until_parked();
        }

        fn look(&self, cx: &mut TestAppContext) {
            self.updates.update(cx, |updates, cx| updates.look(cx));
            cx.run_until_parked();
        }

        fn install(&self, cx: &mut TestAppContext) {
            self.updates.update(cx, |updates, cx| updates.install(cx));
            cx.run_until_parked();
        }
    }

    fn with_new_version() -> FakeUpdater {
        FakeUpdater {
            finds: Ok(Some(new_version())),
            ..FakeUpdater::default()
        }
    }

    #[gpui::test]
    fn looks_once_a_day_by_itself(cx: &mut TestAppContext) {
        let desk = Desk::new(with_new_version(), Settings::default(), cx);
        desk.wait(Duration::from_secs(30), cx);
        assert!(desk.did().is_empty());
        desk.wait(Duration::from_secs(31), cx);
        assert_eq!(desk.did(), ["look"]);
        assert_eq!(desk.known(cx), Known::New(new_version()));
        for _ in 0..5 {
            desk.wait(NEXT_LOOK, cx);
        }
        assert_eq!(
            desk.did(),
            ["look"],
            "not twice on the same day, and nothing installed"
        );
        desk.updater.looked.set(false); // the next day
        desk.wait(NEXT_LOOK, cx);
        assert_eq!(desk.did(), ["look", "look"]);
    }

    #[gpui::test]
    fn never_looks_by_itself_when_that_is_off(cx: &mut TestAppContext) {
        let settings = Settings {
            check_for_updates: false,
            ..Settings::default()
        };
        let desk = Desk::new(with_new_version(), settings, cx);
        for _ in 0..30 {
            desk.wait(NEXT_LOOK, cx);
        }
        assert!(desk.did().is_empty());
        desk.look(cx);
        assert_eq!(desk.known(cx), Known::New(new_version()));
    }

    #[gpui::test]
    fn only_the_person_hears_that_a_look_failed(cx: &mut TestAppContext) {
        let updater = FakeUpdater {
            finds: Err("Are you online?".into()),
            ..FakeUpdater::default()
        };
        let desk = Desk::new(updater, Settings::default(), cx);
        desk.wait(FIRST_LOOK, cx);
        assert_eq!(desk.did(), ["look"]);
        assert_eq!(desk.known(cx), Known::Nothing);
        desk.look(cx);
        assert_eq!(desk.known(cx), Known::Problem("Are you online?".into()));
    }

    /// openctrl can run for weeks after that.
    #[gpui::test]
    fn a_look_that_failed_does_not_end_the_daily_look(cx: &mut TestAppContext) {
        let updater = FakeUpdater {
            finds: Err("Are you online?".into()),
            ..FakeUpdater::default()
        };
        let desk = Desk::new(updater, Settings::default(), cx);
        desk.look(cx);
        desk.wait(FIRST_LOOK, cx);
        desk.wait(NEXT_LOOK, cx);
        assert_eq!(desk.did(), ["look"; 3]);
        // It stays until there is something else to say.
        assert_eq!(desk.known(cx), Known::Problem("Are you online?".into()));
    }

    /// The person wanted this one, so they have to see what came of it.
    #[gpui::test]
    fn a_failed_update_stays_until_the_person_has_seen_it(cx: &mut TestAppContext) {
        let why = "The file is not the one we signed.";
        let updater = FakeUpdater {
            installs: Err(why.into()),
            ..with_new_version()
        };
        let desk = Desk::new(updater, Settings::default(), cx);
        desk.look(cx);
        desk.install(cx);
        let did = desk.did().len();
        desk.updater.looked.set(false); // the next day
        desk.wait(FIRST_LOOK, cx);
        desk.wait(NEXT_LOOK, cx);
        assert_eq!(desk.did().len(), did);
        assert_eq!(desk.known(cx), Known::Problem(why.into()));
    }

    #[gpui::test]
    fn the_bar_hears_what_the_person_did_not_ask_for(cx: &mut TestAppContext) {
        let news = |desk: &Desk, cx: &mut TestAppContext| {
            desk.updates.read_with(cx, |updates, _| updates.news())
        };
        let desk = Desk::new(with_new_version(), Settings::default(), cx);
        assert_eq!(news(&desk, cx), None);
        desk.wait(FIRST_LOOK, cx);
        assert_eq!(news(&desk, cx), Some(News::Ready("0.1.1".into())));
        desk.updates.update(cx, |updates, cx| updates.not_now(cx));
        assert_eq!(news(&desk, cx), None);

        // Whoever looks in the settings reads there that it did not work.
        let updater = FakeUpdater {
            finds: Err("Are you online?".into()),
            ..FakeUpdater::default()
        };
        let desk = Desk::new(updater, Settings::default(), cx);
        desk.look(cx);
        assert_eq!(news(&desk, cx), None);

        let updater = FakeUpdater {
            installs: Err("The file is not the one we signed.".into()),
            ..with_new_version()
        };
        let desk = Desk::new(updater, Settings::default(), cx);
        desk.look(cx);
        desk.install(cx);
        let failed = Some(News::Failed("The file is not the one we signed.".into()));
        assert_eq!(news(&desk, cx), failed);
        desk.look(cx);
        assert_eq!(news(&desk, cx), Some(News::Ready("0.1.1".into())));

        // At the start after an update that did not work.
        let updater = FakeUpdater {
            failed: Some("It did not start.".into()),
            ..FakeUpdater::default()
        };
        let desk = Desk::new(updater, Settings::default(), cx);
        assert_eq!(
            news(&desk, cx),
            Some(News::Failed("It did not start.".into()))
        );
        desk.updates.update(cx, |updates, cx| updates.not_now(cx));
        assert_eq!(news(&desk, cx), None);
    }

    #[gpui::test]
    fn installs_after_a_click_and_makes_room_for_the_new_one(cx: &mut TestAppContext) {
        let desk = Desk::new(with_new_version(), Settings::default(), cx);
        desk.install(cx);
        assert!(desk.did().is_empty(), "there is nothing to install yet");
        desk.look(cx);
        desk.install(cx);
        assert_eq!(desk.did(), ["look", "install", "hand over"]);
        assert_eq!(desk.left.get(), 1);
    }

    /// Loading can take minutes, so only the last moment counts.
    #[gpui::test]
    fn the_new_version_hears_that_the_person_speaks_to_the_bar(cx: &mut TestAppContext) {
        let desk = Desk::new(with_new_version(), Settings::default(), cx);
        desk.look(cx);
        desk.busy.set(true);
        desk.install(cx);
        desk.listens.set(true);
        desk.busy.set(false);
        desk.wait(TASK_ENDED, cx);
        assert_eq!(desk.did(), ["look", "install", "hand over and listen"]);
    }

    #[gpui::test]
    fn a_task_can_finish_first(cx: &mut TestAppContext) {
        let desk = Desk::new(with_new_version(), Settings::default(), cx);
        desk.look(cx);
        desk.busy.set(true);
        desk.install(cx);
        desk.wait(Duration::from_secs(600), cx);
        assert_eq!(desk.did(), ["look", "install"]);
        assert_eq!(desk.known(cx), Known::Waiting(new_version()));
        let news = desk.updates.read_with(cx, |updates, _| updates.news());
        assert_eq!(news, Some(News::Waiting("0.1.1".into())));
        assert_eq!(desk.left.get(), 0);
        desk.busy.set(false);
        desk.wait(TASK_ENDED, cx);
        assert_eq!(desk.did(), ["look", "install", "hand over"]);
        assert_eq!(desk.left.get(), 1);
    }

    #[gpui::test]
    fn nothing_changes_if_it_cannot_be_installed(cx: &mut TestAppContext) {
        let updater = FakeUpdater {
            installs: Err("Not the one we signed.".into()),
            ..with_new_version()
        };
        let desk = Desk::new(updater, Settings::default(), cx);
        desk.look(cx);
        desk.install(cx);
        assert_eq!(
            desk.known(cx),
            Known::Problem("Not the one we signed.".into())
        );
        assert_eq!(desk.did(), ["look", "install"]);
        assert_eq!(desk.left.get(), 0);
        // And the person can try it again.
        desk.look(cx);
        assert_eq!(desk.known(cx), Known::New(new_version()));
    }

    #[gpui::test]
    fn not_now_leaves_it_alone(cx: &mut TestAppContext) {
        let desk = Desk::new(with_new_version(), Settings::default(), cx);
        desk.look(cx);
        desk.updates.update(cx, |updates, cx| updates.not_now(cx));
        assert_eq!(desk.known(cx), Known::Nothing);
        assert_eq!(desk.did(), ["look"]);
    }
}
