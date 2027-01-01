//! Typing the words of a text or a bubble, right below it on the desk. The picture shows each letter at once.

use crate::parts::SEMIBOLD;
use crate::photo::PhotoWindow;
use crate::photo::view::Placed;
use crate::text_input::TextEvent;
use gpui::{
    BoxShadow, Context, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px,
    rgba,
};
use openctrl_core::editor::{Order, Setting, Tool, Which};
use openctrl_picture::{Mark, MarkId, Sheet};
use std::sync::Arc;

const WIDTH: f32 = 280.0;
/// As much as the field needs for one line, with the room below the mark.
const HEIGHT: f32 = 36.0;
const GAP: f32 = 12.0;
/// The buttons at the bottom of the desk stay free.
const BOTTOM: f32 = 84.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Typing {
    mark: MarkId,
    /// It was put just now, so without words nothing of it stays.
    new: bool,
    /// Until the first letter, a new one only shows where its words will stand.
    written: bool,
}

impl PhotoWindow {
    /// The only mark that is chosen, if it has words.
    fn takes_words(&self) -> Option<&Arc<Mark>> {
        let [chosen] = self.work.chosen() else {
            return None;
        };
        let mut marks = self.work.sheet().marks.iter();
        marks.find(|mark| mark.id == *chosen && self.has_words(mark.id))
    }

    /// With the words that are there, and with this letter behind them.
    pub fn begin_typing(&mut self, letter: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.type_into(letter, false, window, cx);
    }

    fn type_into(&mut self, letter: &str, new: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mark) = self.takes_words() else {
            return;
        };
        let mark_id = mark.id;
        let words = match new {
            true => String::new(),
            false => format!("{}{letter}", mark.style.words),
        };
        self.end_series();
        if new {
            self.work.go_on_with_last_step(); // the text and its words are one
        } else {
            self.work.begin_series();
        }
        self.typing = Some(Typing {
            mark: mark_id,
            new,
            written: !new,
        });
        self.fields.typing.update(cx, |field, cx| {
            field.set_text(&words, cx);
            window.focus(field.focus(), cx);
        });
        cx.notify();
    }

    /// A text that was put just now waits for its words.
    pub fn type_into_a_new_one(
        &mut self,
        before: &Sheet,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(mark) = self.takes_words().map(|mark| mark.id) else {
            return;
        };
        if before.marks.iter().any(|old| old.id == mark) {
            return; // it was only moved
        }
        self.type_into("", true, window, cx);
    }

    /// After something else in the window had the keyboard, such as a color for the text.
    pub fn write_on(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.typing.is_some() {
            let field = self.fields.typing.read(cx).focus().clone();
            window.focus(&field, cx);
        }
    }

    pub fn typed(&mut self, event: &TextEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(typing) = &mut self.typing else {
            return;
        };
        let words = match event {
            TextEvent::Changed => self.fields.typing.read(cx).text().to_string(),
            TextEvent::Submitted(text) => text.clone(),
        };
        typing.written |= !words.is_empty();
        let is_written = typing.written;
        let now = self.takes_words().map(|mark| &mark.style.words);
        if is_written && now.is_some_and(|now| *now != words) {
            let order = Order::Set {
                which: Which::Chosen,
                settings: vec![Setting::Words(words)],
            };
            self.steer("Words", order, window, cx);
        }
        if matches!(event, TextEvent::Submitted(_)) {
            self.end_typing(window, cx);
        }
    }

    pub fn end_typing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(typing) = self.typing.take() else {
            return;
        };
        window.focus(&self.focus, cx);
        cx.notify();
        if !self.has_no_words(typing) {
            return self.end_series();
        }
        // Nobody could see or find a text without words. A new one goes as if it had never been there.
        if typing.new {
            return self.give_up_series(window, cx);
        }
        let before = self.work.sheet().clone();
        self.work.settle();
        self.work.try_out(&Order::Delete(Which::Chosen));
        self.end_series();
        self.after(&before, window, cx);
    }

    /// For a window that is closed in the middle of it.
    pub fn sheet_to_keep(&self) -> Sheet {
        let mut sheet = self.work.sheet().clone();
        if let Some(typing) = self.typing.filter(|typing| self.has_no_words(*typing)) {
            sheet.marks.retain(|mark| mark.id != typing.mark);
        }
        sheet
    }

    /// A bubble is there without words, too.
    fn has_no_words(&self, typing: Typing) -> bool {
        self.takes_words().is_some_and(|it| {
            let is_empty = !typing.written || it.style.words.trim().is_empty();
            it.id == typing.mark && it.kind.tool() == Tool::Text && is_empty
        })
    }

    /// Something else was chosen, or the mark is gone.
    pub fn typing_goes_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mark = self.takes_words().map(|mark| mark.id);
        if self.typing.is_some_and(|typing| Some(typing.mark) != mark) {
            self.typing = None;
            self.end_series();
            window.focus(&self.focus, cx);
        }
    }

    pub fn word_field(
        &self,
        placed: &Placed,
        window: &Window,
        _: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        self.typing?;
        let mark = self.takes_words()?;
        let area = mark.area(self.work.sheet().scale, &self.letters);
        let area = placed.area_on_desk(&area);
        let room = self.room(window);
        let most = (room.width - WIDTH - GAP).max(GAP);
        let left = area.x.max(GAP).min(most);
        let lowest = (room.height - BOTTOM - HEIGHT).max(GAP);
        let top = (area.bottom() + GAP).max(GAP).min(lowest);
        let theme = self.theme;
        let shadow =
            BoxShadow::new(px(0.0), px(8.0), rgba(0x1f112629).into()).blur_radius(px(24.0));
        Some(
            div()
                .id("words")
                .debug_selector(|| "words".into())
                .occlude()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(WIDTH))
                .min_h(px(HEIGHT))
                .px(px(11.0))
                .py(px(7.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(theme.pointer)
                .bg(theme.surface)
                .shadow(vec![shadow])
                .text_size(px(14.0))
                .line_height(px(20.0))
                .font_weight(SEMIBOLD)
                .child(self.fields.typing.clone()),
        )
    }
}
