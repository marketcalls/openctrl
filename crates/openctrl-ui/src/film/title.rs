//! The bar at the top: where videos come from, what this one is, and what to do with it.

use crate::editors::{self, Sign};
use crate::film::FilmWindow;
use crate::film::tip::{tip, with_main_key};
use crate::parts::{Button, Kind};
use crate::window_bar::quiet;
use gpui::{
    AnyElement, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement, Stateful,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use openctrl_core::film::{Order, Use};

/// What somebody can say instead of these buttons. Both lead to another window.
pub(super) const LIBRARY: &str = "show my pictures and videos";
pub(super) const TAKE: &str = "record an area";

impl FilmWindow {
    /// Such as "Video, 0:48, taken yesterday at 10:42".
    pub(super) fn detail(&self) -> String {
        let what = match self.is_only_sound() {
            true => "Sound",
            false => "Video",
        };
        let length = self.recorded.length;
        match self.state.in_words(&self.taken, &self.host.now()) {
            Some(when) => format!("{what}, {length}, {when}"),
            None => format!("{what}, {length}"),
        }
    }

    pub(super) fn title_bar(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = self.theme;
        let does = |works: bool, order: Order| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, window, cx| {
                // It stays readable, and a press says why not only if something could be done about it.
                if works {
                    this.give(std::slice::from_ref(&order), window, cx);
                }
            })
        };
        let is_clear = self.unclear().is_none();
        let button = |label: &'static str, kind, key, order: Order| {
            let words = order.in_words();
            let button = Button::new(label, kind, &theme, does(true, order)).in_window();
            let button = div()
                .id(label)
                .tooltip(tip(words, key, &theme))
                .child(button);
            match is_clear {
                true => button,
                false => button.opacity(0.5),
            }
        };
        let actions = div()
            .flex_none()
            .flex()
            .gap(px(8.0))
            .pl(px(8.0))
            .child(button(
                "Copy",
                Kind::Quiet,
                with_main_key!("C"),
                Order::Use(Use::Copy),
            ))
            .child(button("Send", Kind::Quiet, "", Order::Use(Use::Insert)))
            .child(button("Save", Kind::Main, with_main_key!("S"), self.save()));
        let library = quiet("Library", Sign::Library, true, &theme)
            .tooltip(tip(LIBRARY, "", &theme))
            .on_click(cx.listener(|this, _, _, _| this.host.show_library()));
        let take = quiet("Take", Sign::Camera, true, &theme)
            .tooltip(tip(TAKE, "", &theme))
            .on_click(cx.listener(|this, _, _, _| this.host.take_another()));
        let (undoes, redoes) = (
            is_clear && self.cutter.can_undo(),
            is_clear && self.cutter.can_redo(),
        );
        let undo = quiet("Undo", Sign::Undo, undoes, &theme)
            .tooltip(tip("undo", with_main_key!("Z"), &theme))
            .on_click(does(undoes, Order::Undo(1)));
        let redo = quiet("Redo", Sign::Redo, redoes, &theme)
            .tooltip(tip("redo", with_main_key!("Y"), &theme))
            .on_click(does(redoes, Order::Redo(1)));
        let any = |it: Stateful<gpui::Div>| -> AnyElement { it.into_any_element() };
        editors::title_bar(
            vec![any(library), any(take)],
            &self.name,
            self.detail(),
            vec![any(undo), any(redo), actions.into_any_element()],
            window,
            &theme,
        )
    }
}
