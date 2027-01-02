//! What settings and first start are made of, besides the parts they share with the bar. Everything here also works without a mouse.

use crate::home::{OpenAgain, Permission, Preferences};
use crate::icon::{self, Icon};
use crate::parts::{Button, Kind, SEMIBOLD, pressable, reachable};
use crate::text_input::TextInput;
use crate::theme::Theme;
use gpui::{
    Anchor, AnyElement, App, AppContext, BoxShadow, ClickEvent, Context, Div, Entity, EventEmitter,
    FocusHandle, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, Render, Rgba, Role, ScrollHandle, SharedString,
    Stateful, StatefulInteractiveElement, Styled, Toggled, Window, anchored, deferred, div, point,
    prelude::FluentBuilder, px, rgba,
};

/// On or off. It shows what is set, so whoever draws it changes the setting first.
pub fn switch(
    name: impl Into<SharedString>,
    on: bool,
    theme: &Theme,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let name = name.into();
    let selector = name.to_string();
    let (ground, knob) = if on {
        (theme.action, theme.on_action)
    } else {
        (theme.switch_off, Theme::new(false, None).surface)
    };
    let toggled = if on { Toggled::True } else { Toggled::False };
    reachable(pressable(name.clone(), name), theme)
        .role(Role::Switch)
        .aria_toggled(toggled)
        .debug_selector(move || selector)
        .w(px(36.0))
        .h(px(22.0))
        .flex_none()
        .flex()
        .items_center()
        .when(on, |switch| switch.justify_end())
        .px(px(3.0))
        .rounded(px(11.0))
        .bg(ground)
        .child(div().size(px(16.0)).rounded(px(8.0)).bg(knob))
        .on_click(click)
}

/// One setting: what it is, a sentence about it, and the control.
pub fn row(
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    theme: &Theme,
    end: impl IntoElement,
) -> Div {
    let text = text.into();
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(14.0))
                .line_height(px(20.0))
                .font_weight(FontWeight::MEDIUM)
                .child(title.into()),
        )
        .children((!text.is_empty()).then(|| small(text, theme)));
    div()
        .flex()
        .items_center()
        .gap(px(24.0))
        .py(px(13.0))
        .child(words)
        .child(end)
}

/// Rows with a line between them.
pub fn rows(rows: Vec<Div>, theme: &Theme) -> Div {
    let last = rows.len().saturating_sub(1);
    let rows = rows.into_iter().enumerate().map(|(index, row)| {
        row.when(index < last, |row| {
            row.border_b_1().border_color(theme.line)
        })
    });
    div().flex().flex_col().children(rows)
}

/// A row with something below it that needs its whole width.
pub fn with(row: Div, below: Option<Div>) -> Div {
    let below = below.map(|below| div().pb(px(13.0)).child(below));
    div().flex().flex_col().child(row).children(below)
}

pub fn small(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div()
        .text_size(px(13.0))
        .line_height(px(18.0))
        .text_color(theme.muted)
        .child(text.into())
}

pub fn field(input: Entity<TextInput>, theme: &Theme) -> Div {
    div()
        .min_h(px(36.0))
        .flex()
        .items_center()
        .px(px(11.0))
        .py(px(7.0))
        .rounded(px(6.0))
        .border_1()
        .border_color(theme.edge)
        .bg(theme.surface)
        .text_size(px(14.0))
        .line_height(px(20.0))
        .child(input)
}

/// One of a few ways to go on, each with a sentence about it.
pub fn choice_row(
    name: &'static str,
    text: &'static str,
    icon: Icon,
    chosen: bool,
    theme: &Theme,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let line = if chosen { theme.action } else { theme.edge };
    let radio = radio()
        .border(px(if chosen { 2.0 } else { 1.0 }))
        .border_color(line)
        .when(chosen, |radio| radio.child(dot(theme.action)));
    choice(name, text, icon, chosen, radio, theme)
        .gap(px(12.0))
        .p(px(if chosen { 13.0 } else { 14.0 })) // the line takes the rest
        .border(px(if chosen { 2.0 } else { 1.0 }))
        .border_color(line)
        .on_click(click)
}

/// The same between other settings, where so many strong lines would be too much. Only the chosen one has one.
pub fn choice_in_list(
    name: &'static str,
    text: &'static str,
    icon: Icon,
    chosen: bool,
    theme: &Theme,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    quiet_choice(name, text, icon, chosen, None, theme).on_click(click)
}

/// The one of them that counts as long as nobody has chosen. It says so.
pub fn choice_at_first(
    name: &'static str,
    text: &'static str,
    icon: Icon,
    chosen: bool,
    theme: &Theme,
    click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    quiet_choice(name, text, icon, chosen, Some("Default"), theme).on_click(click)
}

/// `word` stands quietly before the circle.
fn quiet_choice(
    name: &'static str,
    text: &'static str,
    icon: Icon,
    chosen: bool,
    word: Option<&'static str>,
    theme: &Theme,
) -> Stateful<Div> {
    let radio = match chosen {
        true => radio()
            .bg(theme.action)
            .child(dot(theme.surface).debug_selector(move || format!("{name} is chosen"))),
        false => radio().border_1().border_color(theme.edge),
    };
    let (line, width) = match chosen {
        true => (theme.action, 2.0),
        false => (theme.line, 1.0),
    };
    let end = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(14.0))
        .children(word.map(|word| small(word, theme)))
        .child(radio);
    let about = word.map_or(text.to_string(), |word| format!("{word}. {text}"));
    choice(name, text, icon, chosen, end, theme)
        .aria_description(about)
        .gap(px(14.0))
        .px(px(17.0 - width))
        .py(px(14.0 - width))
        .border(px(width))
        .border_color(line)
}

fn choice(
    name: &'static str,
    text: &'static str,
    icon: Icon,
    chosen: bool,
    end: Div,
    theme: &Theme,
) -> Stateful<Div> {
    let toggled = if chosen {
        Toggled::True
    } else {
        Toggled::False
    };
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(15.0))
                .line_height(px(20.0))
                .font_weight(SEMIBOLD)
                .child(name),
        )
        .child(small(text, theme));
    reachable(pressable(name, name), theme)
        .role(Role::RadioButton)
        .aria_toggled(toggled)
        .aria_description(text)
        .debug_selector(move || name.into())
        .flex()
        .items_center()
        .rounded(px(10.0))
        .child(icon.draw(px(20.0), theme.text))
        .child(words)
        .child(end)
}

fn radio() -> Div {
    div()
        .size(px(18.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.0))
}

fn dot(color: Rgba) -> Div {
    div().size(px(8.0)).rounded(px(4.0)).bg(color)
}

/// What the person allowed in the system, and a button for what is missing.
/// `next` is the one to allow first, if that matters.
pub fn permission_rows(
    permissions: &[Permission],
    next: Option<usize>,
    theme: &Theme,
    preferences: &Entity<Preferences>,
    cx: &App,
) -> Div {
    let list = permissions.iter().enumerate().map(|(index, permission)| {
        let press = |change: fn(&mut Preferences, usize, &mut Context<Preferences>)| {
            let preferences = preferences.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                preferences.update(cx, |preferences, cx| change(preferences, index, cx));
            }
        };
        let button = |label, press| {
            let button = Button::new(label, Kind::Quiet, theme, press).in_window();
            match next == Some(index) {
                true => button.main(),
                false => button,
            }
        };
        let waits = preferences.read(cx).waits_for_new_start(index, permission);
        let end = match permission.granted {
            true => allowed(theme).into_any_element(),
            false if waits => button("Open openctrl again", press(|_, _, cx| cx.emit(OpenAgain)))
                .into_any_element(),
            false => button("Allow", press(Preferences::ask_for))
                .named(format!("Allow {}", permission.name))
                .into_any_element(),
        };
        row(
            permission.name.clone(),
            permission.reason.clone(),
            theme,
            end,
        )
    });
    let list = rows(list.collect(), theme);
    let not_again = preferences.read(cx).not_again().map(|why| {
        let warning = Icon::Warning.draw(icon::SIZE, theme.warning);
        notice(
            warning.into_any_element(),
            "openctrl did not open again",
            why,
            theme,
        )
        .debug_selector(|| "not again".into())
    });
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(list)
        .children(not_again)
}

fn allowed(theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(14.0))
        .line_height(px(20.0))
        .text_color(theme.success)
        .child(Icon::Check.draw(icon::SIZE, theme.success))
        .child("Allowed")
}

/// What a page of a small window is about.
pub fn heading(
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(20.0))
                .line_height(px(26.0))
                .font_weight(FontWeight::BOLD)
                .child(title.into()),
        )
        .child(
            div()
                .text_size(px(14.0))
                .line_height(px(21.0))
                .text_color(theme.muted)
                .child(text.into()),
        )
}

/// They stand below such a page.
pub fn buttons(list: Vec<Button>) -> Div {
    div()
        .flex_none()
        .flex()
        .gap(px(8.0))
        .px(px(32.0))
        .pt(px(18.0))
        .pb(px(28.0))
        .children(list)
}

/// Something to know, not to press.
pub fn notice(
    icon: AnyElement,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    theme: &Theme,
) -> Div {
    div()
        .flex()
        .gap(px(10.0))
        .px(px(12.0))
        .py(px(11.0))
        .rounded(px(10.0))
        .bg(theme.quiet)
        .child(div().pt(px(2.0)).child(icon))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .line_height(px(20.0))
                        .font_weight(SEMIBOLD)
                        .child(title.into()),
                )
                .child(small(text, theme)),
        )
}

/// One of several, chosen from a menu.
pub struct Pick {
    name: SharedString,
    options: Vec<SharedString>,
    /// What stands quietly at the end of each option. Nothing at all in most menus.
    words: Vec<SharedString>,
    chosen: Option<usize>,
    /// Shown as long as nothing is chosen.
    empty: SharedString,
    /// The option that Return would take, while the menu is open.
    marked: Option<usize>,
    /// Where the mouse was pressed outside of the menu, which closed it.
    closed_at: Option<Point<Pixels>>,
    /// That was on the button, so the same click must not open it again.
    just_closed: bool,
    focus: FocusHandle,
    scroll: ScrollHandle,
    theme: Theme,
}

/// The person chose this one, and it is not the one from before.
pub struct Picked(pub usize);

impl EventEmitter<Picked> for Pick {}

impl Pick {
    pub fn new(
        name: impl Into<SharedString>,
        options: Vec<SharedString>,
        chosen: Option<usize>,
        theme: &Theme,
        cx: &mut App,
    ) -> Entity<Pick> {
        cx.new(|cx| Pick {
            name: name.into(),
            options,
            words: Vec::new(),
            chosen,
            empty: "Choose".into(),
            marked: None,
            closed_at: None,
            just_closed: false,
            focus: cx.focus_handle().tab_index(0).tab_stop(true),
            scroll: ScrollHandle::new(),
            theme: *theme,
        })
    }

    pub fn chosen(&self) -> Option<usize> {
        self.chosen
    }

    #[cfg(test)]
    pub fn chosen_name(&self) -> Option<SharedString> {
        self.options.get(self.chosen?).cloned()
    }

    #[cfg(test)]
    pub fn words(&self) -> &[SharedString] {
        &self.words
    }

    pub fn set(&mut self, chosen: Option<usize>, cx: &mut Context<Self>) {
        self.chosen = chosen;
        cx.notify();
    }

    pub fn set_options(
        &mut self,
        options: Vec<SharedString>,
        chosen: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        self.options = options;
        self.words.clear();
        self.marked = None;
        self.set(chosen, cx);
    }

    /// For the options that are there now, such as what is missing for each of them.
    pub fn set_words(&mut self, words: Vec<SharedString>, cx: &mut Context<Self>) {
        self.words = words;
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: &Theme, cx: &mut Context<Self>) {
        self.theme = *theme;
        cx.notify();
    }

    pub fn open(&mut self, cx: &mut Context<Self>) {
        self.marked = (!self.options.is_empty()).then(|| self.chosen.unwrap_or(0));
        self.scroll.scroll_to_item(self.marked.unwrap_or(0));
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn take(&mut self, index: usize, cx: &mut Context<Self>) {
        self.close(cx);
        if self.chosen != Some(index) {
            self.chosen = Some(index);
            cx.emit(Picked(index));
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if stroke.modifiers.modified() {
            return;
        }
        let last = self.options.len().saturating_sub(1);
        let marked = match (stroke.key.as_str(), self.marked) {
            ("down" | "up", None) => return self.open(cx),
            ("down", Some(marked)) => (marked + 1).min(last),
            ("up", Some(marked)) => marked.saturating_sub(1),
            ("home", Some(_)) => 0,
            ("end", Some(_)) => last,
            ("enter" | "space", Some(marked)) => {
                window.prevent_default(); // or letting go of the key would open it again
                return self.take(marked, cx);
            }
            ("escape", Some(_)) => {
                cx.stop_propagation(); // or it would also close the window
                return self.close(cx);
            }
            ("tab", Some(_)) => return self.close(cx),
            (letter, Some(marked)) => {
                let begins = |index: &usize| {
                    let option = self.options[*index].to_lowercase();
                    option.starts_with(letter)
                };
                let after = (marked + 1..=last).chain(0..=marked);
                match after.into_iter().find(begins) {
                    Some(next) => next,
                    None => return,
                }
            }
            _ => return,
        };
        self.marked = Some(marked);
        self.scroll.scroll_to_item(marked);
        cx.notify();
    }

    fn option(
        &self,
        index: usize,
        option: &SharedString,
        marked: usize,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme;
        let selector = option.to_string();
        let chosen = self.chosen == Some(index);
        let words = self.words.get(index);
        let label = match words {
            Some(words) if !words.is_empty() => format!("{option}, {words}").into(),
            _ => option.clone(),
        };
        let check = || {
            div()
                .size(icon::SIZE)
                .flex_none()
                .children(chosen.then(|| Icon::Check.draw(icon::SIZE, theme.text)))
        };
        let row = div()
            .id(("option", index))
            .role(Role::ListBoxOption)
            .aria_label(label)
            .aria_selected(chosen)
            .debug_selector(move || selector)
            .h(px(30.0))
            .flex_none()
            .flex()
            .items_center()
            .rounded(px(6.0))
            .whitespace_nowrap()
            .when(index == marked, |row| row.bg(theme.quiet))
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                if this.marked.is_some_and(|marked| marked != index) {
                    this.marked = Some(index);
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.take(index, cx)));
        match words {
            None => row
                .gap(px(8.0))
                .pl(px(8.0))
                .pr(px(14.0))
                .child(check())
                .child(option.clone()),
            // A check mark would look as if it belonged to the words.
            Some(words) => row
                .gap(px(24.0))
                .px(px(9.0))
                .child(div().flex_1().child(option.clone()))
                .child(small(words.clone(), &theme)),
        }
    }

    fn menu(&self, marked: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let options = self.options.iter().enumerate();
        let options: Vec<_> = options
            .map(|(index, option)| self.option(index, option, marked, cx))
            .collect();
        let shadow =
            BoxShadow::new(px(0.0), px(8.0), rgba(0x1f112633).into()).blur_radius(px(24.0));
        div()
            .id("menu")
            .role(Role::ListBox)
            .aria_label(self.name.clone())
            .occlude()
            .min_w(px(if self.words.is_empty() { 150.0 } else { 300.0 }))
            .max_h(px(280.0))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .p(px(5.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(theme.line)
            .bg(theme.surface)
            .shadow(vec![shadow])
            .text_size(px(14.0))
            .line_height(px(20.0))
            .text_color(theme.text)
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.closed_at = Some(event.position);
                this.close(cx);
            }))
            .children(options)
    }
}

impl Render for Pick {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let label = match self.chosen {
            Some(index) => self.options[index].clone(),
            None => self.empty.clone(),
        };
        let selector = self.name.to_string();
        let menu = self.marked.map(|marked| {
            deferred(
                anchored()
                    .anchor(Anchor::TopRight)
                    .offset(point(px(0.0), px(4.0)))
                    .child(self.menu(marked, cx)),
            )
            .with_priority(1)
        });
        let button = pressable(self.name.clone(), self.name.clone())
            .role(Role::ComboBox)
            .aria_value(label.clone())
            .aria_expanded(self.marked.is_some())
            .debug_selector(move || selector)
            .h(px(34.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .pl(px(13.0))
            .pr(px(9.0))
            .rounded(px(6.0))
            .bg(theme.quiet)
            .hover(|style| style.bg(theme.quiet_hover))
            .text_size(px(14.0))
            .line_height(px(20.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.text)
            .whitespace_nowrap();
        reachable(button, &theme)
            .track_focus(&self.focus)
            .flex_none()
            .max_w_full()
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, _| {
                    this.just_closed = this.closed_at.take() == Some(event.position);
                }),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                window.focus(&this.focus.clone(), cx);
                if !std::mem::take(&mut this.just_closed) {
                    this.open(cx);
                }
            }))
            .child(div().min_w_0().truncate().child(label))
            .child(Icon::Down.draw(icon::SIZE, theme.muted))
            .children(menu.map(|menu| div().absolute().right_0().bottom_0().child(menu)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{AnyWindowHandle, TestAppContext, VisualTestContext, WindowHandle};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct Desk {
        window: WindowHandle<Holder>,
        picked: Rc<RefCell<Vec<usize>>>,
    }

    struct Holder(Entity<Pick>);

    impl Render for Holder {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .p(px(20.0))
                .child(div().flex().child(self.0.clone()))
        }
    }

    impl Desk {
        fn new(cx: &mut TestAppContext) -> Desk {
            let window = cx.add_window(|window, cx| {
                let options = ["Light", "Dark", "Like the system"].map(SharedString::from);
                let theme = Theme::new(false, None);
                let pick = Pick::new("Appearance", options.to_vec(), Some(0), &theme, cx);
                window.focus(&pick.read(cx).focus.clone(), cx);
                Holder(pick)
            });
            let picked = Rc::new(RefCell::new(Vec::new()));
            let seen = picked.clone();
            let pick = window.read_with(cx, |holder, _| holder.0.clone()).unwrap();
            cx.update(|cx| {
                cx.subscribe(&pick, move |_, picked: &Picked, _| {
                    seen.borrow_mut().push(picked.0);
                })
                .detach();
            });
            cx.run_until_parked();
            Desk { window, picked }
        }

        fn keys(&self, keys: &str, cx: &mut TestAppContext) {
            cx.simulate_keystrokes(AnyWindowHandle::from(self.window), keys);
        }

        fn marked(&self, cx: &TestAppContext) -> Option<usize> {
            let read = |holder: &Holder, cx: &App| holder.0.read(cx).marked;
            self.window.read_with(cx, read).unwrap()
        }

        fn chosen(&self, cx: &TestAppContext) -> Option<usize> {
            let read = |holder: &Holder, cx: &App| holder.0.read(cx).chosen;
            self.window.read_with(cx, read).unwrap()
        }

        fn click(&self, name: &'static str, cx: &mut TestAppContext) {
            let mut view = VisualTestContext::from_window(self.window.into(), cx);
            let place = view.debug_bounds(name).expect(name).center();
            view.simulate_click(place, gpui::Modifiers::none());
            view.run_until_parked();
        }
    }

    #[gpui::test]
    fn a_menu_can_be_used_with_keys_alone(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.keys("down", cx);
        assert_eq!(desk.marked(cx), Some(0), "opens on what is chosen");
        desk.keys("down down down enter", cx);
        assert_eq!(*desk.picked.borrow(), [2]);
        assert_eq!((desk.marked(cx), desk.chosen(cx)), (None, Some(2)));
    }

    #[gpui::test]
    fn escape_closes_the_menu_and_changes_nothing(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.keys("down down escape", cx);
        assert_eq!((desk.marked(cx), desk.chosen(cx)), (None, Some(0)));
        assert!(desk.picked.borrow().is_empty());
    }

    #[gpui::test]
    fn choosing_the_same_again_is_no_change(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.keys("down enter", cx);
        assert_eq!(desk.marked(cx), None);
        assert!(desk.picked.borrow().is_empty());
    }

    #[gpui::test]
    fn a_letter_goes_to_the_next_option_that_begins_with_it(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.keys("down l", cx);
        assert_eq!(desk.marked(cx), Some(2));
        desk.keys("l", cx);
        assert_eq!(desk.marked(cx), Some(0));
    }

    #[gpui::test]
    fn a_menu_can_be_used_with_the_mouse(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Appearance", cx);
        assert_eq!(desk.marked(cx), Some(0));
        desk.click("Dark", cx);
        assert_eq!(*desk.picked.borrow(), [1]);
        desk.click("Appearance", cx);
        desk.click("Appearance", cx);
        assert_eq!(desk.marked(cx), None, "a second click closes it");
    }

    /// Such as the languages, which do not all fit.
    #[gpui::test]
    fn a_long_menu_follows_the_keys(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let pick = desk.window.read_with(cx, |holder, _| holder.0.clone());
        let names: Vec<SharedString> = (0..40).map(|n| format!("Number {n}").into()).collect();
        pick.unwrap()
            .update(cx, |pick, cx| pick.set_options(names, Some(0), cx));
        let place = |name: &'static str, cx: &mut TestAppContext| {
            VisualTestContext::from_window(desk.window.into(), cx).debug_bounds(name)
        };
        desk.keys("down", cx);
        let first = place("Number 0", cx).unwrap();
        desk.keys("end", cx);
        cx.run_until_parked();
        let last = place("Number 39", cx).unwrap();
        assert!(last.top() - first.top() < px(280.0), "{first:?} {last:?}");
    }

    /// Only a menu that has something to say about its options gets wider. All the others stay as they were.
    #[gpui::test]
    fn quiet_words_stand_at_the_end_of_an_option(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let pick = desk.window.read_with(cx, |holder, _| holder.0.clone());
        let pick = pick.unwrap();
        let wide = |cx: &mut TestAppContext| {
            let mut view = VisualTestContext::from_window(desk.window.into(), cx);
            view.debug_bounds("Light").unwrap().size.width > px(280.0)
        };
        desk.keys("down", cx);
        assert!(!wide(cx));
        let words = ["Add a key", "Your key is here", ""].map(SharedString::from);
        pick.update(cx, |pick, cx| pick.set_words(words.to_vec(), cx));
        cx.run_until_parked();
        assert!(wide(cx));
        assert_eq!(desk.marked(cx), Some(0), "the menu stays open");
        desk.keys("down enter", cx);
        assert_eq!(*desk.picked.borrow(), [1]);
        // They were about the options from before.
        pick.update(cx, |pick, cx| {
            pick.set_options(vec!["Light".into()], None, cx);
        });
        desk.keys("down", cx);
        assert!(!wide(cx));
    }
}
