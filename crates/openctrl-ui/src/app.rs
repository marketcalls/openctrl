//! Starts everything that a person sees, and keeps it as long as the app runs.

use crate::bubble::{Bubbles, WantsPart};
use crate::engine::Engine;
use crate::events::Events;
use crate::home::{Changed, Home, Preferences};
use crate::menu_bar::{MenuBar, MenuChoice};
use crate::overlay::{Listens, Options, Overlay, Update, WantsSettings};
use crate::settings::{self, Page, SettingsWindow, View};
use crate::setup::{self, SetupWindow, Wants};
use crate::shortcut::Shortcut;
use crate::updates::{Leaving, Updater, Updates};
use crate::voice::{Aim, Ears};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use futures::stream::select;
use gpui::{
    ActivationPolicy, App, AppContext, Bounds, Context, Entity, QuitMode, Window, WindowBounds,
    WindowHandle,
};
use openctrl_core::Part;
use std::rc::Rc;

/// Runs the app until it quits. `started_again` says that the person started it once more, because they did not see that it runs.
/// `ready` is called when a person could use it.
pub fn run(
    options: Options,
    engine: impl Engine + 'static,
    home: impl Home + 'static,
    updater: impl Updater + 'static,
    ears: impl Ears + 'static,
    started_again: UnboundedReceiver<()>,
    ready: impl FnOnce() + 'static,
) {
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
        let works = preferences.update(cx, |preferences, _| preferences.use_shortcut());
        if works.is_ok() {
            Events::new(options.events).started();
        }
        let keys = preferences.read(cx).settings().shortcut;
        let (menu, mut choices) = MenuBar::new(keys);
        let for_overlay = preferences.clone();
        let overlay = cx.new(|cx| Overlay::new(&options, Rc::new(engine), for_overlay, works, cx));
        if updater.comes_back() {
            let version = updater.failed().is_none().then(|| updater.version());
            overlay.update(cx, |overlay, _| overlay.come_back(version));
        }
        let (from_menu, from_start) = (overlay.clone(), overlay.clone());
        let (for_updates, bar, ear) = (preferences.clone(), overlay.clone(), overlay.clone());
        let updates = cx.new(|cx| {
            let busy = move |cx: &App| bar.read(cx).is_working();
            let listens = move |cx: &App| ear.read(cx).listened();
            Updates::new(Rc::new(updater), for_updates, busy, listens, cx)
        });
        let first_start = !preferences.read(cx).settings().first_start_done && !options.events;
        listen(Rc::new(ears), &preferences, &overlay, cx);
        let windows = cx.new(|cx| Windows::new(preferences, updates, &overlay, menu, cx));
        if first_start {
            windows.update(cx, |windows, cx| windows.setup(cx));
        }
        cx.spawn(async move |cx| {
            while let Some(choice) = choices.next().await {
                match choice {
                    MenuChoice::Open => from_menu.update(cx, |overlay, cx| overlay.open(cx)),
                    MenuChoice::Settings => {
                        windows.update(cx, |windows, cx| windows.settings(None, cx));
                    }
                    MenuChoice::Updates => windows.update(cx, |windows, cx| windows.updates(cx)),
                    MenuChoice::Quit => cx.update(|cx| cx.quit()),
                }
            }
        })
        .detach();
        cx.spawn(async move |cx| {
            while let Some(()) = started_again.next().await {
                from_start.update(cx, |overlay, cx| overlay.open(cx));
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
                        (overlay.hear(moment, cx), overlay.can_stop(cx))
                    };
                    let (is_seen, works) = overlay.update(cx, hear);
                    ears.works(works);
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
    settings: Option<WindowHandle<SettingsWindow>>,
    menu: Option<MenuBar>,
}

impl Windows {
    fn new(
        preferences: Entity<Preferences>,
        updates: Entity<Updates>,
        overlay: &Entity<Overlay>,
        menu: MenuBar,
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
        // Two icons, or keys that belong to a version that is about to end, would only confuse.
        cx.subscribe(&updates, |this, _, _: &Leaving, cx| {
            this.menu = None;
            // Or both would hear the next command and carry it out.
            this.overlay.update(cx, |_, cx| cx.emit(Listens::Not));
            this.preferences
                .update(cx, |preferences, _| preferences.let_go_of_shortcut());
        })
        .detach();
        Windows {
            preferences,
            updates,
            overlay: overlay.clone(),
            settings: None,
            menu: Some(menu),
        }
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
            let _ = this.update(cx, |_, cx| {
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
        cx.activate(true);
        self.preferences.update(cx, Preferences::catch_up);
        let front = |shown: &mut SettingsWindow, window: &mut Window, cx: &mut Context<_>| {
            window.activate_window();
            if let Some(view) = view {
                shown.show(view, window, cx);
            }
        };
        if let Some(window) = self.settings
            && window.update(cx, front).is_ok()
        {
            self.overlay.update(cx, Overlay::settings_are_in_front);
            return;
        }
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
