//! Numbers on everything that can be pressed, so that a person can say which one they mean.
//!
//! One window for each display. Every click goes through it, and it exists only as long as the numbers are shown.

use crate::home::Preferences;
use crate::note::{System, close, hidden_window};
use crate::panel::Panel;
use crate::parts::SEMIBOLD;
use crate::place::{self, Marks, NUMBER};
use crate::theme::Theme;
use gpui::{
    AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Task,
    WeakEntity, Window, WindowHandle, div, px,
};
use openctrl_core::screen::Place;
use std::time::Duration;

/// Longer than this nobody looks for the right one.
pub const STAY: Duration = Duration::from_secs(60);
/// How often to look whether the person did something.
const LOOK_AGAIN: Duration = Duration::from_millis(100);
/// So long after a touch the numbers still stay. The first key of the bar goes down before the bar hears of it, and to be held it
/// has to stay down for a moment.
const PERHAPS_FOR_THE_BAR: Duration = Duration::from_millis(600);

/// What the person does with the bar. Its keys and its buttons are the way to say or to type a number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TheBar {
    #[default]
    Shown,
    /// They speak or type into it.
    Used,
    /// They have closed it, or work somewhere else again.
    Left,
}

pub struct Numbers {
    preferences: Entity<Preferences>,
    pub system: System,
    windows: Vec<WindowHandle<Sheet>>,
    bar: TheBar,
    /// The last touch was a click on one of its buttons.
    was_clicked: bool,
    /// Opens the windows, and closes them when it is time. Dropped with the numbers.
    keeping: Option<Task<()>>,
}

/// Nobody can see them any more, and nothing else took their place.
pub struct Left;

impl EventEmitter<Left> for Numbers {}

impl Numbers {
    pub fn new(preferences: Entity<Preferences>) -> Numbers {
        Numbers {
            preferences,
            system: System::default(),
            windows: Vec::new(),
            bar: TheBar::default(),
            was_clicked: false,
            keeping: None,
        }
    }

    pub fn bar_is(&mut self, bar: TheBar) {
        self.bar = bar;
    }

    pub fn bar_was_clicked(&mut self) {
        self.was_clicked = true;
    }

    /// The first place gets the 1.
    pub fn show(&mut self, places: &[Place], cx: &mut Context<Self>) {
        self.leave(cx);
        let sheets = place::marks(&(self.system.displays)(), places);
        let System {
            touches, scrolls, ..
        } = self.system;
        self.keeping = Some(cx.spawn(async move |this, cx| {
            let (mut before, scrolled) = (touches(), scrolls());
            for marks in sheets {
                if Self::open(&this, marks, cx).await.is_none() {
                    return;
                }
            }
            let (mut left, mut touched) = (STAY, Duration::ZERO);
            // After a click, or when the person scrolls, the numbers stand on something else.
            while !left.is_zero() && touched < PERHAPS_FOR_THE_BAR && scrolls() == scrolled {
                cx.background_executor().timer(LOOK_AGAIN).await;
                left = left.saturating_sub(LOOK_AGAIN);
                let bar = this.update(cx, |this, _| {
                    (this.bar, std::mem::take(&mut this.was_clicked))
                });
                let Ok((bar, was_clicked)) = bar else {
                    return;
                };
                if bar == TheBar::Used || was_clicked {
                    let now = touches();
                    if now != before {
                        left = STAY;
                    }
                    (before, touched) = (now, Duration::ZERO);
                }
                if bar == TheBar::Left || touches() != before {
                    touched += LOOK_AGAIN;
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.close(cx);
                cx.emit(Left);
            });
        }));
    }

    pub fn leave(&mut self, cx: &mut Context<Self>) {
        if self.keeping.take().is_some() {
            self.close(cx);
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        for window in self.windows.drain(..) {
            close(&mut Some(window), cx);
        }
    }

    #[cfg(test)]
    pub fn shown(&self, cx: &gpui::App) -> Vec<usize> {
        let sheets = self
            .windows
            .iter()
            .filter_map(|window| window.read(cx).ok());
        let numbers = sheets.flat_map(|sheet| sheet.marks.numbers.iter());
        numbers.map(|(number, _)| *number).collect()
    }

    async fn open(this: &WeakEntity<Self>, marks: Marks, cx: &mut gpui::AsyncApp) -> Option<()> {
        let at = marks.window;
        let window = this.update(cx, |this, cx| {
            let preferences = this.preferences.clone();
            cx.open_window(hidden_window(), move |window, cx| {
                cx.new(|cx| Sheet {
                    theme: preferences.read(cx).theme(window),
                    marks,
                })
            })
        });
        let window = window.ok()?.await;
        let window = window
            .inspect_err(|error| eprintln!("openctrl could not show the numbers: {error}"))
            .ok()?;
        if this
            .update(cx, |this, _| this.windows.push(window))
            .is_err()
        {
            let _ = window.update(cx, |_, window, _| window.remove_window());
            return None;
        }
        if let Ok(Some(panel)) = window.update(cx, |_, window, _| Panel::of(window)) {
            panel.prepare();
            panel.let_clicks_through();
            panel.show(at, false);
        }
        Some(())
    }
}

pub struct Sheet {
    pub theme: Theme,
    pub marks: Marks,
}

impl Render for Sheet {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let theme = &self.theme;
        let numbers = self.marks.numbers.iter().map(|(number, corner)| {
            // The box keeps its size, so that the number always stands at the same corner.
            let mark = div()
                .px(px(4.0))
                .h(NUMBER.height)
                .flex()
                .items_center()
                .rounded(px(5.0))
                .border_1()
                .border_color(theme.pointer)
                .bg(theme.surface)
                .text_size(px(12.0))
                .font_weight(SEMIBOLD)
                .text_color(theme.text)
                .child(number.to_string());
            div()
                .absolute()
                .left(corner.x)
                .top(corner.y)
                .w(NUMBER.width)
                .h(NUMBER.height)
                .flex()
                .child(mark)
        });
        div()
            .size_full()
            .relative()
            .font_family(".SystemUIFont")
            .children(numbers)
    }
}
