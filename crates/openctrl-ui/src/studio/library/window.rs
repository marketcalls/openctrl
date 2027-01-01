//! The window of the library.

use gpui::{Context, IntoElement, Render, Window, div};

pub struct LibraryWindow;

impl Render for LibraryWindow {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
