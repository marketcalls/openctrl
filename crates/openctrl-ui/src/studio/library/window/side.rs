//! The choices at the side: every kind, every app, and every own word, each with the number of its pictures.

use super::LibraryWindow;
use crate::editors::Sign;
use crate::parts::{SEMIBOLD, pressable, reachable};
use crate::studio::library::wanted::Side;
use gpui::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, Role, StatefulInteractiveElement,
    Styled, div, prelude::FluentBuilder, px,
};
use openctrl_core::album::Kind;

pub const WIDTH: f32 = 232.0;

impl LibraryWindow {
    pub(super) fn side(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let counts = self.shown.counts.clone().unwrap_or_default();
        let all = counts.pictures + counts.videos + counts.moving;
        let kinds = [
            (Sign::Library, "All", all, Side::All),
            (
                Sign::Camera,
                "Pictures",
                counts.pictures,
                Side::Kind(Kind::Picture),
            ),
            (
                Sign::Video,
                "Videos",
                counts.videos,
                Side::Kind(Kind::Video),
            ),
            (
                Sign::Moving,
                "Moving GIFs",
                counts.moving,
                Side::Kind(Kind::Moving),
            ),
        ];
        // An empty choice is no choice. But the one that is set stays, or nobody would know why there is nothing.
        let kinds = kinds
            .into_iter()
            .filter(|(_, _, count, side)| *count > 0 || *side == self.wanted.side)
            .map(|(sign, name, count, side)| self.row(sign, name, count, side, cx));
        let kinds: Vec<_> = kinds.collect();
        let rows =
            |all: &[(String, usize)], sign, side: fn(String) -> Side, cx: &mut Context<_>| {
                let row = |(name, count): &(String, usize)| {
                    self.row(sign, name, *count, side(name.clone()), cx)
                };
                all.iter().map(row).collect::<Vec<_>>()
            };
        let apps = rows(&counts.apps, Sign::Window, Side::App, cx);
        let own = rows(&counts.own_words, Sign::Tag, Side::OwnWord, cx);
        div()
            .id("choices")
            .role(Role::ListBox)
            .aria_label("Which pictures")
            .w(px(WIDTH))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .px(px(10.0))
            .py(px(14.0))
            .overflow_y_scroll()
            .border_r_1()
            .border_color(theme.line)
            .bg(theme.side)
            .children(kinds)
            .when(!apps.is_empty(), |side| {
                side.child(self.heading("From")).children(apps)
            })
            .when(!own.is_empty(), |side| {
                side.child(self.heading("My words")).children(own)
            })
    }

    fn heading(&self, text: &'static str) -> Div {
        div()
            .flex_none()
            .pt(px(20.0))
            .pb(px(5.0))
            .pl(px(10.0))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(self.theme.muted)
            .child(text)
    }

    fn row(
        &self,
        sign: Sign,
        name: &str,
        count: usize,
        side: Side,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = self.theme;
        let is_chosen = self.wanted.side == side;
        let selector = name.to_string();
        reachable(
            pressable(format!("{side:?}"), format!("{name}, {count}")),
            &theme,
        )
        .role(Role::ListBoxOption)
        .aria_selected(is_chosen)
        .debug_selector(move || selector)
        .h(px(36.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(11.0))
        .px(px(10.0))
        .rounded(px(6.0))
        .text_size(px(14.0))
        .line_height(px(20.0))
        .when(is_chosen, |row| row.bg(theme.chosen).font_weight(SEMIBOLD))
        .when(!is_chosen, |row| row.hover(|row| row.bg(theme.quiet)))
        .on_click(cx.listener(move |this, _, _, cx| this.choose_side(side.clone(), cx)))
        .child(sign.draw(px(18.0), theme.text))
        .child(div().flex_1().min_w_0().truncate().child(name.to_string()))
        .child(
            div()
                .flex_none()
                .text_size(px(13.0))
                .line_height(px(18.0))
                .font_weight(gpui::FontWeight::NORMAL)
                .text_color(theme.muted)
                .child(count.to_string()),
        )
    }
}
