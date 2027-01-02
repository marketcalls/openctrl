//! The bar at the top: where pictures come from, what this one is, and what to do with it.

use crate::editors::{self, Sign, State};
use crate::parts::{Button, Kind};
use crate::photo::PhotoWindow;
use crate::window_bar::quiet;
use gpui::{
    ClickEvent, Context, IntoElement, ParentElement, StatefulInteractiveElement, Styled, Window,
    div, px,
};
use openctrl_core::editor::{Order, Use};

impl PhotoWindow {
    pub fn was_changed(&mut self, cx: &mut Context<Self>) {
        self.state = State::changed(self.host.now(), cx);
    }

    pub fn was_saved(&mut self, cx: &mut Context<Self>) {
        self.state = State::saved(self.host.now(), cx);
        cx.notify();
    }

    /// Such as "780 x 520, taken today at 10:42".
    pub fn detail(&self) -> String {
        let layout = self.layout();
        let (width, height) = (layout.width.round(), layout.height.round());
        let taken = &self.work.sheet().about.taken;
        match self.state.in_words(taken, &self.host.now()) {
            Some(when) => format!("{width} x {height}, {when}"),
            None => format!("{width} x {height}"),
        }
    }

    pub fn title_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let about = &self.work.sheet().about;
        let names = [about.title.trim(), about.app.trim(), "Picture"];
        let name = names.into_iter().find(|name| !name.is_empty());
        let order = |order: Order| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, window, cx| {
                this.give(order.clone(), window, cx);
            })
        };
        let button = |label: &'static str, kind, what: Use| {
            Button::new(label, kind, &theme, order(Order::Use(what))).in_window()
        };
        let actions = div()
            .flex_none()
            .flex()
            .gap(px(8.0))
            .pl(px(8.0))
            .child(button("Copy", Kind::Quiet, Use::Copy))
            .child(button("Send", Kind::Quiet, Use::Insert))
            .child(button("Save", Kind::Main, Use::Save(None)));
        let library = quiet("Library", Sign::Library, true, &theme)
            .on_click(cx.listener(|this, _, _, _| this.host.show_library()));
        let take = quiet("Take", Sign::Camera, true, &theme)
            .on_click(cx.listener(|this, _, _, _| this.host.take_another()));
        let undo =
            quiet("Undo", Sign::Undo, self.work.can_undo(), &theme).on_click(order(Order::Undo(1)));
        let redo =
            quiet("Redo", Sign::Redo, self.work.can_redo(), &theme).on_click(order(Order::Redo(1)));
        editors::title_bar(
            vec![library.into_any_element(), take.into_any_element()],
            name.unwrap_or_default(),
            self.detail(),
            vec![
                undo.into_any_element(),
                redo.into_any_element(),
                actions.into_any_element(),
            ],
            window,
            &theme,
        )
    }
}
