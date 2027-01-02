//! A small window for what a person has to do before openctrl can run. Nothing else of the app is there then.

use crate::controls::{buttons, heading};
use crate::panel;
use crate::parts::{Button, Kind};
use crate::theme::Theme;
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{
    ActivationPolicy, AppContext, Bounds, Context, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, QuitMode, Render, SharedString, Size, Styled, TitlebarOptions,
    Window, WindowAppearance, WindowBounds, WindowOptions, div, point, px, size,
};

pub const SIZE: Size<gpui::Pixels> = size(px(460.0), px(210.0));

pub struct Hint {
    pub title: &'static str,
    pub text: &'static str,
    pub help: Option<Help>,
    pub close: &'static str,
}

/// A button that helps. Afterwards nothing is left to say, so the window closes.
pub struct Help {
    pub label: &'static str,
    pub press: Box<dyn Fn()>,
}

/// Shows it, and comes back when the person has closed it.
pub fn say(hint: Hint) {
    let app = gpui_platform::application().with_quit_mode(QuitMode::LastWindowClosed);
    let (reopen, mut reopened) = unbounded();
    app.on_reopen(move |_| {
        let _ = reopen.unbounded_send(());
    });
    app.run(move |cx| {
        cx.set_activation_policy(ActivationPolicy::Accessory); // as openctrl itself
        cx.activate(true);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, SIZE, cx))),
            titlebar: Some(TitlebarOptions {
                title: Some("openctrl".into()),
                appears_transparent: cfg!(target_os = "macos"),
                traffic_light_position: Some(point(px(18.0), px(16.0))),
            }),
            is_resizable: false,
            ..WindowOptions::default()
        };
        let opened = cx.open_window(options, |window, cx| {
            cx.new(|cx| HintWindow::new(hint, window, cx))
        });
        cx.spawn(async move |cx| {
            let Ok(window) = opened.await else {
                return cx.update(|cx| cx.quit()); // or it would run unseen for ever
            };
            // It has no icon anywhere, so whoever lost sight of it opens openctrl once more.
            while let Some(()) = reopened.next().await {
                let _ = window.update(cx, |_, window, cx| {
                    cx.activate(true);
                    window.activate_window();
                });
            }
        })
        .detach();
    });
}

pub struct HintWindow {
    hint: Hint,
    theme: Theme,
    focus: FocusHandle,
}

impl HintWindow {
    pub fn new(hint: Hint, window: &mut Window, cx: &mut Context<Self>) -> HintWindow {
        cx.observe_window_appearance(window, |this, window, cx| {
            this.theme = theme(window);
            cx.notify();
        })
        .detach();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        HintWindow {
            hint,
            theme: theme(window),
            focus,
        }
    }

    fn help(&mut self, window: &mut Window, _: &mut Context<Self>) {
        if let Some(help) = &self.hint.help {
            (help.press)();
        }
        window.remove_window();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = event.keystroke.modifiers;
        let main = match cfg!(target_os = "macos") {
            true => keys.platform,
            false => keys.control,
        };
        match event.keystroke.key.as_str() {
            "tab" if keys.shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            "w" | "q" if main => window.remove_window(),
            "escape" => window.remove_window(),
            // A button that has the keyboard uses Return itself.
            "enter" if self.focus.is_focused(window) && !event.is_held => self.help(window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn button(
        label: impl Into<SharedString>,
        theme: &Theme,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        let press = cx.listener(move |this, _, window, cx| press(this, window, cx));
        Button::new(label, Kind::Quiet, theme, press).in_window()
    }
}

fn theme(window: &Window) -> Theme {
    let dark = matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    );
    Theme::new(dark, panel::chosen_accent())
}

impl Render for HintWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let close =
            |_: &mut Self, window: &mut Window, _: &mut Context<Self>| window.remove_window();
        let close = Self::button(self.hint.close, &theme, cx, close);
        let list = match &self.hint.help {
            Some(help) => {
                let help = Self::button(help.label, &theme, cx, Self::help);
                vec![help.main().shortcut("↩"), close]
            }
            None => vec![close.main().shortcut("↩")],
        };
        div()
            .id("hint")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .flex_col()
            .justify_between()
            .bg(theme.surface)
            .text_color(theme.text)
            .child(
                heading(self.hint.title, self.hint.text, &theme)
                    .px(px(32.0))
                    .pt(px(52.0)),
            )
            .child(buttons(list))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle};
    use std::cell::Cell;
    use std::rc::Rc;

    const HELP: &str = "Show it";

    #[cfg(target_os = "macos")] // only there, pictures are drawn
    impl HintWindow {
        pub fn set_look(&mut self, dark: bool, cx: &mut Context<Self>) {
            self.theme = Theme::new(dark, None);
            cx.notify();
        }
    }

    fn open(with_help: bool, cx: &mut TestAppContext) -> (WindowHandle<HintWindow>, Rc<Cell<u32>>) {
        let helped = Rc::new(Cell::new(0));
        let count = helped.clone();
        let help = Help {
            label: HELP,
            press: Box::new(move || count.set(count.get() + 1)),
        };
        let hint = Hint {
            title: "openctrl is not installed yet",
            text: "Drag it to Applications.",
            help: with_help.then_some(help),
            close: "Quit",
        };
        let window = cx.add_window(|window, cx| HintWindow::new(hint, window, cx));
        cx.run_until_parked();
        (window, helped)
    }

    fn is_open(window: WindowHandle<HintWindow>, cx: &TestAppContext) -> bool {
        window.read_with(cx, |_, _| ()).is_ok()
    }

    /// As long as it runs, the copy in the right place could not start.
    #[gpui::test]
    fn every_way_out_closes_it_and_only_one_helps(cx: &mut TestAppContext) {
        for (button, helps) in [(HELP, 1), ("Quit", 0)] {
            let (window, helped) = open(true, cx);
            let mut view = VisualTestContext::from_window(window.into(), cx);
            view.simulate_resize(SIZE);
            let place = view.debug_bounds(button).unwrap().center();
            view.simulate_click(place, Modifiers::none());
            view.run_until_parked();
            assert_eq!((helped.get(), is_open(window, cx)), (helps, false));
        }
        let main = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        let keys = [
            ("enter", 1),
            ("escape", 0),
            (&*format!("{main}-w"), 0),
            (&*format!("{main}-q"), 0),
        ];
        for (keys, helps) in keys {
            let (window, helped) = open(true, cx);
            cx.simulate_keystrokes(window.into(), keys);
            cx.run_until_parked();
            assert_eq!(
                (helped.get(), is_open(window, cx)),
                (helps, false),
                "{keys}"
            );
        }
        let (window, _) = open(false, cx);
        cx.simulate_keystrokes(window.into(), "enter");
        assert!(!is_open(window, cx), "nothing helps, so it is only read");
    }
}
