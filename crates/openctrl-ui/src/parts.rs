//! The small pieces that everything else is made of.

use crate::icon::{self, Icon};
use crate::theme::Theme;
use gpui::{
    App, BoxShadow, ClickEvent, Div, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, RenderOnce, Rgba, Role, SharedString, Stateful, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder, px,
};

pub const SEMIBOLD: FontWeight = FontWeight(590.0);
pub const HEADING: FontWeight = FontWeight(650.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// One per surface.
    Main,
    Quiet,
    Danger,
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Button {
    label: SharedString,
    /// For a screen reader, if several buttons have the same label.
    name: SharedString,
    kind: Kind,
    icon: Option<Icon>,
    shortcut: Option<SharedString>,
    in_window: bool,
    theme: Theme,
    click: Click,
}

impl Button {
    pub fn new(
        label: impl Into<SharedString>,
        kind: Kind,
        theme: &Theme,
        click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Button {
        let label = label.into();
        Button {
            name: label.clone(),
            label,
            kind,
            icon: None,
            shortcut: None,
            in_window: false,
            theme: *theme,
            click: Box::new(click),
        }
    }

    pub fn named(mut self, name: impl Into<SharedString>) -> Button {
        self.name = name.into();
        self
    }

    pub fn icon(mut self, icon: Icon) -> Button {
        self.icon = Some(icon);
        self
    }

    /// Shown on the button. Whoever shows it also has to make it work.
    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Button {
        self.shortcut = Some(keys.into());
        self
    }
}

impl Button {
    /// The one that most people want.
    pub fn main(mut self) -> Button {
        self.kind = Kind::Main;
        self
    }

    /// In a window with several controls, where Tab moves from one to the next. In the bar the field keeps the keyboard.
    pub fn in_window(mut self) -> Button {
        self.in_window = true;
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let main = self.kind == Kind::Main;
        let (ground, hover, color) = match self.kind {
            Kind::Main => (theme.action, theme.action, theme.on_action),
            Kind::Quiet => (theme.quiet, theme.quiet_hover, theme.text),
            Kind::Danger => (theme.quiet, theme.quiet_hover, theme.danger),
        };
        let selector = self.name.to_string();
        pressable(self.name.clone(), self.name)
            .debug_selector(move || selector)
            .when(self.in_window, |button| reachable(button, &theme))
            .h(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .pl(px(13.0))
            .pr(px(if self.shortcut.is_some() { 7.0 } else { 13.0 }))
            .rounded(px(6.0))
            .bg(ground)
            .hover(|style| style.bg(hover))
            .active(|style| style.opacity(0.85))
            .text_size(px(14.0))
            .line_height(px(20.0))
            .font_weight(SEMIBOLD)
            .text_color(color)
            .whitespace_nowrap()
            .on_click(self.click)
            .children(self.icon.map(|icon| icon.draw(icon::SIZE, color)))
            .child(self.label)
            .children(self.shortcut.map(|keys| key_cap(keys, main, &theme)))
    }
}

/// Anything a person can press: an arrow stays an arrow, and a screen reader knows it as a button.
pub fn pressable(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(label)
        .cursor_default()
        // Pressing it does not drag the bar.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
}

/// Reached with Tab, and then it shows that it has the keyboard.
pub fn reachable(control: Stateful<Div>, theme: &Theme) -> Stateful<Div> {
    let ring = |color: Rgba, width: f32| {
        BoxShadow::new(px(0.0), px(0.0), color.into()).spread_radius(px(width))
    };
    let rings = vec![ring(theme.surface, 2.0), ring(theme.text, 4.0)];
    control
        .tab_index(0)
        .focus_visible(|style| style.shadow(rings))
}

pub fn key_cap(keys: SharedString, on_action: bool, theme: &Theme) -> Div {
    let (ground, color) = if on_action {
        (theme.key_on_action, theme.on_action)
    } else {
        (theme.key, theme.muted)
    };
    div()
        .h(px(20.0))
        .min_w(px(20.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .px(px(5.0))
        .rounded(px(4.0))
        .bg(ground)
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(color)
        .child(keys)
}

/// The white ground of the bar and of every card.
pub fn surface(theme: &Theme) -> Div {
    div()
        .w(crate::place::WIDTH)
        .flex_none()
        .flex()
        .flex_col()
        .rounded(px(10.0))
        .border_1()
        .border_color(theme.line)
        .bg(theme.surface)
        .text_color(theme.text)
}
