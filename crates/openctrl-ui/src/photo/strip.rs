//! The last pictures and videos, in the row at the bottom.

use crate::parts::{pressable, reachable};
use crate::photo::draw::for_the_screen;
use crate::photo::host::LastPicture;
use crate::photo::{PhotoWindow, STRIP};
use crate::thumb::Thumb;
use gpui::{
    App, Context, InteractiveElement, IntoElement, ParentElement, RenderImage,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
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
        let thumb = Thumb {
            width: WIDTH,
            height: HEIGHT,
            name: &about.name,
            detail: &about.when,
            length: about.length.as_deref(),
            chosen: about.open,
            picture: small.picture.clone(),
        };
        let label = thumb.in_words();
        let selector = label.clone();
        reachable(pressable(format!("picture {number}"), label), &theme)
            .debug_selector(move || selector)
            .flex_none()
            .rounded(px(8.0))
            .when(!about.open, |small| {
                small.hover(|small| small.opacity(0.85))
            })
            .child(thumb.draw(&theme))
            .on_click(cx.listener(move |this, _, _, _| this.host.open_picture(number)))
    }
}
