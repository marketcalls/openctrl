//! The bar at the top: the field for searching, and where new pictures come from. It is the title bar of the window, too.

use super::{LibraryWindow, Wants};
use crate::editors::Sign;
use crate::parts::{Button, Kind, SEMIBOLD};
use crate::studio::library::words;
use crate::window_bar::{
    BAR, BESIDE_THE_BUTTONS, has_buttons_before, moves_the_window, quiet, window_buttons,
};
use gpui::{
    ClickEvent, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Role,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

const MAC: bool = cfg!(target_os = "macos");

/// Where the name of the window begins without buttons before it, and where it ends.
const BEGINS: f32 = 18.0;
const ENDS: f32 = 231.0;
const FIELD: f32 = 460.0;

impl LibraryWindow {
    pub(super) fn top(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let begins = if has_buttons_before(window) {
            BESIDE_THE_BUTTONS
        } else {
            BEGINS
        };
        let title = moves_the_window(div().id("title"))
            .w(px(ENDS - begins))
            .h_full()
            .flex_none()
            .flex()
            .items_center()
            .text_size(px(15.0))
            .line_height(px(20.0))
            .font_weight(SEMIBOLD)
            .child("Library");
        let wants = |wants: Wants| {
            cx.listener(move |_: &mut Self, _: &ClickEvent, _, cx| cx.emit(wants.clone()))
        };
        let undo = self
            .can_undo
            .then(|| quiet("Undo", Sign::Undo, true, &theme).on_click(wants(Wants::Undo)));
        let open = Button::new(
            "Open a file",
            Kind::Quiet,
            &theme,
            wants(Wants::OpenFile(None)),
        );
        let take = Button::new(
            "Take a picture",
            Kind::Main,
            &theme,
            wants(Wants::TakePicture),
        );
        let actions = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .when(!MAC, |actions| actions.pr(px(5.0)))
            .children(undo)
            .child(open.in_window())
            .child(take.in_window());
        div()
            .h(px(BAR))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.0))
            .pl(px(begins))
            .pr(px(if MAC { 18.0 } else { 7.0 }))
            .border_b_1()
            .border_color(theme.line)
            .child(title)
            .child(self.search_field(cx))
            .child(
                moves_the_window(div().id("free"))
                    .flex_1()
                    .min_w_0()
                    .h_full(),
            )
            .child(actions)
            .children((!MAC).then(|| window_buttons(window, &theme)))
    }

    fn search_field(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let found = self.shown.found.as_ref().map(|found| {
            let many = words::how_many(found.cards.len());
            div()
                .id("how many")
                .role(Role::Status)
                .aria_label(many.clone())
                .flex_none()
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(theme.muted)
                .child(many)
        });
        div()
            .id("search")
            .debug_selector(|| "Search".into())
            .w(px(FIELD))
            .min_w(px(200.0))
            .flex_shrink(1.0)
            .h(px(34.0))
            .flex()
            .items_center()
            .gap(px(9.0))
            .px(px(11.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(theme.edge)
            .text_size(px(14.0))
            .line_height(px(20.0))
            // Also beside the text.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    window.prevent_default();
                    let focus = this.field.read(cx).focus().clone();
                    window.focus(&focus, cx);
                }),
            )
            .child(Sign::Search.draw(px(17.0), theme.text))
            .child(div().flex_1().min_w_0().child(self.field.clone()))
            .children(found)
    }
}
