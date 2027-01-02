//! Starts everything that a person sees, and keeps it as long as the app runs.

use crate::bubble::{Bubbles, WantsPart};
use crate::engine::Engine;
use crate::events::Events;
use crate::home::{Changed, Home, OpenAgain, Preferences};
use crate::menu_bar::{MenuBar, MenuChoice, MenuChoices};
use crate::overlay::{Back, Listens, Options, Overlay, Update, WantsSettings};
use crate::own;
use crate::quit;
use crate::settings::{self, Page, SettingsWindow, View};
use crate::setup::{self, SetupWindow, Wants};
use crate::shortcut::Shortcut;
use crate::studio::{Films, Pictures, Plays, Studio};
use crate::updates::{Leaving, Updater, Updates};
use crate::voice::{Aim, Ears};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use futures::stream::select;
use gpui::{
    ActivationPolicy, App, AppContext, Bounds, Context, Entity, QuitMode, Task, Window,
    WindowBounds, WindowHandle,
};
use openctrl_core::Part;
use openctrl_core::settings::Keys;
use std::rc::Rc;
use std::sync::Arc;

/// What the app does for the UI.
pub struct Parts<E, H, U, L> {
    pub engine: E,
    pub home: H,
    pub updater: U,
    pub ears: L,
    /// The engine has the same one.
    pub pictures: Arc<dyn Pictures>,
    /// The engine and the ears have the same one.
    pub films: Arc<dyn Films>,
}

/// Runs the app until it quits. `started_again` says that the person started it once more, because they did not see that it runs.
/// `ready` is called when a person could use it.
pub fn run(
    options: Options,
    parts: Parts<
        impl Engine + 'static,
        impl Home + 'static,
        impl Updater + 'static,
        impl Ears + 'static,
    >,
    started_again: UnboundedReceiver<()>,
    ready: impl FnOnce() + 'static,
) {
    let Parts {
        engine,
        home,
        updater,
        ears,
        pictures,
        films,
    } = parts;
    let app = gpui_platform::application().with_quit_mode(QuitMode::Explicit);
    // A Mac does not start an app twice, but tells the one that runs.
    let (reopen, reopened) = unbounded();
    app.on_reopen(move |_| {
        let _ = reopen.unbounded_send(());
    });
    let mut started_again = select(started_again, reopened);
    app.run(move |cx| {
        cx.set_activation_policy(ActivationPolicy::Accessory); // no Dock icon
        let (shortcut, mut presses) = Shortcut::new();
        let preferences = cx.new(|_| Preferences::new(Rc::new(home), Box::new(shortcut)));
        let works = preferences.update(cx, |preferences, _| match options.events {
            true => preferences.use_usual_shortcut(), // whoever measures presses that
            false => preferences.use_shortcut(),
        });
        let events = Events::new(options.events);
        match works {
            Ok(()) => events.started(preferences.read(cx).settings().asks),
            Err(_) => events.send("no_shortcut"),
        }
        let for_overlay = preferences.clone();
        let engine: Rc<dyn Engine> = Rc::new(engine);
        let for_bar = engine.clone();
        let overlay = cx.new(|cx| Overlay::new(&options, for_bar, for_overlay, works, cx));
        let studio = cx.new(|_| Studio::new(pictures, films, engine, preferences.clone()));
        connect(studio.clone(), &overlay, cx);
        if let Some(back) = Back::after(&updater) {
            let listens = updater.comes_back();
            overlay.update(cx, |overlay, _| overlay.come_back(back, listens));
        }
        let opened_again = updater.was_opened_again();
        let (for_updates, bar, ear) = (preferences.clone(), overlay.clone(), overlay.clone());
        let updates = cx.new(|cx| {
            let busy =
                move |cx: &App| bar.read(cx).is_working() || bar.read(cx).records_or_saves(cx);
            let listens = move |cx: &App| ear.read(cx).listened();
            Updates::new(Rc::new(updater), for_updates, busy, listens, cx)
        });
        let first_start = !preferences.read(cx).settings().first_start_done && !options.events;
        let ears: Rc<dyn Ears> = Rc::new(ears);
        tells_what_plays(&studio, ears.clone(), cx);
        listen(ears, &preferences, &overlay, cx);
        let menu = Box::new(|keys| Some(MenuBar::new(keys)));
        let windows = cx.new(|cx| Windows::new(preferences, updates, &overlay, menu, cx));
        windows.update(cx, |windows, cx| {
            windows.show_menu(cx);
            windows.watches(&studio, cx);
            if first_start {
                windows.setup(cx);
            } else if opened_again {
                windows.settings(Some(View::Permissions), cx); // where the person was
            }
        });
        cx.spawn(async move |cx| {
            // This also keeps the windows as long as the app runs.
            while let Some(()) = started_again.next().await {
                windows.update(cx, |windows, cx| windows.choose(MenuChoice::Open, cx));
            }
        })
        .detach();
        cx.spawn(async move |cx| {
            while let Some(()) = presses.next().await {
                overlay.update(cx, |overlay, cx| overlay.press(cx));
            }
        })
        .detach();
        ready();
    });
}

/// The bar keeps the studio, and with it its windows, as long as the app runs.
pub(crate) fn connect(studio: Entity<Studio>, overlay: &Entity<Overlay>, cx: &mut App) {
    quit::keep_before(studio.clone(), cx);
    overlay.update(cx, |overlay, cx| overlay.works_with(studio.clone(), cx));
    studio.update(cx, |studio, cx| {
        studio.starts(cx);
        studio.saves_drafts(cx);
    });
}

/// Or they would take a voice in a video for the person.
fn tells_what_plays(studio: &Entity<Studio>, ears: Rc<dyn Ears>, cx: &mut App) {
    cx.subscribe(studio, move |_, Plays(now), _| ears.plays(*now))
        .detach();
}

/// Shows what the person says where it will go.
fn listen(
    ears: Rc<dyn Ears>,
    preferences: &Entity<Preferences>,
    overlay: &Entity<Overlay>,
    cx: &mut App,
) {
    let Some(mut moments) = ears.moments() else {
        return;
    };
    let wishes = ears.clone();
    cx.subscribe(overlay, move |_, wish: &Listens, _| match wish {
        Listens::WithTheBar => wishes.listen(false),
        Listens::Asked => wishes.listen(true),
        Listens::Called => wishes.answer(),
        Listens::Not => wishes.rest(),
    })
    .detach();
    let (preferences, overlay) = (preferences.clone(), overlay.clone());
    let bubbles = cx.new(|_| Bubbles::new(preferences));
    let settings = overlay.clone();
    cx.subscribe(&bubbles, move |_, WantsPart(part): &WantsPart, cx| {
        settings.update(cx, |_, cx| cx.emit(WantsSettings(Some(*part))));
    })
    .detach();
    cx.spawn(async move |cx| {
        while let Some((aim, moment)) = moments.next().await {
            match aim {
                Aim::Field => bubbles.update(cx, |bubbles, cx| bubbles.hear(moment, cx)),
                Aim::Bar => {
                    let hear = |overlay: &mut Overlay, cx: &mut Context<Overlay>| {
                        (overlay.hear(moment, cx), overlay.at_work(cx))
                    };
                    let (is_seen, now) = overlay.update(cx, hear);
                    ears.at_work(now);
                    if !is_seen {
                        ears.stop();
                    }
                }
            }
        }
    })
    .detach();
}

/// The windows besides the bar. They exist only while they are shown.
struct Windows {
    preferences: Entity<Preferences>,
    updates: Entity<Updates>,
    overlay: Entity<Overlay>,
    welcome: Option<WindowHandle<SetupWindow>>,
    settings: Option<WindowHandle<SettingsWindow>>,
    make_menu: MakeMenu,
    menu: Option<MenuBar>,
    /// Then the menu has "Stop recording".
    records: bool,
    /// openctrl starts once more, and this one ends in a moment.
    opens_again: Option<Task<()>>,
}

/// Tests have none.
type MakeMenu = Box<dyn Fn(Keys) -> Option<(MenuBar, MenuChoices)>>;

// Why openctrl does not open again now.
const WORKS: &str = "A task still runs. Stop it or wait for its end, then click again.";
const RECORDS: &str =
    "A video is being recorded or saved. Say “stop”, or wait for its end, then click again.";
const INSTALLS: &str = "A new version is being installed. openctrl opens again by itself then.";
const BAR_USED: &str = "You still use the bar. Send or delete what stands there, then click again.";
const TYPED_IN_SETTINGS: &str = "Something that you typed in the settings is not saved yet. Save or delete it, then click again.";
const TYPED_IN_WELCOME: &str = "What you typed about your AI is not saved yet. Go back and save or delete it, then click again.";
const DID_NOT_START: &str =
    "The system did not start it. Please quit openctrl in the menu bar, and open it yourself.";

impl Windows {
    fn new(
        preferences: Entity<Preferences>,
        updates: Entity<Updates>,
        overlay: &Entity<Overlay>,
        make_menu: MakeMenu,
        cx: &mut Context<Self>,
    ) -> Windows {
        cx.subscribe(&preferences, |this, preferences, _: &Changed, cx| {
            if let Some(menu) = &this.menu {
                menu.show_keys(preferences.read(cx).settings().shortcut);
            }
        })
        .detach();
        cx.subscribe(
            overlay,
            |this, _, WantsSettings(part): &WantsSettings, cx| {
                let view = part.map(|part| match part {
                    Part::Shortcut => View::Page(Page::General),
                    Part::Ai => View::Page(Page::Ai),
                    Part::Permissions => View::Permissions,
                    Part::Speech => View::Page(Page::Speech),
                });
                this.settings(view, cx);
            },
        )
        .detach();
        let tell = |overlay: &Entity<Overlay>, updates: &Entity<Updates>, cx: &mut App| {
            let news = updates.read(cx).news();
            overlay.update(cx, |overlay, cx| overlay.tell(news, cx));
        };
        tell(overlay, &updates, cx);
        let bar = overlay.clone();
        cx.observe(&updates, move |_, updates, cx| tell(&bar, &updates, cx))
            .detach();
        cx.subscribe(overlay, |this, _, Update(now): &Update, cx| {
            this.updates.update(cx, |updates, cx| {
                if *now {
                    updates.install(cx);
                } else {
                    updates.not_now(cx);
                }
            });
        })
        .detach();
        cx.subscribe(&updates, |this, _, _: &Leaving, cx| this.let_go(cx))
            .detach();
        cx.subscribe(&preferences, |this, _, _: &OpenAgain, cx| {
            this.open_again(cx)
        })
        .detach();
        Windows {
            preferences,
            updates,
            overlay: overlay.clone(),
            welcome: None,
            settings: None,
            make_menu,
            menu: None,
            records: false,
            opens_again: None,
        }
    }

    fn show_menu(&mut self, cx: &mut Context<Self>) {
        let keys = self.preferences.read(cx).settings().shortcut;
        let Some((menu, mut choices)) = (self.make_menu)(keys) else {
            return;
        };
        menu.show_recording(self.records);
        self.menu = Some(menu);
        cx.spawn(async move |this, cx| {
            while let Some(choice) = choices.next().await {
                let _ = this.update(cx, |this, cx| this.choose(choice, cx));
            }
        })
        .detach();
    }

    /// The menu says "Stop recording" while it records.
    fn watches(&mut self, studio: &Entity<Studio>, cx: &mut Context<Self>) {
        let shows = |this: &mut Windows, studio: Entity<Studio>, cx: &mut Context<Self>| {
            let now = studio.read(cx).is_recording();
            if std::mem::replace(&mut this.records, now) != now
                && let Some(menu) = &this.menu
            {
                menu.show_recording(now);
            }
        };
        shows(self, studio.clone(), cx);
        cx.observe(studio, shows).detach();
    }

    fn choose(&mut self, choice: MenuChoice, cx: &mut Context<Self>) {
        match choice {
            MenuChoice::Open => self.overlay.update(cx, |overlay, cx| overlay.open(cx)),
            MenuChoice::Settings => self.settings(None, cx),
            MenuChoice::Updates => self.updates(cx),
            MenuChoice::Picture => self.overlay.update(cx, Overlay::takes_picture),
            MenuChoice::Video => self.overlay.update(cx, Overlay::takes_video),
            MenuChoice::StopRecording => self.overlay.read(cx).stops_recording(cx),
            MenuChoice::Pictures => self.overlay.update(cx, Overlay::shows_pictures),
            MenuChoice::Quit => quit::quit(cx),
        }
    }

    /// Another openctrl is about to run. Two icons, or keys that belong to one that is about to end, would only confuse.
    fn let_go(&mut self, cx: &mut Context<Self>) {
        self.menu = None;
        self.overlay
            .update(cx, |overlay, cx| overlay.lets_go(true, cx));
        self.preferences
            .update(cx, |preferences, _| preferences.let_go_of_shortcut());
    }

    fn open_again(&mut self, cx: &mut Context<Self>) {
        if self.opens_again.is_some() {
            return; // or there would be two
        }
        let why = self.would_lose(cx);
        self.preferences
            .update(cx, |preferences, cx| preferences.set_not_again(why, cx));
        if why.is_some() {
            return;
        }
        let listens = self.overlay.read(cx).listened();
        self.let_go(cx);
        let start = self.updates.read(cx).updater().open_again(listens);
        self.opens_again = Some(cx.spawn(async move |this, cx| {
            cx.update(quit::keep).await;
            if cx.background_spawn(async move { start() }).await {
                return cx.update(quit::quit);
            }
            let _ = this.update(cx, |this, cx| this.stay(listens, cx));
        }));
    }

    /// Why this is no moment to end.
    fn would_lose(&self, cx: &App) -> Option<&'static str> {
        let overlay = self.overlay.read(cx);
        let welcome = self.welcome.as_ref().and_then(|it| it.read(cx).ok());
        let settings = self.settings.as_ref().and_then(|it| it.read(cx).ok());
        let reasons = [
            (overlay.records_or_saves(cx), RECORDS),
            (overlay.can_stop(cx), WORKS),
            (self.updates.read(cx).is_installing(), INSTALLS),
            (overlay.is_used(cx), BAR_USED),
            (welcome.is_some_and(|it| it.has_words(cx)), TYPED_IN_WELCOME),
            (
                settings.is_some_and(|it| it.has_words(cx)),
                TYPED_IN_SETTINGS,
            ),
        ];
        let first = reasons.into_iter().find(|(is_so, _)| *is_so);
        first.map(|(_, why)| why)
    }

    /// The other one did not start, so this one takes back what it let go.
    fn stay(&mut self, listens: bool, cx: &mut Context<Self>) {
        self.opens_again = None;
        self.show_menu(cx);
        self.preferences.update(cx, |preferences, cx| {
            let _ = preferences.use_shortcut(); // if they are gone by now, the menu still opens the bar
            preferences.set_not_again(Some(DID_NOT_START), cx);
        });
        self.overlay.update(cx, |overlay, cx| {
            overlay.lets_go(false, cx);
            if listens {
                cx.emit(Listens::WithTheBar);
            }
        });
    }

    /// The first start.
    fn setup(&mut self, cx: &mut Context<Self>) {
        cx.activate(true);
        let bounds = Bounds::centered(None, setup::SIZE, cx);
        let options = gpui::WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..setup::window_options()
        };
        let preferences = self.preferences.clone();
        let opened = cx.open_window(options, move |window, cx| {
            cx.new(|cx| SetupWindow::new(preferences, window, cx))
        });
        cx.spawn(async move |this, cx| {
            let opened = opened.await;
            let _ = this.update(cx, |this, cx| {
                this.welcome = opened.as_ref().ok().copied();
                match opened.and_then(|window| window.entity(cx)) {
                    Ok(setup) => cx.subscribe(&setup, Self::wants).detach(),
                    Err(error) => eprintln!("openctrl could not open its first window: {error}"),
                }
            });
        })
        .detach();
    }

    fn wants(&mut self, _: Entity<SetupWindow>, wants: &Wants, cx: &mut Context<Self>) {
        match wants {
            Wants::Settings => self.settings(None, cx),
            Wants::Bar(words) => {
                let words = words.clone();
                self.overlay
                    .update(cx, |overlay, cx| overlay.open_with(words, cx));
            }
        }
    }

    /// Looks for a new version and shows what it finds.
    fn updates(&mut self, cx: &mut Context<Self>) {
        self.updates.update(cx, |updates, cx| updates.look(cx));
        self.settings(Some(View::Page(Page::Updates)), cx);
    }

    /// Brings the window to the front, and makes a new one only if there is none.
    fn settings(&mut self, view: Option<View>, cx: &mut Context<Self>) {
        self.preferences.update(cx, Preferences::catch_up);
        let front = |shown: &mut SettingsWindow, window: &mut Window, cx: &mut Context<_>| {
            if let Some(view) = view {
                shown.show(view, window, cx);
            }
        };
        if let Some(window) = self.settings
            && window.update(cx, front).is_ok()
        {
            own::bring_to_front(window, cx);
            self.overlay.update(cx, Overlay::settings_are_in_front);
            return;
        }
        cx.activate(true);
        let options = gpui::WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(centered(cx))),
            ..settings::window_options()
        };
        let (preferences, updates) = (self.preferences.clone(), self.updates.clone());
        let opened = cx.open_window(options, move |window, cx| {
            cx.new(|cx| {
                let mut shown = SettingsWindow::new(preferences, updates, window, cx);
                if let Some(view) = view {
                    shown.show(view, window, cx);
                }
                shown
            })
        });
        cx.spawn(async move |this, cx| {
            let opened = opened.await;
            let _ = this.update(cx, |this, cx| {
                match opened {
                    Ok(window) => this.settings = Some(window),
                    Err(error) => eprintln!("openctrl could not open its settings: {error}"),
                }
                this.overlay.update(cx, Overlay::settings_are_in_front);
            });
        })
        .detach();
    }
}

fn centered(cx: &App) -> Bounds<gpui::Pixels> {
    Bounds::centered(None, settings::SIZE, cx)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bar::Bar;
    use crate::bar::tests::FakeEngine;
    use crate::home::tests::{FakeHome, FakeShortcuts};
    use crate::studio::Became;
    use crate::studio::LibraryWindow;
    use crate::studio::tests::films::{FakeFilms, usual};
    use crate::studio::tests::has_one_display;
    use crate::studio::tests::{FakePictures, taken};
    use crate::updates::tests::{FakeUpdater, new_version};
    use crate::voice::{Moment, Open};
    use gpui::{AnyWindowHandle, Modifiers, TestAppContext, VisualTestContext};
    use openctrl_core::ForStudio;
    use openctrl_core::film::During;
    use openctrl_core::taking::What;
    use std::cell::{Cell, RefCell};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    struct Desk {
        windows: Entity<Windows>,
        preferences: Entity<Preferences>,
        updates: Entity<Updates>,
        overlay: Entity<Overlay>,
        engine: Rc<FakeEngine>,
        did: Arc<Mutex<Vec<&'static str>>>,
        /// Those that open the bar now.
        keys: Rc<Cell<Option<Keys>>>,
        /// How often the icon was made.
        icons: Rc<Cell<u32>>,
        listens: Rc<RefCell<Vec<Listens>>>,
    }

    impl Desk {
        fn new(updater: FakeUpdater, cx: &mut TestAppContext) -> Desk {
            let engine = Rc::new(FakeEngine::default());
            let (keys, icons) = (Rc::default(), Rc::new(Cell::new(0)));
            let listens = Rc::new(RefCell::new(Vec::new()));
            let did = updater.did.clone();
            let (for_overlay, count, heard) = (engine.clone(), icons.clone(), listens.clone());
            let shortcuts = FakeShortcuts {
                now: Rc::clone(&keys),
                ..FakeShortcuts::default()
            };
            let preferences =
                cx.new(|_| Preferences::new(Rc::<FakeHome>::default(), Box::new(shortcuts)));
            let (overlay, updates, windows) = cx.update(|cx| {
                let options = Options { events: false };
                let works = preferences.update(cx, |it, _| it.use_shortcut());
                let known = preferences.clone();
                let overlay = cx.new(|cx| Overlay::new(&options, for_overlay, known, works, cx));
                let known = preferences.clone();
                let never = |_: &App| false;
                let updates = cx.new(|cx| Updates::new(Rc::new(updater), known, never, never, cx));
                let menu: MakeMenu = Box::new(move |_| {
                    count.set(count.get() + 1);
                    None
                });
                let (known, news) = (preferences.clone(), updates.clone());
                let windows = cx.new(|cx| Windows::new(known, news, &overlay, menu, cx));
                windows.update(cx, |windows, cx| windows.show_menu(cx));
                let hear = move |_, wish: &Listens, _: &mut App| heard.borrow_mut().push(*wish);
                cx.subscribe(&overlay, hear).detach();
                (overlay, updates, windows)
            });
            cx.run_until_parked();
            Desk {
                windows,
                preferences,
                updates,
                overlay,
                engine,
                did,
                keys,
                icons,
                listens,
            }
        }

        fn has_pictures(
            &self,
            library: Arc<FakePictures>,
            cx: &mut TestAppContext,
        ) -> Entity<Studio> {
            self.has_videos(library, Arc::default(), cx)
        }

        fn has_videos(
            &self,
            library: Arc<FakePictures>,
            films: Arc<FakeFilms>,
            cx: &mut TestAppContext,
        ) -> Entity<Studio> {
            let (engine, preferences) = (self.engine.clone(), self.preferences.clone());
            cx.update(|cx| {
                let studio = cx.new(|_| Studio::new(library, films, engine, preferences));
                connect(studio.clone(), &self.overlay, cx);
                self.windows
                    .update(cx, |windows, cx| windows.watches(&studio, cx));
                studio
            })
        }

        fn open_again(&self, cx: &mut TestAppContext) {
            self.preferences.update(cx, |_, cx| cx.emit(OpenAgain));
        }

        /// Whoever has just opened the bar is about to type.
        fn wait(&self, cx: &mut TestAppContext) {
            cx.executor().advance_clock(Duration::from_secs(5));
            cx.run_until_parked();
        }

        fn did(&self) -> Vec<&'static str> {
            std::mem::take(&mut *self.did.lock().unwrap())
        }

        fn why_not(&self, cx: &TestAppContext) -> Option<&'static str> {
            self.preferences.read_with(cx, |it, _| it.not_again())
        }

        fn has_keys(&self) -> bool {
            self.keys.get().is_some()
        }
    }

    /// The one that shows this.
    fn window<T: 'static + gpui::Render>(cx: &TestAppContext) -> AnyWindowHandle {
        let all = cx.windows().into_iter();
        let mut of_this_kind = all.filter(|window| window.downcast::<T>().is_some());
        of_this_kind.next().expect("no such window")
    }

    fn click(window: AnyWindowHandle, name: &'static str, cx: &mut TestAppContext) {
        let mut view = VisualTestContext::from_window(window, cx);
        let place = view.debug_bounds(name).expect(name).center();
        view.simulate_click(place, Modifiers::none());
        view.run_until_parked();
    }

    #[gpui::test]
    fn before_it_opens_again_it_lets_go_of_what_only_one_can_have(cx: &mut TestAppContext) {
        let desk = Desk::new(FakeUpdater::default(), cx);
        assert!(desk.has_keys());
        desk.open_again(cx);
        desk.open_again(cx); // two clicks, and never two of them
        assert!(desk.did().is_empty() && !desk.has_keys(), "first the keys");
        cx.run_until_parked();
        assert_eq!(desk.did(), ["open again"]);
        assert_eq!(*desk.listens.borrow(), [Listens::Not]);
        assert_eq!((desk.icons.get(), desk.why_not(cx)), (1, None));
    }

    /// The listening that begins with the name ends sooner, so it has to be asked for in another way than by a click.
    #[gpui::test]
    fn each_way_to_ask_for_the_bar_reaches_the_ears(cx: &mut TestAppContext) {
        #[derive(Default)]
        struct Told(RefCell<Vec<&'static str>>);
        impl Ears for Told {
            fn moments(&self) -> Option<UnboundedReceiver<(Aim, Moment)>> {
                Some(unbounded().1)
            }
            fn listen(&self, asked: bool) {
                let how = if asked {
                    "after a click"
                } else {
                    "with the bar"
                };
                self.0.borrow_mut().push(how);
            }
            fn answer(&self) {
                self.0.borrow_mut().push("after its name");
            }
            fn rest(&self) {
                self.0.borrow_mut().push("not");
            }
            fn stop(&self) {}
            fn at_work(&self, _: crate::AtWork) {}
            fn plays(&self, plays: bool) {
                self.0
                    .borrow_mut()
                    .push(if plays { "a video plays" } else { "silence" });
            }
        }
        let desk = Desk::new(FakeUpdater::default(), cx);
        let ears = Rc::<Told>::default();
        cx.update(|cx| listen(ears.clone(), &desk.preferences, &desk.overlay, cx));
        for wish in [
            Listens::WithTheBar,
            Listens::Asked,
            Listens::Called,
            Listens::Not,
        ] {
            desk.overlay.update(cx, |_, cx| cx.emit(wish));
        }
        let told = ["with the bar", "after a click", "after its name", "not"];
        assert_eq!(ears.0.take(), told);
        let studio = desk.has_pictures(Arc::default(), cx);
        cx.update(|cx| tells_what_plays(&studio, ears.clone(), cx));
        studio.update(cx, |_, cx| cx.emit(Plays(true)));
        studio.update(cx, |_, cx| cx.emit(Plays(false)));
        assert_eq!(ears.0.take(), ["a video plays", "silence"]);
    }

    #[gpui::test]
    fn if_it_does_not_open_again_this_one_still_works(cx: &mut TestAppContext) {
        let updater = FakeUpdater {
            cannot_open_again: true,
            ..FakeUpdater::default()
        };
        let desk = Desk::new(updater, cx);
        desk.overlay.update(cx, |overlay, cx| overlay.open(cx));
        cx.run_until_parked();
        let open = Moment::Open(Open::default());
        assert!(
            desk.overlay
                .update(cx, |overlay, cx| overlay.hear(open, cx))
        );
        desk.wait(cx);
        desk.listens.take();
        desk.open_again(cx);
        cx.run_until_parked();
        assert_eq!(desk.did(), ["open again and listen"]);
        assert!(desk.has_keys());
        let listens = [Listens::Not, Listens::WithTheBar];
        assert_eq!(*desk.listens.borrow(), listens);
        assert_eq!(
            (desk.icons.get(), desk.why_not(cx)),
            (2, Some(DID_NOT_START))
        );
        let called = desk.overlay.update(cx, |overlay, cx| {
            overlay.hear(Moment::Called(Instant::now()), cx)
        });
        assert!(called, "and it has its name again");
        desk.open_again(cx);
        cx.run_until_parked();
        assert_eq!(desk.did().len(), 1, "it can be tried again");
    }

    #[gpui::test]
    fn nothing_that_runs_or_was_typed_is_lost_by_a_new_start(cx: &mut TestAppContext) {
        type Do = fn(&Desk, &mut TestAppContext);
        let works: Do = |desk, _| desk.engine.works.set(true);
        let rests: Do = |desk, _| desk.engine.works.set(false);
        let writes: Do = |desk, cx| {
            desk.overlay.update(cx, |overlay, cx| overlay.open(cx));
            cx.run_until_parked();
            cx.simulate_input(window::<Bar>(cx), "x");
        };
        let deletes: Do = |_, cx| cx.simulate_keystrokes(window::<Bar>(cx), "backspace");
        let adds: Do = |desk, cx| {
            let show = |windows: &mut Windows, cx: &mut Context<Windows>| {
                windows.settings(Some(View::HiddenApps), cx);
            };
            desk.windows.update(cx, show);
            cx.run_until_parked();
            cx.simulate_input(window::<SettingsWindow>(cx), "dia");
        };
        let goes_elsewhere: Do = |desk, cx| {
            let show = |windows: &mut Windows, cx: &mut Context<Windows>| {
                windows.settings(Some(View::Permissions), cx);
            };
            desk.windows.update(cx, show);
        };
        let enters_key: Do = |desk, cx| {
            desk.windows.update(cx, |windows, cx| windows.setup(cx));
            cx.run_until_parked();
            let window = window::<SetupWindow>(cx);
            for name in ["API key", "Continue", "Service", "Router"] {
                click(window, name, cx);
            }
            cx.simulate_input(window, "abc");
        };
        let deletes_key: Do = |_, cx| {
            let window = window::<SetupWindow>(cx);
            cx.simulate_keystrokes(window, "backspace backspace backspace");
        };
        for (begin, why, end) in [
            (works, WORKS, rests),
            (writes, BAR_USED, deletes),
            (adds, TYPED_IN_SETTINGS, goes_elsewhere),
            (enters_key, TYPED_IN_WELCOME, deletes_key),
        ] {
            let desk = Desk::new(FakeUpdater::default(), cx);
            begin(&desk, cx);
            cx.run_until_parked();
            desk.open_again(cx);
            cx.run_until_parked();
            assert_eq!(desk.why_not(cx), Some(why));
            assert!(desk.did().is_empty() && desk.has_keys(), "{why}");
            end(&desk, cx);
            desk.wait(cx);
            desk.open_again(cx);
            cx.run_until_parked();
            assert_eq!((desk.why_not(cx), desk.did()), (None, vec!["open again"]));
            for window in cx.windows() {
                let _ = window.update(cx, |_, window, _| window.remove_window());
            }
            cx.run_until_parked();
        }
    }

    /// Nobody can record the same thing a second time.
    #[gpui::test]
    fn nothing_ends_openctrl_while_it_records(cx: &mut TestAppContext) {
        let desk = Desk::new(FakeUpdater::default(), cx);
        let films = Arc::new(FakeFilms::default());
        desk.has_videos(Arc::default(), films.clone(), cx);
        let film = films.records(usual());
        cx.run_until_parked();
        desk.open_again(cx);
        cx.run_until_parked();
        assert_eq!(desk.why_not(cx), Some(RECORDS));
        *film.became.lock().unwrap() = Some(Became::Nothing(None));
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        desk.open_again(cx);
        cx.run_until_parked();
        assert_eq!(desk.why_not(cx), None);
        // The files are complete before another openctrl begins.
        assert!(films.did.lock().unwrap().contains(&"end".into()));
    }

    #[gpui::test]
    fn the_menu_takes_a_picture_and_shows_all_of_them(cx: &mut TestAppContext) {
        let desk = Desk::new(FakeUpdater::default(), cx);
        let library = Arc::new(FakePictures::default());
        desk.has_pictures(library, cx);
        let choose = |choice, cx: &mut TestAppContext| {
            let choose = |windows: &mut Windows, cx: &mut Context<Windows>| {
                windows.choose(choice, cx);
            };
            desk.windows.update(cx, choose);
            cx.run_until_parked();
        };
        choose(MenuChoice::Picture, cx);
        let taken = desk.engine.takes.take();
        let what: Vec<_> = taken
            .iter()
            .map(|(take, more)| (&take.what, more))
            .collect();
        assert_eq!(what, [(&What::AreaByHand, &String::new())]);
        choose(MenuChoice::Video, cx);
        assert!(desk.engine.videos.borrow().is_empty(), "they begin it");
        choose(MenuChoice::Pictures, cx);
        let bar = window::<Bar>(cx).downcast::<Bar>().unwrap();
        let says = bar.read_with(cx, |bar, _| bar.scene().is_some()).unwrap();
        assert!(says || is_there::<LibraryWindow>(cx));
    }

    /// The sign has a button as well, but the menu is where somebody looks who began it there.
    #[gpui::test]
    fn the_menu_ends_a_recording(cx: &mut TestAppContext) {
        let desk = Desk::new(FakeUpdater::default(), cx);
        let films = Arc::new(FakeFilms::default());
        let studio = desk.has_videos(Arc::default(), films.clone(), cx);
        studio.update(cx, |studio, _| has_one_display(studio));
        let stops = |windows: &mut Windows, cx: &mut Context<Windows>| {
            windows.choose(MenuChoice::StopRecording, cx);
        };
        desk.windows.update(cx, stops); // it was over already when they pressed
        let records = |cx: &TestAppContext| desk.windows.read_with(cx, |it, _| it.records);
        assert!(!records(cx));
        let film = films.records(usual());
        cx.run_until_parked();
        assert!(records(cx));
        desk.windows.update(cx, stops);
        assert_eq!(film.told.lock().unwrap()[..], [During::Stop]);
        *film.became.lock().unwrap() = Some(Became::Nothing(None));
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        assert!(!records(cx));
    }

    /// Whoever wants openctrl to end, and nobody is asked. Another openctrl reads the same library, so that comes later.
    #[gpui::test]
    fn a_picture_is_kept_before_openctrl_ends(cx: &mut TestAppContext) {
        type Ends = fn(&Desk, &mut TestAppContext);
        let quits: Ends = |desk, cx| {
            let quit = |windows: &mut Windows, cx: &mut Context<Windows>| {
                windows.choose(MenuChoice::Quit, cx);
            };
            desk.windows.update(cx, quit);
        };
        let begins_again: Ends = |desk, cx| desk.open_again(cx);
        let updates: Ends = |desk, cx| {
            desk.updates.update(cx, |updates, cx| updates.look(cx));
            cx.run_until_parked();
            desk.updates.update(cx, |updates, cx| updates.install(cx));
        };
        for (ends, then_begins) in [(quits, false), (begins_again, true), (updates, true)] {
            let library = Arc::new(FakePictures::default());
            let updater = FakeUpdater {
                finds: Ok(Some(new_version())),
                library: Some(library.clone()),
                ..FakeUpdater::default()
            };
            let desk = Desk::new(updater, cx);
            let studio = desk.has_pictures(library.clone(), cx);
            let more = "put an arrow on Save".into();
            let taken = Arc::new(taken());
            studio.update(cx, |studio, cx| {
                studio.opens(ForStudio::Picture { taken, more }, cx);
            });
            cx.run_until_parked();
            library.did();
            ends(&desk, cx);
            cx.run_until_parked();
            let did = library.did();
            let when = |what: &str| did.iter().position(|it| it == what);
            let left = when("leave 20270101-104207-1 with 1 marks");
            assert!(left.is_some() && when("ends").is_some(), "{did:?}");
            let another = when("another openctrl");
            assert_eq!(another.is_some(), then_begins, "{did:?}");
            assert!(
                another.is_none_or(|another| left < Some(another)),
                "{did:?}"
            );
            assert!(!cx.has_pending_prompt());
            for window in cx.windows() {
                let _ = window.update(cx, |_, window, _| window.remove_window());
            }
            cx.run_until_parked();
        }
    }

    fn is_there<T: 'static + gpui::Render>(cx: &TestAppContext) -> bool {
        let all = cx.windows();
        all.iter().any(|window| window.downcast::<T>().is_some())
    }

    /// "Undo that" would otherwise reach something in an app that they did before.
    #[gpui::test]
    fn what_was_done_to_a_window_of_openctrl_is_taken_back(cx: &mut TestAppContext) {
        let desk = Desk::new(FakeUpdater::default(), cx);
        desk.overlay.update(cx, |overlay, cx| overlay.open(cx));
        cx.run_until_parked();
        let say = |words: &str, cx: &mut TestAppContext| {
            for moment in [
                Moment::Open(Open::default()),
                Moment::Over(words.to_string().into()),
            ] {
                desk.overlay
                    .update(cx, |overlay, cx| overlay.hear(moment, cx));
                cx.run_until_parked();
            }
            assert!(desk.engine.submitted.take().is_empty(), "{words}");
        };
        let to_the_front = |cx: &mut TestAppContext| {
            let mut all = cx.windows().into_iter();
            let own = all.find(|it| it.downcast::<SettingsWindow>().is_some());
            let show = |_, window: &mut Window, _: &mut App| window.activate_window();
            own.unwrap().update(cx, show).unwrap();
        };
        say("open your settings", cx);
        assert!(is_there::<SettingsWindow>(cx));
        to_the_front(cx);
        say("undo that", cx);
        assert!(!is_there::<SettingsWindow>(cx));
        say("undo that", cx);
        assert!(!is_there::<SettingsWindow>(cx), "said twice");
        say("open your settings", cx);
        to_the_front(cx);
        say("close this window", cx);
        assert!(!is_there::<SettingsWindow>(cx));
        say("undo that", cx);
        assert!(is_there::<SettingsWindow>(cx));
    }

    /// The person sees this window, and not the one with their half-written mail behind it.
    #[gpui::test]
    fn what_is_said_of_the_window_in_front_is_not_for_the_app_behind(cx: &mut TestAppContext) {
        type Show = fn(&mut Windows, &mut Context<Windows>);
        let settings: (Show, fn(&TestAppContext) -> bool) =
            (|it, cx| it.settings(None, cx), is_there::<SettingsWindow>);
        let welcome: (Show, fn(&TestAppContext) -> bool) =
            (|it, cx| it.setup(cx), is_there::<SetupWindow>);
        let desk = Desk::new(FakeUpdater::default(), cx);
        desk.overlay.update(cx, |overlay, cx| overlay.open(cx));
        cx.run_until_parked();
        let say = |words: &str, cx: &mut TestAppContext| {
            for moment in [
                Moment::Open(Open::default()),
                Moment::Over(words.to_string().into()),
            ] {
                desk.overlay
                    .update(cx, |overlay, cx| overlay.hear(moment, cx));
                cx.run_until_parked();
            }
            desk.engine.submitted.take()
        };
        for (show, is_there) in [settings, welcome] {
            assert_eq!(say("close this window", cx), ["close this window"]);
            desk.windows.update(cx, show);
            cx.run_until_parked();
            assert!(is_there(cx));
            assert_eq!(
                say("close this window", cx),
                ["close this window"],
                "it is behind"
            );
            let own = cx
                .windows()
                .into_iter()
                .find(|it| it.downcast::<Bar>().is_none());
            let to_the_front = |_, window: &mut Window, _: &mut App| window.activate_window();
            own.unwrap().update(cx, to_the_front).unwrap();
            assert_eq!(
                say("scroll down", cx),
                ["scroll down"],
                "that is for the app"
            );
            assert!(is_there(cx));
            assert!(say("close this window", cx).is_empty());
            assert!(!is_there(cx));
            for polite in [
                "Could you close this window?",
                "Okay, close this window.",
                "Close this window now",
            ] {
                desk.windows.update(cx, show);
                cx.run_until_parked();
                let all = cx.windows().into_iter();
                let own = all.last().filter(|it| it.downcast::<Bar>().is_none());
                own.unwrap().update(cx, to_the_front).unwrap();
                assert!(say(polite, cx).is_empty(), "{polite}");
                assert!(!is_there(cx), "{polite}");
                assert_eq!(say(polite, cx), [polite], "now it is for the app");
            }
        }
        assert!(!desk.listens.borrow().contains(&Listens::Not));
    }

    /// They belong to an app that nobody sees, and the one that seems to stand on a switch could be "Send".
    #[gpui::test]
    fn no_numbers_stand_on_a_window_of_openctrl(cx: &mut TestAppContext) {
        let desk = Desk::new(FakeUpdater::default(), cx);
        desk.overlay.update(cx, |overlay, cx| overlay.open(cx));
        cx.run_until_parked();
        for _ in 0..2 {
            desk.windows.update(cx, |it, cx| it.settings(None, cx));
            cx.run_until_parked();
        }
        for moment in [
            Moment::Open(Open::default()),
            Moment::Over("show numbers".to_string().into()),
        ] {
            desk.overlay
                .update(cx, |overlay, cx| overlay.hear(moment, cx));
            cx.run_until_parked();
        }
        let left = desk.engine.forgotten.get();
        let numbers = openctrl_core::Scene::Numbers(vec![crate::note::tests::ABOUT; 3]);
        assert!(desk.engine.show.borrow().as_ref().unwrap().scene(numbers));
        cx.run_until_parked();
        assert_eq!(desk.engine.forgotten.get(), left + 1);
        let bar = window::<Bar>(cx).downcast::<Bar>().unwrap();
        let said = bar.read_with(cx, |bar, _| match bar.scene() {
            Some(openctrl_core::Scene::Answer { title, text, .. }) => format!("{title} {text}"),
            scene => panic!("{scene:?}"),
        });
        assert!(said.unwrap().contains("close this window"));
    }

    /// It starts openctrl again by itself, and two of them would be in each other's way.
    #[gpui::test]
    fn a_new_version_on_its_way_comes_first(cx: &mut TestAppContext) {
        let updater = FakeUpdater {
            finds: Ok(Some(new_version())),
            ..FakeUpdater::default()
        };
        let desk = Desk::new(updater, cx);
        desk.updates.update(cx, |updates, cx| updates.look(cx));
        cx.run_until_parked();
        desk.updates.update(cx, |updates, cx| updates.install(cx));
        desk.open_again(cx);
        assert_eq!(desk.why_not(cx), Some(INSTALLS));
        cx.run_until_parked();
        assert_eq!(desk.did(), ["look", "install", "hand over"]);
    }
}
