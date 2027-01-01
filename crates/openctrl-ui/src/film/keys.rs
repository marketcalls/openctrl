//! The keyboard, as people know it from other windows with a timeline. Every key does what a button or a sentence does, too.

use crate::editors::main_key;
use crate::film::rows::chosen_hidden;
use crate::film::tools::Tool;
use crate::film::{FilmWindow, mouse::Mouse};
use gpui::{Context, KeyDownEvent, Window};
use openctrl_core::film::{Millis, Moment, Order, Stretch, Use};

/// How far an arrow key goes with Shift, in thousandths of a second. Without it, it is one picture.
const FAR: i64 = 1_000;
/// For one press of the keys that go closer.
const CLOSER: f32 = 1.5;

impl FilmWindow {
    /// What no slider and no button wanted for itself.
    pub(super) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = event.keystroke.modifiers;
        let handled = match main_key(&keys) {
            // Control with Alt types letters on many keyboards for Windows.
            true if !keys.alt => self.command(event, window, cx),
            true => false,
            false if keys.alt || keys.control || keys.platform => false,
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
        let order = match event.keystroke.key.as_str() {
            "w" => Order::Use(Use::Close),
            "s" => self.save(),
            "c" => Order::Use(Use::Copy),
            "z" if event.keystroke.modifiers.shift => Order::Redo(1),
            "y" => Order::Redo(1),
            "z" => Order::Undo(1),
            "+" | "=" => return self.goes_closer(CLOSER, window, cx),
            "-" => return self.goes_closer(1.0 / CLOSER, window, cx),
            "0" => return self.goes_closer(f32::MIN_POSITIVE, window, cx),
            _ => return false,
        };
        self.give(&[order], window, cx);
        true
    }

    /// Around the line for now.
    fn goes_closer(&mut self, factor: f32, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let scope = self.scope(&self.tracks(window));
        self.timeline.close = scope.closer(factor, scope.x(self.here()));
        cx.notify();
        true
    }

    fn plain_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let shift = event.keystroke.modifiers.shift;
        // Return and Space press a button that has the keyboard.
        let on_desk = self.focus.is_focused(window);
        let goes = |to: Moment| Order::GoTo(to);
        let order = match event.keystroke.key.as_str() {
            "tab" => {
                match shift {
                    true => window.focus_prev(cx),
                    false => window.focus_next(cx),
                }
                return true;
            }
            "escape" => {
                self.escape(window, cx);
                return true;
            }
            "left" if shift => goes(Moment::By(-FAR)),
            "right" if shift => goes(Moment::By(FAR)),
            key @ ("left" | "right") => {
                self.steps(key == "left", cx);
                return true;
            }
            "home" => goes(Moment::AfterStart(Millis(0))),
            "end" => goes(Moment::BeforeEnd(Millis(0))),
            key @ ("i" | "o") => {
                self.sets_end(key == "i", window, cx);
                return true;
            }
            "backspace" | "delete" => self.deletes(),
            "space" if on_desk => self.play_or_pause(),
            _ => return false,
        };
        self.give(&[order], window, cx);
        let here = self.here();
        self.shows_in_timeline(here);
        true
    }

    pub(super) fn play_or_pause(&self) -> Order {
        match self.plays() {
            true => Order::Pause,
            false => Order::Play,
        }
    }

    /// As the settings say, so the key does the same as the button.
    pub(super) fn save(&self) -> Order {
        Order::Use(Use::Save(self.ways.format, self.ways.size))
    }

    /// What is chosen goes: a hidden place while the person hides something, or else the part.
    fn deletes(&self) -> Order {
        match chosen_hidden(&self.now_of(&self.cutter)) {
            Some((number, _)) if self.tool == Tool::Hide => Order::ShowAgain(Some(number)),
            _ => Order::CutOut(Stretch::Chosen),
        }
    }

    /// One thing after the other, until only the video is left.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let holds = !matches!(std::mem::take(&mut self.mouse), Mouse::Free);
        if holds || self.trial.is_some() {
            return self.gives_up(cx);
        }
        window.focus(&self.focus, cx);
        if self.ways.hidden.take().is_none() {
            self.cutter.choose_nothing();
        }
    }
}
