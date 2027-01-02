//! The window over one display. It is dark but for the area, and hears the mouse and the keys.

use super::bar::{self, TakeBar};
use super::chooser::Chooser;
use super::{Opening, gives_keyboard};
use crate::note::hidden_window;
use crate::parts::SEMIBOLD;
use crate::place::Display;
use crate::theme::Theme;
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, CursorStyle, Div, Entity, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Pixels, Point, Render, Size, Styled, Subscription, Window, canvas,
    div, point, px, rgb, rgba, size,
};
use openctrl_core::taking::choose::{Change, Grip, Much, Order, Under};

/// Over everything that is not in the picture. The same in light and in dark, because it lies over other apps.
const DARK: u32 = 0x1f112680;
/// Behind the size of the area.
const DARK_LABEL: u32 = 0x1f1126;
const WHITE: u32 = 0xffffff;
/// On macOS a click goes through where a window has no color at all. Nobody sees this one.
const ALMOST_NOTHING: u32 = 0x00000001;

const LINE: Pixels = px(2.0);
/// Of a grip, with its line.
const GRIP: Pixels = px(12.0);
const LABEL: Size<Pixels> = size(px(110.0), px(26.0));
/// Between the area and its size.
const ABOVE: Pixels = px(14.0);
/// Between a window and its number.
const INSIDE: Pixels = px(8.0);
/// How far the arrow keys go with Shift.
const TEN: f32 = 10.0;

pub struct AreaWindow {
    chooser: Entity<Chooser>,
    /// Its display, in the list of the chooser.
    pub(super) screen: usize,
    /// Only on one of the displays.
    bar: Option<Entity<TakeBar>>,
    /// Where the mouse is, if it is on this display.
    mouse: Option<Point<Pixels>>,
    focus: FocusHandle,
    theme: Theme,
    _watches: Subscription,
}

impl AreaWindow {
    /// Nobody sees it yet.
    pub fn open(chooser: Entity<Chooser>, screen: usize, cx: &mut App) -> Opening {
        cx.open_window(hidden_window(), move |window, cx| {
            cx.new(|cx| AreaWindow::new(chooser, screen, window, cx))
        })
    }

    pub(super) fn new(
        chooser: Entity<Chooser>,
        screen: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AreaWindow {
        let theme = chooser.read(cx).preferences.read(cx).theme(window);
        let has_bar = chooser.read(cx).with_bar() == screen;
        let for_bar = chooser.clone();
        let bar = has_bar.then(|| cx.new(|cx| TakeBar::new(for_bar, theme, cx)));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        AreaWindow {
            _watches: cx.observe(&chooser, |_, _, cx| cx.notify()),
            chooser,
            screen,
            bar,
            mouse: None,
            focus,
            theme,
        }
    }

    fn display(&self, cx: &App) -> Display {
        self.chooser.read(cx).displays()[self.screen]
    }

    /// In points.
    pub(super) fn size(&self, cx: &App) -> Size<Pixels> {
        let display = self.display(cx);
        display.all.size.map(|side| side / display.scale)
    }

    fn give(&self, order: Order, cx: &mut Context<Self>) {
        self.chooser
            .update(cx, |chooser, cx| chooser.give(&[order], cx));
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        window.prevent_default();
        if event.button == MouseButton::Right {
            return self.give(Order::Leave, cx);
        }
        if !window.is_window_active() {
            // They typed in the bar before, or use another display now.
            let this = window.window_handle();
            cx.spawn(async move |_, cx| gives_keyboard(this, cx))
                .detach();
        }
        let (screen, clicks) = (self.screen, event.click_count);
        self.chooser.update(cx, |chooser, cx| {
            let at = chooser.in_units(screen, event.position);
            chooser.press(at, clicks, cx);
        });
    }

    /// Also on another display, as long as the button that went down here stays down.
    fn mouse_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let all = Bounds::new(Point::default(), self.size(cx));
        let is_on_bar = self.bar.is_some() && bar::place(all.size).contains(&event.position);
        let mouse = (all.contains(&event.position) && !is_on_bar).then_some(event.position);
        if mouse == self.mouse && !self.chooser.read(cx).choice.is_pulled() {
            return;
        }
        self.mouse = mouse;
        let (screen, freely) = (self.screen, event.modifiers.secondary(cx));
        self.chooser.update(cx, |chooser, cx| {
            let at = chooser.in_units(screen, event.position);
            chooser.drag(at, freely, cx);
        });
        cx.notify();
    }

    fn mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let screen = self.screen;
        self.chooser.update(cx, |chooser, cx| {
            let at = chooser.in_units(screen, event.position);
            chooser.release(at, cx);
        });
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if stroke.key == "escape" {
            cx.stop_propagation();
            return self.give(Order::Leave, cx);
        }
        if stroke.key == "tab" {
            cx.stop_propagation();
            return match stroke.modifiers.shift {
                true => window.focus_prev(cx),
                false => window.focus_next(cx),
            };
        }
        // Otherwise the key is for a button or a menu.
        if !self.focus.is_focused(window) {
            return;
        }
        let much = Much::Units(if stroke.modifiers.shift { TEN } else { 1.0 });
        let moved = |right, down| Order::Change(Change::moved(right, down, much));
        let order = match stroke.key.as_str() {
            "enter" if !event.is_held => Order::Take,
            "z" if stroke.modifiers.secondary(cx) => Order::Back,
            "left" => moved(-1.0, 0.0),
            "right" => moved(1.0, 0.0),
            "up" => moved(0.0, -1.0),
            "down" => moved(0.0, 1.0),
            _ => return,
        };
        cx.stop_propagation();
        self.give(order, cx);
    }

    /// What a press would be about, unless one goes on.
    fn under(&self, cx: &App) -> Under {
        let chooser = self.chooser.read(cx);
        let at = self.mouse.filter(|_| !chooser.choice.is_pulled());
        at.map_or(Under::Nothing, |at| {
            chooser.choice.under(chooser.in_units(self.screen, at))
        })
    }

    /// Everything that is drawn on the display, besides the bar.
    fn drawing(&self, all: Size<Pixels>, cx: &App) -> Vec<AnyElement> {
        let chooser = self.chooser.read(cx);
        let choice = &chooser.choice;
        let here = |place| chooser.in_window(self.screen, place);
        let whole = Bounds::new(Point::default(), all);
        let frames = choice.frames().into_iter().map(here);
        let frame = frames.into_iter().find(|it| it.intersects(&whole));
        // The window that a click would choose is bright, too, before anything is chosen.
        let has_picture = !choice.is_only_sound();
        let below = match self.under(cx) {
            Under::Window(place) if has_picture && choice.area().is_none() => Some(here(place)),
            _ => None,
        };
        let bright = frame.or(below);
        let pink = self.theme.pointer;
        // Without a picture nothing is missing on the screen.
        let dark = has_picture.then(|| around(bright, all));
        let dark = dark.into_iter().flatten().map(|it| {
            let piece = at(it).bg(rgba(DARK)).debug_selector(|| "dark".into());
            piece.into_any_element()
        });
        let mut drawn: Vec<AnyElement> = dark.collect();
        if let Some(bright) = bright {
            let line = at(bright.dilate(LINE / 2.0))
                .border(LINE)
                .border_color(pink)
                .debug_selector(|| "area".into());
            drawn.push(line.into_any_element());
        }
        if let Some(area) = choice.with_grips().map(here) {
            let grips = grips(area).map(|corner| {
                at(Bounds::new(corner, size(GRIP, GRIP)))
                    .border(LINE)
                    .border_color(pink)
                    .bg(rgb(WHITE))
            });
            drawn.extend(grips.map(IntoElement::into_any_element));
        }
        if let (Some(area), Some((width, height))) = (frame, choice.pixels()) {
            drawn.push(size_label(area, all, format!("{width} x {height}")).into_any_element());
        }
        let numbers = choice.numbers().into_iter().filter_map(|it| {
            let corner = openctrl_core::screen::Place {
                x: it.at.0,
                y: it.at.1,
                ..Default::default()
            };
            let corner = here(corner).origin;
            let is_here = whole.contains(&corner);
            is_here.then(|| number(it.number, corner, &self.theme).into_any_element())
        });
        drawn.extend(numbers);
        drawn
    }
}

impl Render for AreaWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let all = self.size(cx);
        let this = cx.entity();
        // The element hears the mouse only above itself, and it can be pulled over to another display.
        let follows = canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                let moves = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase.bubble() {
                        moves.update(cx, |this, cx| this.mouse_moved(event, cx));
                    }
                });
                let ends = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase.bubble() && event.button == MouseButton::Left {
                        ends.update(cx, |this, cx| this.mouse_up(event, cx));
                    }
                });
            },
        );
        let bar = self.bar.clone().map(|it| at(bar::place(all)).child(it));
        div()
            .id("screen")
            .debug_selector(|| "screen".into())
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .overflow_hidden()
            .font_family(".SystemUIFont")
            .bg(rgba(ALMOST_NOTHING))
            .cursor(cursor(self.under(cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::mouse_down))
            .on_key_down(cx.listener(Self::key))
            .child(follows.absolute().size_full())
            .children(self.drawing(all, cx))
            .children(bar)
    }
}

fn at(place: Bounds<Pixels>) -> Div {
    let at = div().absolute().left(place.left()).top(place.top());
    at.w(place.size.width).h(place.size.height)
}

/// The pieces above, below and beside what stays bright.
fn around(bright: Option<Bounds<Pixels>>, all: Size<Pixels>) -> Vec<Bounds<Pixels>> {
    let whole = Bounds::new(Point::default(), all);
    let Some(hole) = bright.map(|it| it.intersect(&whole)) else {
        return vec![whole];
    };
    let (right, bottom) = (all.width, all.height);
    let pieces = [
        (point(px(0.0), px(0.0)), point(right, hole.top())),
        (point(px(0.0), hole.bottom()), point(right, bottom)),
        (point(px(0.0), hole.top()), hole.bottom_left()),
        (hole.top_right(), point(right, hole.bottom())),
    ];
    let pieces = pieces.map(|(from, to)| Bounds::from_corners(from, to));
    pieces.into_iter().filter(|it| !it.is_empty()).collect()
}

/// The top left corner of each of them.
fn grips(area: Bounds<Pixels>) -> impl Iterator<Item = Point<Pixels>> {
    let half = |from: Pixels, side: Pixels| [from, from + side / 2.0, from + side];
    let across = half(area.left(), area.size.width);
    let down = half(area.top(), area.size.height);
    let all = (0..3).flat_map(move |x| (0..3).map(move |y| (x, y)));
    all.filter(|it| *it != (1, 1))
        .map(move |(x, y)| point(across[x] - GRIP / 2.0, down[y] - GRIP / 2.0))
}

/// Above the area, or in it if there is no room.
fn size_label(area: Bounds<Pixels>, all: Size<Pixels>, text: String) -> Div {
    let above = area.top() - ABOVE - LABEL.height;
    let (left, top) = match above >= px(0.0) {
        true => (area.left(), above),
        false => (area.left() + ABOVE, area.top().max(px(0.0)) + ABOVE),
    };
    let left = left.min(all.width - LABEL.width).max(px(0.0));
    div()
        .absolute()
        .left(left)
        .top(top)
        .debug_selector(|| "size".into())
        .h(LABEL.height)
        .flex()
        .items_center()
        .px(px(9.0))
        .rounded(px(5.0))
        .bg(rgb(DARK_LABEL))
        .text_size(px(13.0))
        .line_height(px(18.0))
        .font_weight(SEMIBOLD)
        .text_color(rgb(WHITE))
        .whitespace_nowrap()
        .child(text)
}

/// As large as the size of an area, because people read it from afar.
fn number(number: usize, corner: Point<Pixels>, theme: &Theme) -> Div {
    div()
        .absolute()
        .left(corner.x + INSIDE)
        .top(corner.y + INSIDE)
        .debug_selector(move || format!("number {number}"))
        .h(LABEL.height)
        .min_w(LABEL.height)
        .flex()
        .items_center()
        .justify_center()
        .px(px(7.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(theme.pointer)
        .bg(theme.surface)
        .text_size(px(13.0))
        .line_height(px(18.0))
        .font_weight(SEMIBOLD)
        .text_color(theme.text)
        .child(number.to_string())
}

fn cursor(under: Under) -> CursorStyle {
    let Under::Grip(Grip {
        left,
        top,
        right,
        bottom,
    }) = under
    else {
        return match under {
            Under::Area => CursorStyle::OpenHand,
            _ => CursorStyle::Crosshair,
        };
    };
    match (left || right, top || bottom) {
        (true, true) if left == top => CursorStyle::ResizeUpLeftDownRight,
        (true, true) => CursorStyle::ResizeUpRightDownLeft,
        (true, false) => CursorStyle::ResizeLeftRight,
        _ => CursorStyle::ResizeUpDown,
    }
}
