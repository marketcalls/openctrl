//! A small picture with its name below, as the last pictures of the editor and the library show it.

use crate::icon::Icon;
use crate::parts::SEMIBOLD;
use crate::theme::Theme;
use gpui::{
    BoxShadow, Div, FontWeight, ObjectFit, ParentElement, RenderImage, Styled, StyledImage, div,
    img, px, rgb, rgba,
};
use std::sync::Arc;

/// The frame around a chosen one, and the room in it.
pub const AROUND: f32 = 4.0;
/// From the frame to the words.
pub const GAP: f32 = 5.0;
/// Of the name, and of what stands below it.
pub const LINE: f32 = 16.0;

pub struct Thumb<'a> {
    /// Of the picture, without the frame.
    pub width: f32,
    pub height: f32,
    pub name: &'a str,
    /// Such as when it was taken.
    pub detail: &'a str,
    /// How long a video is, such as "0:48".
    pub length: Option<&'a str>,
    pub chosen: bool,
    /// Nothing if it is not there yet, or never will be.
    pub picture: Option<Arc<RenderImage>>,
}

impl Thumb<'_> {
    /// For a screen reader.
    pub fn in_words(&self) -> String {
        match self.length {
            Some(length) => format!("{}, {}, {length} long", self.name, self.detail),
            None => format!("{}, {}", self.name, self.detail),
        }
    }

    pub fn draw(self, theme: &Theme) -> Div {
        let weight = if self.chosen {
            SEMIBOLD
        } else {
            FontWeight::MEDIUM
        };
        let ring = if theme.is_dark() {
            theme.line
        } else {
            rgb(0xd6d0da)
        };
        let ring = BoxShadow::new(px(0.0), px(0.0), ring.into()).spread_radius(px(1.0));
        let picture = self.picture.map(|picture| {
            img(picture)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .rounded(px(4.0))
        });
        let frame = div()
            .relative()
            .w(px(self.width + 2.0 * AROUND))
            .h(px(self.height + 2.0 * AROUND))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .border_2()
            .border_color(if self.chosen { theme.text } else { rgba(0) })
            .child(
                div()
                    .w(px(self.width))
                    .h(px(self.height))
                    .rounded(px(4.0))
                    .bg(theme.quiet)
                    .shadow(vec![ring])
                    .children(picture),
            )
            .children(self.length.map(length));
        let words = |text: &str| {
            div()
                .truncate()
                .text_size(px(12.0))
                .line_height(px(LINE))
                .child(text.to_string())
        };
        div()
            .w(px(self.width + 2.0 * AROUND))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(frame)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pl(px(4.0))
                    .child(words(self.name).font_weight(weight))
                    .child(words(self.detail).text_color(theme.muted)),
            )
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
