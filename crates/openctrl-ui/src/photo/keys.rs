//! The keyboard. Every key does what a button or a sentence does, too.

use crate::photo::mouse::Mouse;
use crate::photo::{MAC, PhotoWindow};
use gpui::{Context, KeyDownEvent, Modifiers, Window};
use openctrl_core::editor::{Amount, Order, Shift, Tool, Use, Which};

/// How far an arrow key moves a mark, and with Shift. In points.
const STEP: f32 = 1.0;
const LONG_STEP: f32 = 10.0;

/// The key for commands of this system.
pub fn main_key(keys: &Modifiers) -> bool {
    if MAC { keys.platform } else { keys.control }
}

impl PhotoWindow {
    /// What no field, slider or menu wanted for itself.
    pub fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = event.keystroke.modifiers;
        let handled = match main_key(&keys) {
            // Control with Alt types letters on many keyboards for Windows.
            true if !keys.alt => self.command(event, window, cx),
            true => false,
            false => self.plain_key(event, window, cx),
        };
        if handled {
            cx.stop_propagation();
        }
    }

    fn command(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let writes = self.writes(window, cx);
        let order = match event.keystroke.key.as_str() {
            "w" => Order::Use(Use::Close),
            "s" => Order::Use(Use::Save(None)),
            "p" => Order::Use(Use::Print),
            "+" | "=" => Order::Zoom(Some(Amount::Steps(1.0))),
            "-" => Order::Zoom(Some(Amount::Steps(-1.0))),
            "0" => Order::Zoom(None),
            _ if writes => return false,
            "z" if event.keystroke.modifiers.shift => Order::Redo(1),
            "y" => Order::Redo(1),
            "z" => Order::Undo(1),
            "c" => Order::Use(Use::Copy),
            "a" => Order::Choose(Which::All),
            _ => return false,
        };
        self.give(order, window, cx);
        true
    }

    fn plain_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let keys = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        let writes = self.writes(window, cx);
        // Return and Space press a button that has the keyboard.
        let on_desk = self.focus.is_focused(window);
        let by = if keys.shift { LONG_STEP } else { STEP };
        match key {
            "tab" if keys.shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            "escape" => self.escape(window, cx),
            _ if writes => return false,
            "backspace" | "delete" => self.delete(window, cx),
            "left" => self.nudge((-by, 0.0), window, cx),
            "right" => self.nudge((by, 0.0), window, cx),
            "up" => self.nudge((0.0, -by), window, cx),
            "down" => self.nudge((0.0, by), window, cx),
            "enter" if on_desk => return self.enter(window, cx),
            _ if on_desk => return self.letter(event, window, cx),
            _ => return false,
        }
        true
    }

    /// One thing after the other, until only the picture is left.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        window.focus(&self.focus, cx);
        if self.typing.is_some() {
            return self.end_typing(window, cx);
        }
        if self.asked.take().is_some() {
            return self.waiting.clear();
        }
        if self.ways.takes_color.take().is_some() {
            return;
        }
        if matches!(
            self.mouse,
            Mouse::Corners { .. } | Mouse::Part { .. } | Mouse::Hand(_)
        ) {
            self.mouse = Mouse::Free;
            return;
        }
        if self.ways.whole {
            self.ways.whole = false;
            return;
        }
        if !self.work.chosen().is_empty() || !self.work.chosen_part().is_empty() {
            return self.give(Order::LetGo, window, cx);
        }
        if self.shown_tool() != Tool::Move {
            self.give(Order::Take(Tool::Move), window, cx);
        }
    }

    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.close_corners(window, cx) {
            return true;
        }
        self.begin_typing("", window, cx);
        self.typing.is_some()
    }

    /// A number answers a question. Anything else begins to type into the text or the bubble that is chosen.
    fn letter(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(letter) = &event.keystroke.key_char else {
            return false;
        };
        if self.asks()
            && let Ok(number) = letter.parse()
        {
            let done = self.answer(number, window, cx);
            self.tell_why_not(&done);
            return true;
        }
        if letter.chars().any(char::is_control) {
            return false;
        }
        self.begin_typing(letter, window, cx);
        self.typing.is_some()
    }

    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.work.chosen().is_empty() {
            self.give(Order::Delete(Which::Chosen), window, cx);
        } else if !self.work.chosen_part().is_empty() {
            let behind = self.work.style().behind;
            self.give(Order::TakeOut(behind), window, cx);
        }
    }

    /// Only what is chosen. Otherwise a key that was pressed by mistake would move the last mark.
    fn nudge(&mut self, (x, y): (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        if !self.work.chosen().is_empty() {
            let order = Order::Move(Which::Chosen, Shift::By(x, y));
            self.steer("Move", order, window, cx);
        }
    }
}
