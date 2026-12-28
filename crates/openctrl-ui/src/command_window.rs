//! The window itself. Plain on purpose: the owner chooses the look before the real one is built.

use crate::events::Events;
use crate::line_input::{LineInput, Submitted};
use crate::shortcut::ShortcutError;
use gpui::{
    AppContext, Context, Entity, EventEmitter, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, Styled, Window, div, px, rgb,
};

/// The person pressed Escape.
pub struct Dismissed;

pub struct CommandWindow {
    input: Entity<LineInput>,
    shortcut: Result<(), ShortcutError>,
    events: Events,
    /// Shown, but not yet reported as ready.
    getting_ready: bool,
}

impl EventEmitter<Dismissed> for CommandWindow {}

impl CommandWindow {
    pub fn new(
        shortcut: Result<(), ShortcutError>,
        events: Events,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let input = LineInput::new("What should be done?", cx);
            window.focus(input.focus(), cx);
            input
        });
        cx.subscribe(&input, |this, _, submitted: &Submitted, _| {
            this.events.send_chars("submitted", submitted.chars);
        })
        .detach();
        CommandWindow {
            input,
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
        let focus = self.input.read(cx).focus().clone();
        window.focus(&focus, cx);
        self.getting_ready = true;
        cx.notify();
    }

    pub fn hidden(&mut self) {
        self.getting_ready = false;
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            cx.stop_propagation();
            cx.emit(Dismissed);
        }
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
        let notice = self.notice().map(|notice| {
            div()
                .text_size(px(12.0))
                .text_color(rgb(0xb00020))
                .child(notice.to_string())
        });
        div()
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .px(px(20.0))
            .bg(rgb(0xffffff))
            .text_color(rgb(0x202020))
            .child(self.input.clone())
            .children(notice)
    }
}
