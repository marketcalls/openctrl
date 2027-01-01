//! The bar for taking: what is taken, the pointer, how long to wait, what happens then, and the button that does it. Each of them
//! can also be said with the words that stand on it.
//!
//! Videos get a choice of their own at the left of the first row, before the five kinds.

use super::chooser::Chooser;
use crate::controls::{Pick, Picked, switch};
use crate::parts::{Button, Kind as Look, SEMIBOLD, pressable, reachable};
use crate::photo::icon::Sign;
use crate::theme::Theme;
use gpui::{
    Bounds, BoxShadow, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, Render, SharedString, Size, StatefulInteractiveElement,
    Styled, Toggled, Window, div, point, prelude::FluentBuilder, px, rgba, size,
};
use openctrl_core::editor::Tool;
use openctrl_core::preset::Preset;
use openctrl_core::taking::Then;
use openctrl_core::taking::choose::{Kind, Order};
use std::time::Duration;

const SIZE: Size<Pixels> = size(px(880.0), px(140.0));
/// Between it and the lower edge of the display.
const BELOW: Pixels = px(86.0);
/// From its top to the top of the bar that shows what was heard: that one, and the gap between both.
pub const HIGHER: Pixels = px(70.0);
/// On a small display, on both sides.
const BESIDE: Pixels = px(16.0);

/// Others can be said, and then they stand here, too.
const WAITS: [u64; 4] = [0, 3, 5, 10];
const THENS: [(Then, &str); 4] = [
    (Then::Edit, "Then open the editor"),
    (Then::Save, "Then save it"),
    (Then::Copy, "Then copy it"),
    (Then::Words, "Then copy the words"),
];
const NO_PRESET: &str = "No preset";

/// On a display of this size, in points.
pub fn place(display: Size<Pixels>) -> Bounds<Pixels> {
    let width = SIZE.width.min(display.width - BESIDE * 2.0);
    let corner = point((display.width - width) / 2.0, top(display));
    Bounds::new(corner, size(width, SIZE.height))
}

pub fn top(display: Size<Pixels>) -> Pixels {
    (display.height - BELOW - SIZE.height).max(px(0.0))
}

pub struct TakeBar {
    chooser: Entity<Chooser>,
    theme: Theme,
    wait: Entity<Pick>,
    then: Entity<Pick>,
    preset: Entity<Pick>,
    offered: Offered,
}

/// What the three menus offer, and what counts now.
#[derive(Clone, Debug, Default, PartialEq)]
struct Offered {
    waits: Vec<Duration>,
    wait: Duration,
    then: Then,
    presets: Vec<Preset>,
    /// The name of one of them.
    preset: Option<String>,
}

impl Offered {
    fn by(chooser: &Chooser, cx: &gpui::App) -> Offered {
        let choice = &chooser.choice;
        let wait = choice.wait();
        let mut waits: Vec<_> = WAITS.map(Duration::from_secs).to_vec();
        if !waits.contains(&wait) {
            waits.push(wait);
            waits.sort_unstable();
        }
        let kept = chooser.preferences.read(cx).settings().presets.all();
        let presets = kept.iter().filter(|it| !it.way.what.is_video());
        Offered {
            waits,
            wait,
            then: choice.then(),
            presets: presets.cloned().collect(),
            preset: choice.preset().map(str::to_owned),
        }
    }
}

impl TakeBar {
    pub fn new(chooser: Entity<Chooser>, theme: Theme, cx: &mut Context<Self>) -> TakeBar {
        let pick = |name: &'static str, cx: &mut Context<Self>| {
            Pick::new(name, Vec::new(), None, &theme, cx)
        };
        let mut bar = TakeBar {
            wait: pick("How long to wait", cx),
            then: pick("What happens then", cx),
            preset: pick("Presets", cx),
            offered: Offered::default(),
            theme,
            chooser,
        };
        cx.subscribe(&bar.wait, |this, _, picked: &Picked, cx| {
            let wait = this.offered.waits.get(picked.0).copied();
            this.give(wait.map(Order::Wait), cx);
        })
        .detach();
        cx.subscribe(&bar.then, |this, _, picked: &Picked, cx| {
            let then = THENS.get(picked.0).map(|(then, _)| *then);
            this.give(then.map(Order::Then), cx);
        })
        .detach();
        cx.subscribe(&bar.preset, |this, _, picked: &Picked, cx| {
            // The first one is none of them, and then everything stays as it is.
            let place = picked.0.checked_sub(1);
            let preset = place.and_then(|at| this.offered.presets.get(at));
            this.give(preset.cloned().map(Order::Preset), cx);
        })
        .detach();
        let chooser = bar.chooser.clone();
        cx.observe(&chooser, |this, _, cx| this.follow(cx)).detach();
        bar.follow(cx);
        bar
    }

    /// Without an order it only shows again what counts.
    fn give(&mut self, order: Option<Order>, cx: &mut Context<Self>) {
        match order {
            Some(order) => self.chooser.update(cx, |it, cx| it.give(&[order], cx)),
            None => {
                self.offered = Offered::default();
                self.follow(cx);
            }
        }
    }

    /// The menus show what counts now, whoever changed it. A menu that is open closes then, so only if something is new.
    fn follow(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let now = Offered::by(self.chooser.read(cx), cx);
        if now == self.offered {
            return;
        }
        let names = now.waits.iter().map(|it| in_words(*it)).collect();
        let chosen = now.waits.iter().position(|it| *it == now.wait);
        self.wait
            .update(cx, |pick, cx| pick.set_options(names, chosen, cx));
        let names = THENS.map(|(_, name)| name.into()).to_vec();
        let chosen = THENS.iter().position(|(then, _)| *then == now.then);
        self.then
            .update(cx, |pick, cx| pick.set_options(names, chosen, cx));
        let names = now.presets.iter().map(|it| it.name.as_str());
        let chosen = names
            .clone()
            .position(|it| Some(it) == now.preset.as_deref());
        let names = names.map(|name| format!("My {name}").into());
        let names = std::iter::once(NO_PRESET.into()).chain(names).collect();
        let chosen = chosen.map_or(0, |place| place + 1);
        self.preset
            .update(cx, |pick, cx| pick.set_options(names, Some(chosen), cx));
        self.offered = now;
    }

    fn kind_button(&self, kind: Kind, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let is_chosen = self.chooser.read(cx).choice.kind() == kind;
        let (weight, toggled) = match is_chosen {
            true => (SEMIBOLD, Toggled::True),
            false => (FontWeight::MEDIUM, Toggled::False),
        };
        let name = kind.name();
        reachable(pressable(name, name), &theme)
            .debug_selector(move || name.into())
            .aria_toggled(toggled)
            .w(px(92.0))
            .h(px(54.0))
            .flex_none()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .rounded(px(6.0))
            .when(is_chosen, |button| button.bg(theme.chosen))
            .when(!is_chosen, |button| {
                button.hover(|button| button.bg(theme.quiet_hover))
            })
            .text_size(px(12.0))
            .line_height(px(16.0))
            .font_weight(weight)
            .whitespace_nowrap()
            .child(sign(kind).draw(px(20.0), theme.text))
            .child(name)
            .on_click(cx.listener(move |this, _, _, cx| {
                this.give(Some(Order::Kind(kind)), cx);
            }))
    }

    fn pointer_switch(&self, cx: &mut Context<Self>) -> Div {
        let is_on = self.chooser.read(cx).choice.pointer();
        let press = cx.listener(|this, _, _, cx| this.give(Some(Order::Pointer(None)), cx));
        div()
            .flex()
            .items_center()
            .gap(px(9.0))
            .text_size(px(14.0))
            .line_height(px(20.0))
            .child(switch("Pointer", is_on, &self.theme, press))
            .child("Pointer")
    }
}

impl Render for TakeBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let take = cx.listener(|this, _, _, cx| this.give(Some(Order::Take), cx));
        let kinds: Vec<_> = Kind::ALL
            .iter()
            .map(|kind| self.kind_button(*kind, cx))
            .collect();
        let first = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .children(kinds)
            .child(div().flex_1())
            .child(Button::new("Take it", Look::Main, &theme, take).in_window());
        let has_presets = !self.offered.presets.is_empty();
        let second = div()
            .flex()
            .items_center()
            .gap(px(22.0))
            .child(self.pointer_switch(cx))
            .child(div().flex_1())
            .child(self.wait.clone())
            .child(self.then.clone())
            .children(has_presets.then(|| self.preset.clone()));
        div()
            .id("bar for taking")
            .debug_selector(|| "bar for taking".into())
            .size_full()
            // A press beside a button is none on the screen below.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .flex()
            .flex_col()
            .gap(px(12.0))
            .px(px(14.0))
            .pt(px(12.0))
            .pb(px(13.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(theme.line)
            .bg(theme.surface)
            .shadow(shadows(theme.is_dark()))
            .text_color(theme.text)
            .child(first)
            .child(div().h(px(1.0)).flex_none().bg(theme.line))
            .child(second)
    }
}

/// The words by which it can be said.
fn in_words(wait: Duration) -> SharedString {
    match wait.as_secs() {
        0 => "No wait".into(),
        1 => "In 1 second".into(),
        60 => "In 1 minute".into(),
        seconds if seconds % 60 == 0 => format!("In {} minutes", seconds / 60).into(),
        seconds => format!("In {seconds} seconds").into(),
    }
}

fn sign(kind: Kind) -> Sign {
    match kind {
        Kind::Area => Sign::Tool(Tool::Area),
        Kind::Window => Sign::Window,
        Kind::Screen => Sign::Resize,
        Kind::LongPage => Sign::LongPage,
        Kind::Words => Sign::Tool(Tool::Text),
    }
}

fn shadows(is_dark: bool) -> Vec<BoxShadow> {
    let shadow = |down: f32, blur: f32, color: u32| {
        BoxShadow::new(px(0.0), px(down), rgba(color).into()).blur_radius(px(blur))
    };
    match is_dark {
        true => vec![shadow(12.0, 32.0, 0x00000080)],
        false => vec![shadow(1.0, 2.0, 0x1f11261a), shadow(12.0, 32.0, 0x1f112624)],
    }
}
