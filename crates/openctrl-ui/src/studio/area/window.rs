//! The window over one display, on which the area is drawn.

use gpui::{Context, IntoElement, Render, Window, div};

pub struct AreaWindow;

impl Render for AreaWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
