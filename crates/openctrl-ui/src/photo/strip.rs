//! The last pictures and videos, in the row at the bottom.

use crate::editors;
use crate::photo::PhotoWindow;
use gpui::{ClickEvent, Context, IntoElement};

impl PhotoWindow {
    pub fn strip(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        editors::strip(&self.last, &self.theme, |number| {
            cx.listener(move |this, _: &ClickEvent, _, _| this.host.open_picture(number))
        })
    }
}
