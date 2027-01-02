//! The keyboard. Every key does what the mouse and a sentence do, too.

use super::{LibraryWindow, Wants};
use crate::editors::main_key;
use crate::studio::SaveAs;
use crate::studio::library::acts::Act;
use crate::studio::library::rows::Arrow;
use crate::studio::library::said::Turn;
use gpui::{Context, KeyDownEvent, Window, point, px};

impl LibraryWindow {
    /// What the field would take for itself, although somebody who looks for pictures means those.
    pub(super) fn key_before_the_field(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = self.field.read(cx);
        let is_in_field = field.focus().is_focused(window) && !field.is_composing();
        if !is_in_field || event.keystroke.modifiers.modified() {
            return;
        }
        let is_empty = field.text().is_empty();
        match event.keystroke.key.as_str() {
            "enter" | "down" => {
                window.focus(&self.focus, cx);
                self.arrange(window);
                if self.choice.is_nothing() && self.shown.len() > 0 {
                    self.choice.only(0, &self.shown);
                }
            }
            "escape" if is_empty => window.focus(&self.focus, cx),
            "escape" => self.field.update(cx, |field, cx| field.clear(cx)),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// What nobody else wanted for itself.
    pub(super) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keys = event.keystroke.modifiers;
        let key = event.keystroke.key.as_str();
        let is_handled = match main_key(&keys) {
            _ if self.menu.is_some() => self.menu_key(key, window, cx),
            // Control with Alt types letters on many keyboards for Windows.
            true if !keys.alt => self.command(key, window, cx),
            true => false,
            false => self.plain_key(key, keys.shift, window, cx),
        };
        if is_handled {
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn command(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key {
            "f" => {
                let field = self.field.read(cx).focus().clone();
                window.focus(&field, cx);
            }
            "a" => {
                let all = self.shown.numbered().iter().map(|card| card.id.clone());
                self.choice.these(all, &self.shown);
            }
            "c" => self.do_with_chosen(Act::Copy, cx),
            "p" => self.do_with_chosen(Act::Print, cx),
            "s" => self.do_with_chosen(Act::Save(SaveAs::default()), cx),
            "z" => cx.emit(Wants::Undo),
            "o" => cx.emit(Wants::OpenFile(None)),
            "w" => window.remove_window(),
            _ => return false,
        }
        true
    }

    fn plain_key(
        &mut self,
        key: &str,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match key {
            "tab" if shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            "escape" => {
                window.focus(&self.focus, cx);
                self.choice.let_go();
            }
            // Everywhere else, Return and the arrows belong to what has the keyboard.
            _ if !self.focus.is_focused(window) => return false,
            "left" => self.go(Arrow::Left, shift, window),
            "right" => self.go(Arrow::Right, shift, window),
            "up" => self.go(Arrow::Up, shift, window),
            "down" => self.go(Arrow::Down, shift, window),
            "home" => self.go_to(0, shift, window),
            "end" => self.go_to(self.shown.len().saturating_sub(1), shift, window),
            "pageup" => self.turn(Turn::Back, window),
            "pagedown" => self.turn(Turn::On, window),
            "enter" => self.do_with_chosen(Act::Open, cx),
            "delete" | "backspace" => self.do_with_chosen(Act::Delete, cx),
            "menu" => self.menu_of_chosen(window, cx),
            "f10" if shift => self.menu_of_chosen(window, cx),
            _ => return false,
        }
        true
    }

    fn go(&mut self, arrow: Arrow, shift: bool, window: &Window) {
        self.arrange(window);
        let place = match self.choice.at() {
            // The next one after something was deleted stands there already.
            Some(at) if self.choice.is_nothing() => at,
            Some(at) => self.rows.next(at, arrow),
            None => self.first_in_view(window),
        };
        self.go_to(place, shift, window);
    }

    fn go_to(&mut self, place: usize, shift: bool, window: &Window) {
        if self.shown.len() == 0 {
            return;
        }
        if shift && !self.choice.is_nothing() {
            self.choice.up_to(place, &self.shown);
        } else {
            self.choice.only(place, &self.shown);
        }
        self.show_chosen(window);
    }

    /// With several, only if it is possible with several. Otherwise with the one where the keyboard is.
    pub(super) fn do_with_chosen(&mut self, act: Act, cx: &mut Context<Self>) {
        let mut cards = self.chosen();
        if cards.len() > 1 && !act.takes_several() {
            let here = self.choice.at().and_then(|place| self.shown.card(place));
            let here = here.filter(|card| self.choice.has(&card.id)).cloned();
            cards = here
                .or_else(|| cards.first().cloned())
                .into_iter()
                .collect();
        }
        if !cards.is_empty() {
            cx.emit(Wants::Do(act, cards));
        }
    }

    /// Below the corner of the chosen one.
    fn menu_of_chosen(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.show_chosen(window);
        let Some(place) = self.choice.at().filter(|_| !self.choice.is_nothing()) else {
            return;
        };
        let at = self.corner_of(place, window);
        self.open_menu(point(px(at.0), px(at.1)), cx);
    }
}
