//! The window itself. Plain on purpose: the owner chooses the look before the real one is built.

use crate::events::Events;
use crate::shortcut::ShortcutError;
use gpui::{
    Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Styled, Window,
    div, px, rgb,
};

pub struct CommandWindow {
    focus: FocusHandle,
    shortcut: Result<(), ShortcutError>,
    events: Events,
    /// Shown, but not yet reported as ready.
    getting_ready: bool,
}

impl CommandWindow {
    pub fn new(
        shortcut: Result<(), ShortcutError>,
        events: Events,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        CommandWindow {
            focus,
            shortcut,
            events,
            getting_ready: false,
        }
    }

    /// Text for the person, if something is wrong.
    pub fn notice(&self) -> Option<&str> {
        match self.shortcut {
            Ok(()) => None,
            Err(ShortcutError::Refused(_)) => {
                Some("This shortcut is not available. Choose another one in Settings.")
            }
        }
    }

    /// Call it just before the window is shown.
    pub fn prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.getting_ready = true;
        cx.notify();
    }

    pub fn hidden(&mut self) {
        self.getting_ready = false;
    }

    /// Reports `ready` once a picture is on the screen and the window has the keyboard. Only then can a person type.
    fn report_ready(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.getting_ready {
            return;
        }
        if window.is_window_active() {
            self.getting_ready = false;
            self.events.send("ready");
        } else {
            self.look_again_after_this_frame(window, cx);
        }
    }

    fn look_again_after_this_frame(&self, window: &Window, cx: &mut Context<Self>) {
        let this = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let _ = this.update(cx, |this, cx| this.report_ready(window, cx));
        });
    }
}

impl Render for CommandWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.getting_ready {
            self.look_again_after_this_frame(window, cx);
        }
        let text = self.notice().unwrap_or("What should be done?").to_string();
        div()
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .items_center()
            .px(px(20.0))
            .bg(rgb(0xffffff))
            .text_color(rgb(0x606060))
            .child(text)
    }
}
