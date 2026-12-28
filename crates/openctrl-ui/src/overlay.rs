//! Opens and closes the one window.

use crate::command_window::{CommandWindow, Dismissed};
use crate::events::Events;
use crate::panel::{self, Panel};
use crate::place::SIZE;
use crate::shortcut::{Shortcut, ShortcutError};
use futures::StreamExt;
use gpui::{
    ActivationPolicy, AppContext, Bounds, Context, Point, QuitMode, WindowBounds, WindowHandle,
    WindowKind, WindowOptions,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Reports what happens as JSON lines on standard output, for tests. Never what was typed.
    pub events: bool,
}

/// Runs the app until it quits.
pub fn run(options: Options) {
    let app = gpui_platform::application().with_quit_mode(QuitMode::Explicit);
    app.run(move |cx| {
        cx.set_activation_policy(ActivationPolicy::Accessory); // no Dock icon
        let (shortcut, refused) = match Shortcut::register() {
            Ok(shortcut) => (Some(shortcut), Ok(())),
            Err(error) => (None, Err(error)),
        };
        let overlay = cx.new(|cx| Overlay::new(&options, refused, cx));
        cx.spawn(async move |cx| {
            let Some(mut shortcut) = shortcut else {
                // Keeps the window with the message alive.
                return std::future::pending().await;
            };
            Events::new(options.events).send("started");
            while let Some(()) = shortcut.presses.next().await {
                overlay.update(cx, |overlay, cx| overlay.press(cx));
            }
        })
        .detach();
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Visibility {
    Hidden,
    Shown,
}

fn toggle(now: Visibility) -> Visibility {
    match now {
        Visibility::Hidden => Visibility::Shown,
        Visibility::Shown => Visibility::Hidden,
    }
}

enum Slot {
    Empty,
    /// The system is creating the window. Whatever is pressed meanwhile counts once it is there.
    Opening,
    Open {
        window: WindowHandle<CommandWindow>,
        visibility: Visibility,
    },
}

enum Step {
    Open,
    Show(WindowHandle<CommandWindow>),
    Hide(WindowHandle<CommandWindow>),
}

/// The window is built once, hidden, and stays in memory. A new one each time would open slower and save next to nothing, see
/// `docs/benchmarks/step-1-memory.md`.
struct Overlay {
    events: Events,
    shortcut: Result<(), ShortcutError>,
    /// What the person asked for last. `slot` follows it.
    visibility: Visibility,
    slot: Slot,
}

impl Overlay {
    fn new(options: &Options, shortcut: Result<(), ShortcutError>, cx: &mut Context<Self>) -> Self {
        let visibility = match shortcut {
            Ok(()) => Visibility::Hidden,
            Err(_) => Visibility::Shown, // or nobody would ever learn why nothing opens
        };
        let overlay = Overlay {
            events: Events::new(options.events),
            shortcut,
            visibility,
            slot: Slot::Empty,
        };
        overlay.follow(cx);
        overlay
    }

    fn press(&mut self, cx: &mut Context<Self>) {
        self.visibility = toggle(self.visibility);
        self.follow(cx);
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.visibility = Visibility::Hidden;
        self.follow(cx);
    }

    /// Brings the window to what the person asked for last.
    fn follow(&self, cx: &mut Context<Self>) {
        // Not at once: showing and hiding makes the system call back into GPUI, which must not be busy with an update then.
        cx.spawn(async move |this, cx| {
            let step = this.update(cx, |this, _| this.next_step());
            match step.ok().flatten() {
                Some(Step::Open) => {
                    let opened = this.update(cx, |this, cx| {
                        let (shortcut, events) = (this.shortcut.clone(), this.events);
                        cx.open_window(hidden_window(), move |window, cx| {
                            cx.new(|cx| CommandWindow::new(shortcut, events, window, cx))
                        })
                    });
                    let Ok(opened) = opened else { return };
                    let opened = opened.await;
                    let _ = this.update(cx, |this, cx| this.opened(opened, cx));
                }
                Some(Step::Show(window)) => {
                    let panel = window.update(cx, |view, window, cx| {
                        view.prepare(window, cx);
                        Panel::of(window)
                    });
                    if let Ok(Some(panel)) = panel {
                        panel.show(panel::best_place());
                    }
                }
                Some(Step::Hide(window)) => {
                    let panel = window.update(cx, |view, window, _| {
                        view.hidden();
                        Panel::of(window)
                    });
                    if let Ok(Some(panel)) = panel {
                        panel.hide();
                    }
                    let _ = this.update(cx, |this, _| this.events.send("hidden"));
                }
                None => {}
            }
        })
        .detach();
    }

    fn next_step(&mut self) -> Option<Step> {
        match &mut self.slot {
            Slot::Opening => None,
            Slot::Empty => {
                self.slot = Slot::Opening;
                Some(Step::Open)
            }
            Slot::Open { visibility, .. } if *visibility == self.visibility => None,
            Slot::Open { window, visibility } => {
                *visibility = self.visibility;
                let window = *window;
                Some(match self.visibility {
                    Visibility::Shown => Step::Show(window),
                    Visibility::Hidden => Step::Hide(window),
                })
            }
        }
    }

    fn opened(
        &mut self,
        window: gpui::Result<WindowHandle<CommandWindow>>,
        cx: &mut Context<Self>,
    ) {
        match window {
            Ok(window) => {
                self.slot = Slot::Open {
                    window,
                    visibility: Visibility::Hidden,
                };
                if let Ok(view) = window.entity(cx) {
                    cx.subscribe(&view, |this, _, _: &Dismissed, cx| this.dismiss(cx))
                        .detach();
                }
                self.follow(cx);
            }
            Err(error) => {
                eprintln!("openctrl could not open its window: {error}");
                self.slot = Slot::Empty;
                self.visibility = Visibility::Hidden;
            }
        }
    }

    #[cfg(test)]
    fn window(&self) -> Option<WindowHandle<CommandWindow>> {
        match self.slot {
            Slot::Open { window, .. } => Some(window),
            _ => None,
        }
    }
}

/// A panel that takes the keyboard while the person's app stays the active one. It starts hidden and is placed when it is shown.
fn hidden_window() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(Point::default(), SIZE))),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Entity, TestAppContext};

    fn start(shortcut: Result<(), ShortcutError>, cx: &mut TestAppContext) -> Entity<Overlay> {
        let options = Options { events: false };
        let overlay = cx.update(|cx| cx.new(|cx| Overlay::new(&options, shortcut, cx)));
        cx.run_until_parked();
        overlay
    }

    fn press(overlay: &Entity<Overlay>, times: usize, cx: &mut TestAppContext) {
        overlay.update(cx, |overlay, cx| {
            for _ in 0..times {
                overlay.press(cx);
            }
        });
        cx.run_until_parked();
    }

    /// What the person asked for, and what the one window does.
    fn state(overlay: &Entity<Overlay>, cx: &TestAppContext) -> (Visibility, Visibility) {
        assert_eq!(cx.windows().len(), 1);
        overlay.read_with(cx, |overlay, _| match overlay.slot {
            Slot::Open { visibility, .. } => (overlay.visibility, visibility),
            _ => panic!("the window is not there"),
        })
    }

    const SHOWN: (Visibility, Visibility) = (Visibility::Shown, Visibility::Shown);
    const HIDDEN: (Visibility, Visibility) = (Visibility::Hidden, Visibility::Hidden);

    #[gpui::test]
    fn two_quick_presses_open_and_close_one_window(cx: &mut TestAppContext) {
        let overlay = start(Ok(()), cx);
        assert_eq!(state(&overlay, cx), HIDDEN);
        press(&overlay, 2, cx);
        assert_eq!(state(&overlay, cx), HIDDEN);
        press(&overlay, 3, cx);
        assert_eq!(state(&overlay, cx), SHOWN);
    }

    #[gpui::test]
    fn presses_before_the_window_is_there_count_later(cx: &mut TestAppContext) {
        let options = Options { events: false };
        let overlay = cx.update(|cx| cx.new(|cx| Overlay::new(&options, Ok(()), cx)));
        press(&overlay, 3, cx);
        assert_eq!(state(&overlay, cx), SHOWN);
    }

    #[gpui::test]
    fn escape_closes_and_the_next_press_opens_again(cx: &mut TestAppContext) {
        let overlay = start(Ok(()), cx);
        press(&overlay, 1, cx);
        let window = overlay
            .read_with(cx, |overlay, _| overlay.window())
            .unwrap();
        cx.simulate_keystrokes(window.into(), "escape");
        assert_eq!(state(&overlay, cx), HIDDEN);
        press(&overlay, 1, cx);
        assert_eq!(state(&overlay, cx), SHOWN);
    }

    #[gpui::test]
    fn a_refused_shortcut_is_shown_and_the_app_keeps_running(cx: &mut TestAppContext) {
        let overlay = start(Err(ShortcutError::Refused("in use".into())), cx);
        assert_eq!(state(&overlay, cx), SHOWN);

        let window = overlay
            .read_with(cx, |overlay, _| overlay.window())
            .unwrap();
        let notice = window
            .update(cx, |window, _, _| window.notice().map(String::from))
            .unwrap();
        assert_eq!(
            notice.as_deref(),
            Some("This shortcut is not available. Choose another one in Settings.")
        );
    }
}
