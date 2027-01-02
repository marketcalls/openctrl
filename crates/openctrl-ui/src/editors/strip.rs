//! The last pictures and videos, in the row at the bottom.

use super::{STRIP, for_the_screen};
use crate::parts::{pressable, reachable};
use crate::theme::Theme;
use crate::thumb::Thumb;
use gpui::{
    App, ClickEvent, Div, InteractiveElement, ParentElement, RenderImage, Stateful,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};
use openctrl_picture::Pixmap;
use std::sync::Arc;

const WIDTH: f32 = 104.0;
const HEIGHT: f32 = 58.0;

/// One in the row below the desk.
#[derive(Clone)]
pub struct LastPicture {
    /// The app knows it by this.
    pub number: u64,
    pub name: String,
    /// Such as "Today, 10:42".
    pub when: String,
    /// Of a video, such as "0:48".
    pub length: Option<String>,
    /// About as large as it is shown, which is 104 x 58 points.
    pub small: Arc<Pixmap>,
    /// The one that stands on the desk.
    pub open: bool,
}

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
                picture: picture.map(Arc::new),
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

/// `opens` makes what a press on the one with this number does.
pub fn strip<Click>(last: &[Small], theme: &Theme, opens: impl Fn(u64) -> Click) -> Stateful<Div>
where
    Click: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let nothing = last.is_empty().then(|| {
        div()
            .pl(px(4.0))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(theme.muted)
            .child("Pictures that you take stand here.")
    });
    let pictures = last
        .iter()
        .map(|it| small(it, theme).on_click(opens(it.about.number)));
    let pictures: Vec<_> = pictures.collect();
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

fn small(small: &Small, theme: &Theme) -> Stateful<Div> {
    let about = &small.about;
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
    reachable(pressable(format!("picture {}", about.number), label), theme)
        .debug_selector(move || selector)
        .flex_none()
        .rounded(px(8.0))
        .when(!about.open, |small| {
            small.hover(|small| small.opacity(0.85))
        })
        .child(thumb.draw(theme))
}
