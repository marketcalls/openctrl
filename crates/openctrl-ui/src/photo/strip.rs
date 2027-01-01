//! The last pictures and videos, in the row at the bottom.

use crate::icon::Icon;
use crate::parts::{SEMIBOLD, pressable, reachable};
use crate::photo::draw::for_the_screen;
use crate::photo::host::LastPicture;
use crate::photo::{PhotoWindow, STRIP};
use gpui::{
    App, BoxShadow, Context, Div, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, RenderImage, StatefulInteractiveElement, Styled, StyledImage, div, img,
    prelude::FluentBuilder, px, rgb, rgba,
};
use std::sync::Arc;

const WIDTH: f32 = 104.0;
const HEIGHT: f32 = 58.0;

pub struct Small {
    about: LastPicture,
    /// Nothing if it was empty.
    picture: Option<Arc<RenderImage>>,
}

pub fn small_pictures(pictures: Vec<LastPicture>) -> Vec<Small> {
    pictures
        .into_iter()
        .map(|about| {
            let picture = for_the_screen(about.small.as_ref().clone());
            Small {
                picture: picture.map(|(picture, _)| Arc::new(picture)),
                about,
            }
        })
        .collect()
}

/// Or the graphics card keeps them for as long as the app runs.
pub fn drop_all(pictures: &mut Vec<Small>, cx: &mut App) {
    for picture in pictures.drain(..).filter_map(|small| small.picture) {
        cx.drop_image(picture, None);
    }
}

impl PhotoWindow {
    pub fn strip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let nothing = self.last.is_empty().then(|| {
            div()
                .pl(px(4.0))
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(theme.muted)
                .child("Pictures that you take stand here.")
        });
        let pictures: Vec<_> = self
            .last
            .iter()
            .map(|small| self.small(small, cx))
            .collect();
        div()
            .id("last pictures")
            .h(px(STRIP))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .pl(px(14.0))
            .pr(px(18.0))
            .overflow_x_scroll()
            .border_t_1()
            .border_color(theme.line)
            .bg(theme.side)
            .children(nothing)
            .children(pictures)
    }

    fn small(&self, small: &Small, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let about = &small.about;
        let number = about.number;
        let weight = if about.open {
            SEMIBOLD
        } else {
            FontWeight::MEDIUM
        };
        let ring = if self.is_dark() {
            theme.line
        } else {
            rgb(0xd6d0da)
        };
        let ring = BoxShadow::new(px(0.0), px(0.0), ring.into()).spread_radius(px(1.0));
        let picture = small.picture.clone().map(|picture| {
            img(picture)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .rounded(px(4.0))
        });
        let frame = div()
            .relative()
            .w(px(WIDTH + 8.0))
            .h(px(HEIGHT + 8.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .border_2()
            .border_color(if about.open { theme.text } else { rgba(0) })
            .child(
                div()
                    .w(px(WIDTH))
                    .h(px(HEIGHT))
                    .rounded(px(4.0))
                    .bg(theme.quiet)
                    .shadow(vec![ring])
                    .children(picture),
            )
            .children(about.length.as_deref().map(length));
        let words = |text: &str| {
            div()
                .truncate()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .child(text.to_string())
        };
        let label = match &about.length {
            Some(length) => format!("{}, {}, {length} long", about.name, about.when),
            None => format!("{}, {}", about.name, about.when),
        };
        let selector = label.clone();
        reachable(pressable(format!("picture {number}"), label), &theme)
            .debug_selector(move || selector)
            .w(px(WIDTH + 8.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .rounded(px(8.0))
            .when(!about.open, |small| {
                small.hover(|small| small.opacity(0.85))
            })
            .child(frame)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pl(px(4.0))
                    .child(words(&about.name).font_weight(weight))
                    .child(words(&about.when).text_color(theme.muted)),
            )
            .on_click(cx.listener(move |this, _, _, _| this.host.open_picture(number)))
    }
}

/// How long a video is, on its picture.
fn length(length: &str) -> Div {
    let white = rgb(0xffffff);
    div()
        .absolute()
        .right(px(6.0)) // the line around it takes the rest
        .bottom(px(6.0))
        .h(px(18.0))
        .flex()
        .items_center()
        .gap(px(3.0))
        .pl(px(5.0))
        .pr(px(6.0))
        .rounded(px(4.0))
        .bg(rgba(0x1f1126e0))
        .text_size(px(11.0))
        .line_height(px(14.0))
        .font_weight(SEMIBOLD)
        .text_color(white)
        .child(Icon::Play.draw(px(9.0), white))
        .child(length.to_string())
}
