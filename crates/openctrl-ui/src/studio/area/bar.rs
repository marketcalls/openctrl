//! The bar for taking: whether it is a picture or a video, what is in it, and the button that does it. Below, a picture has the pointer,
//! how long to wait and what happens then, and a video has what is recorded with it. Each of them can also be said with the words that
//! stand on it.

use super::chooser::Chooser;
use crate::controls::{Pick, Picked, switch};
use crate::editors::{Sign, choice, choices};
use crate::parts::{Button, Kind as Look, SEMIBOLD, pressable, reachable};
use crate::theme::Theme;
use gpui::{
    Bounds, BoxShadow, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, Render, SharedString, Size, StatefulInteractiveElement,
    Styled, Toggled, Window, div, point, prelude::FluentBuilder, px, rgba, size,
};
use openctrl_core::editor::Tool;
use openctrl_core::film::Source;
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
/// In the order in which they stand there. Only sound has the first two.
const SOURCES: [(Source, &str); 4] = [
    (Source::Voice, "My voice"),
    (Source::Computer, "Sound of the computer"),
    (Source::Camera, "Camera"),
    (Source::Pointer, "Pointer"),
];
/// "Picture" and "Video" beside each other, with the gap to the kinds.
const BOTH: Pixels = px(176.0);
/// On a display that is narrower than the bar.
const LEAST_OF_BOTH: Pixels = px(126.0);
/// Of a kind. "Whole screen" has just enough room.
const LEAST: Pixels = px(74.0);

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

/// What the three menus offer, and what counts now. A video only has the last one.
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
        let presets = kept
            .iter()
            .filter(|it| it.way.what.is_video() == choice.is_video());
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
            .min_w(LEAST)
            .flex_shrink(1.0)
            .h(px(54.0))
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

    fn picture_or_video(&self, cx: &mut Context<Self>) -> Div {
        let is_video = self.chooser.read(cx).choice.is_video();
        let cells = [("Picture", false), ("Video", true)].map(|(name, video)| {
            let press = cx.listener(move |this, _, _, cx| {
                this.give(Some(Order::Video(video)), cx);
            });
            choice("", name, is_video == video, &self.theme).on_click(press)
        });
        div()
            .w(BOTH)
            .min_w(LEAST_OF_BOTH)
            .flex_shrink(1.0)
            .pr(px(10.0))
            .child(choices("", cells.into(), &self.theme))
    }

    /// Why it cannot be on, if that is so, is for a screen reader. The bar above says it to whoever presses it.
    fn switch(
        &self,
        name: &'static str,
        is_on: bool,
        refusal: Option<SharedString>,
        order: Order,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        let press = cx.listener(move |this, _, _, cx| this.give(Some(order.clone()), cx));
        let is_refused = refusal.is_some();
        let switch = switch(name, is_on, &theme, press)
            .when_some(refusal, |switch, why| switch.aria_description(why))
            .when(is_refused, |switch| switch.opacity(0.5));
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(9.0))
            .text_size(px(14.0))
            .line_height(px(20.0))
            .when(is_refused, |row| row.text_color(theme.muted))
            .child(switch)
            .child(div().min_w_0().truncate().child(name))
    }

    /// What is recorded with a video. Another order than the one that counts now, so a press is never lost on what is not there.
    fn sources(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let chooser = self.chooser.read(cx);
        let sources = match chooser.choice.is_only_sound() {
            true => &SOURCES[..2],
            false => &SOURCES,
        };
        let now = sources.iter().map(|(source, name)| {
            let refusal = chooser.devices.refusal(*source).map(SharedString::new);
            (*source, *name, chooser.records_with(*source), refusal)
        });
        let now: Vec<_> = now.collect();
        let all = now.into_iter().map(|(source, name, is_on, refusal)| {
            let order = Order::With(source, Some(!is_on));
            let switch = self.switch(name, is_on, refusal, order, cx);
            // On a narrow display the longest name makes room, and the first word of it is enough.
            let gives_way = source == Source::Computer;
            switch.when(gives_way, |it| it.flex_shrink(1.0).min_w(px(96.0)))
        });
        all.collect()
    }

    fn first_row(&self, cx: &mut Context<Self>) -> Div {
        let choice = &self.chooser.read(cx).choice;
        let does = match choice.is_video() {
            true => "Start",
            false => "Take it",
        };
        let kinds = choice.kinds();
        let take = cx.listener(|this, _, _, cx| this.give(Some(Order::Take), cx));
        let kinds: Vec<_> = kinds
            .iter()
            .map(|kind| self.kind_button(*kind, cx))
            .collect();
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(self.picture_or_video(cx))
            .children(kinds)
            .child(div().flex_1())
            .child(Button::new(does, Look::Main, &self.theme, take).in_window())
    }

    fn second_row(&self, cx: &mut Context<Self>) -> Div {
        let choice = &self.chooser.read(cx).choice;
        let (is_video, pointer) = (choice.is_video(), choice.pointer());
        let switches = match is_video {
            true => self.sources(cx),
            false => vec![self.switch("Pointer", pointer, None, Order::Pointer(None), cx)],
        };
        let menus = (!is_video).then(|| [self.wait.clone(), self.then.clone()]);
        let menus = menus.into_iter().flatten();
        let has_presets = !self.offered.presets.is_empty();
        let presets = has_presets.then(|| {
            // The person chose the name, and it can be long.
            let menu = div().min_w(px(96.0)).flex_shrink(3.0);
            menu.child(self.preset.clone())
        });
        div()
            .flex()
            .items_center()
            .gap(px(22.0))
            .children(switches)
            .child(div().flex_1())
            .children(menus.map(|menu| div().flex_none().child(menu)))
            .children(presets)
    }
}

impl Render for TakeBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let (first, second) = (self.first_row(cx), self.second_row(cx));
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
        Kind::OnlySound => Sign::Sound,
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
