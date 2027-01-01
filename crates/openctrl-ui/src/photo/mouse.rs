//! What the mouse does on the desk. Drawing, moving and pulling belong to the editor. The window follows the mouse only for what is no
//! mark: moving the whole picture, a part to cut, corners and a line drawn by hand, sliders, and several marks pulled together.

use crate::photo::keys::main_key;
use crate::photo::list::thing_at;
use crate::photo::rows::{AreaWay, Press, Slide};
use crate::photo::view::corners_of;
use crate::photo::work::{Work, is_the_same};
use crate::photo::{PhotoWindow, TITLE, TOOLS};
use gpui::{
    Context, MouseButton, MouseDownEvent, MouseMoveEvent, PinchEvent, Pixels, ScrollDelta,
    ScrollEvent, Window,
};
use openctrl_core::editor::{Across, Area, At, Crop, Form, Order, Point, Ratio, Tool};
use openctrl_picture::{Hit, Kind, MarkId, Sheet};

/// So far beside a line or a grip a press still counts, in points.
const REACH: f32 = 8.0;
/// Less is a click with a hand that is not quite still, in points.
const A_DRAG: f32 = 4.0;
/// How much a turn of the wheel zooms, for each line and for each point.
const BY_LINE: f32 = 1.1;
const BY_POINT: f32 = 1.005;

#[derive(Debug)]
pub enum Mouse {
    Free,
    /// The editor follows it.
    Mark {
        before: Box<Sheet>,
        from: Point,
        /// With Move, and nothing to move was there.
        on_nothing: bool,
        moved: bool,
    },
    /// Moves the picture on the desk.
    Desk {
        last: gpui::Point<Pixels>,
    },
    Slide {
        slide: Slide,
        /// Where its line begins in the window, and how long it is. In points.
        left: f32,
        width: f32,
        value: f32,
    },
    /// Several marks at a corner of the frame around them.
    Together {
        /// The corner on the other side stays.
        holds: Point,
        from: Point,
    },
    /// What stays of the picture, or the strip that goes.
    Part {
        from: Point,
        to: Point,
    },
    Hand(Vec<Point>),
    /// Also between two presses.
    Corners {
        corners: Vec<Point>,
        to: Point,
    },
}

impl PhotoWindow {
    fn on_sheet(&self, at: gpui::Point<Pixels>, window: &Window) -> Point {
        let (x, y) = (f32::from(at.x) - TOOLS, f32::from(at.y) - TITLE);
        self.placed(window).on_sheet(x, y)
    }

    pub fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        window.prevent_default();
        self.end_typing(window, cx);
        self.end_series();
        self.ask_no_more();
        cx.notify();
        if event.button == MouseButton::Middle {
            self.mouse = Mouse::Desk {
                last: event.position,
            };
            return;
        }
        let at = self.on_sheet(event.position, window);
        if let Some(ink) = self.ways.takes_color {
            return self.take_color(ink, at, window, cx);
        }
        let several = self.work.chosen().len() > 1;
        if several && let Some(holds) = self.corner_of_all(at, window) {
            self.mouse = Mouse::Together { holds, from: at };
            return;
        }
        self.mouse = match (self.work.tool(), self.ways.area) {
            (Tool::Crop | Tool::CutOut, _) => Mouse::Part { from: at, to: at },
            (Tool::Area, AreaWay::Freehand) => Mouse::Hand(vec![at]),
            (Tool::Area, AreaWay::Corners) => {
                return self.add_corner(at, event.click_count, window, cx);
            }
            _ => return self.press_on_picture(event, at, window, cx),
        };
    }

    fn press_on_picture(
        &mut self,
        event: &MouseDownEvent,
        at: Point,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let reach = self.placed(window).pixels(REACH);
        let hit = self.work.hit(at, reach);
        if event.click_count == 2
            && let Hit::Mark(mark) = hit
            && self.has_words(mark)
        {
            self.work.press(at, reach, false);
            self.work.release();
            return self.begin_typing("", window, cx);
        }
        let on_nothing = self.work.tool() == Tool::Move && hit == Hit::Nothing;
        if on_nothing && !self.whole_sheet().has(at) {
            self.mouse = Mouse::Desk {
                last: event.position,
            };
            return;
        }
        let more = event.modifiers.shift || main_key(&event.modifiers);
        let before = Box::new(self.work.sheet().clone());
        self.work.press(at, reach, more);
        self.mouse = Mouse::Mark {
            before,
            from: at,
            on_nothing,
            moved: false,
        };
    }

    pub fn has_words(&self, mark: MarkId) -> bool {
        let mut marks = self.work.sheet().marks.iter();
        marks.any(|it| it.id == mark && matches!(it.kind, Kind::Text { .. } | Kind::Bubble { .. }))
    }

    pub fn whole_sheet(&self) -> Area {
        let ground = &self.work.sheet().ground;
        Area {
            x: 0.0,
            y: 0.0,
            width: ground.width() as f32,
            height: ground.height() as f32,
        }
    }

    /// The one that stays, if this is at a corner of the frame around several marks.
    fn corner_of_all(&self, at: Point, window: &Window) -> Option<Point> {
        let placed = self.placed(window);
        let corners = corners_of(&self.around_all(&placed)?, 0.0);
        let reach = placed.pixels(REACH);
        let near =
            |corner: &Point| (corner.x - at.x).abs() <= reach && (corner.y - at.y).abs() <= reach;
        let place = corners.iter().position(near)?;
        Some(corners[(place + 2) % 4])
    }

    pub fn mouse_moved(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let waits = matches!(self.mouse, Mouse::Free | Mouse::Corners { .. });
        if !waits && !event.dragging() && event.pressed_button != Some(MouseButton::Middle) {
            return self.mouse_up(window, cx); // it was let go outside of the window
        }
        let at = self.on_sheet(event.position, window);
        let far = self.placed(window).pixels(A_DRAG);
        let straight = event.modifiers.shift;
        match &mut self.mouse {
            Mouse::Free => return,
            Mouse::Mark { from, moved, .. } => {
                *moved |= (from.x - at.x).hypot(from.y - at.y) > far;
                self.work.drag(at, straight);
            }
            Mouse::Desk { last } => {
                let by = event.position - *last;
                *last = event.position;
                let (placed, room) = (self.placed(window), self.room(window));
                let by = (f32::from(by.x), f32::from(by.y));
                self.view.move_by(by, &placed, &room);
            }
            Mouse::Slide {
                slide, left, width, ..
            } => {
                let value = slide.at(along(event.position.x, *left, *width));
                return self.slide_to(value, window, cx);
            }
            Mouse::Together { holds, from } => {
                let holds = *holds;
                let long = |to: Point| (to.x - holds.x).hypot(to.y - holds.y);
                let factor = long(at) / long(*from).max(1.0);
                let sized = |work: &mut dyn Work| work.try_to_size(holds, factor);
                return self.try_out("Together", sized, window, cx);
            }
            Mouse::Part { to, .. } | Mouse::Corners { to, .. } => *to = at,
            Mouse::Hand(line) => line.push(at),
        }
        cx.notify();
    }

    pub fn mouse_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let far = self.placed(window).pixels(A_DRAG);
        match std::mem::replace(&mut self.mouse, Mouse::Free) {
            Mouse::Free => return,
            corners @ Mouse::Corners { .. } => {
                self.mouse = corners; // they wait for the next press
                return;
            }
            Mouse::Mark {
                before,
                from,
                on_nothing,
                moved,
            } => self.let_go(&before, from, on_nothing && !moved, window, cx),
            Mouse::Part { from, to } => self.cut(from, to, far, window, cx),
            Mouse::Hand(line) if line.len() > 2 => self.give(Order::Corners(line), window, cx),
            Mouse::Slide { slide, value, .. } if slide.at_the_end => {
                self.press((slide.gives)(value), window, cx);
            }
            _ => {}
        }
        self.end_series();
        self.write_on(window, cx);
        cx.notify();
    }

    /// Everything is again as it was before the button went down. Nothing if it is not down.
    pub fn let_go_of_it(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match std::mem::replace(&mut self.mouse, Mouse::Free) {
            Mouse::Free => return false,
            Mouse::Mark { .. } => self.work.cancel(),
            Mouse::Slide { .. } | Mouse::Together { .. } => self.give_up_series(window, cx),
            Mouse::Desk { .. } | Mouse::Part { .. } | Mouse::Hand(_) | Mouse::Corners { .. } => {}
        }
        cx.notify();
        true
    }

    fn let_go(
        &mut self,
        before: &Sheet,
        from: Point,
        clicked_on_nothing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let done = self.work.release();
        if let Some(done) = &done {
            self.ask_if_needed(done, cx);
            self.tell_what_is_not_seen(done);
        }
        let changed = !is_the_same(before, self.work.sheet());
        self.after(before, window, cx);
        if changed {
            return self.type_into_a_new_one(before, window, cx);
        }
        if clicked_on_nothing && self.ways.finds {
            let thing = thing_at(self.work.sheet(), from, 0.0).map(|thing| thing.area);
            if let Some(area) = thing {
                self.give(Order::Area(Form::Box, At::Area(area)), window, cx);
            }
        }
    }

    /// Crop keeps what was marked, Cut out takes it away.
    fn cut(
        &mut self,
        from: Point,
        to: Point,
        far: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let area = self.part(from, to);
        let order = match self.work.tool() {
            Tool::Crop if area.width > far && area.height > far => {
                Order::Crop(Crop::To(At::Area(area)))
            }
            Tool::CutOut if area.width > far && area.height > far => Order::CutOut {
                at: At::Area(area),
                across: self.ways.across,
                edge: self.ways.edge,
                gap: self.ways.gap,
            },
            _ => return, // a click is not a part
        };
        self.give(order, window, cx);
    }

    /// What is marked between these two places, and what of it lies on the picture.
    pub fn part(&self, from: Point, to: Point) -> Area {
        let whole = self.whole_sheet();
        let (from, to) = match (self.work.tool(), self.ways.ratio) {
            (Tool::Crop, Some(ratio)) => (from, in_this_form(from, to, ratio)),
            (Tool::CutOut, _) => match self.ways.across {
                Across::LeftToRight => (
                    Point { x: 0.0, ..from },
                    Point {
                        x: whole.width,
                        ..to
                    },
                ),
                Across::TopToBottom => (
                    Point { y: 0.0, ..from },
                    Point {
                        y: whole.height,
                        ..to
                    },
                ),
            },
            _ => (from, to),
        };
        let part = Area::between(from, to).shared_with(&whole);
        part.unwrap_or(Area {
            x: from.x,
            y: from.y,
            ..Area::default()
        })
    }

    /// A press on the first one, or two quick ones, close the line.
    fn add_corner(
        &mut self,
        at: Point,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let reach = self.placed(window).pixels(REACH);
        let Mouse::Corners { corners, to } = &mut self.mouse else {
            self.mouse = Mouse::Corners {
                corners: vec![at],
                to: at,
            };
            return;
        };
        let closes = corners
            .first()
            .is_some_and(|first| (first.x - at.x).hypot(first.y - at.y) <= reach);
        if clicks < 2 && !closes {
            corners.push(at);
            *to = at;
            return;
        }
        self.close_corners(window, cx);
    }

    /// Whether there were enough of them for a part.
    pub fn close_corners(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match std::mem::replace(&mut self.mouse, Mouse::Free) {
            Mouse::Corners { corners, .. } if corners.len() > 2 => {
                self.give(Order::Corners(corners), window, cx);
                true
            }
            Mouse::Corners { .. } => false,
            other => {
                self.mouse = other;
                false
            }
        }
    }

    pub fn slide_down(
        &mut self,
        slide: Slide,
        (left, width): (f32, f32),
        at: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.end_series();
        let value = slide.at(along(at, left, width));
        self.mouse = Mouse::Slide {
            value: slide.value,
            slide,
            left,
            width,
        };
        self.slide_to(value, window, cx);
    }

    fn slide_to(&mut self, new: f32, window: &mut Window, cx: &mut Context<Self>) {
        let Mouse::Slide { slide, value, .. } = &mut self.mouse else {
            return;
        };
        if *value != new {
            *value = new;
            let (slide, new) = (slide.clone(), new);
            if !slide.at_the_end {
                self.slide_by_steps(&slide, new, window, cx);
            }
        }
        cx.notify();
    }

    /// Also for the arrow keys.
    pub fn slide_by_steps(
        &mut self,
        slide: &Slide,
        value: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (slide.gives)(value) {
            Press::Order(order) => self.steer(slide.label, order, window, cx),
            press => self.press(press, window, cx),
        }
    }

    /// A wheel zooms around the mouse. Two fingers move the picture, and with Command or Control they zoom.
    pub fn scrolled(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) {
        let zooms = main_key(&event.modifiers);
        let factor = match event.delta {
            ScrollDelta::Lines(lines) => BY_LINE.powf(lines.y),
            ScrollDelta::Pixels(by) if zooms => BY_POINT.powf(f32::from(by.y)),
            ScrollDelta::Pixels(by) => {
                let (placed, room) = (self.placed(window), self.room(window));
                let by = (f32::from(by.x), f32::from(by.y));
                self.view.move_by(by, &placed, &room);
                cx.notify();
                return;
            }
        };
        self.zoom_around(event.position, factor, window, cx);
    }

    pub fn pinched(&mut self, event: &PinchEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.zoom_around(event.position, 1.0 + event.delta, window, cx);
    }

    fn zoom_around(
        &mut self,
        at: gpui::Point<Pixels>,
        factor: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (placed, room) = (self.placed(window), self.room(window));
        let at = (f32::from(at.x) - TOOLS, f32::from(at.y) - TITLE);
        self.view.zoom_to(placed.zoom * factor, at, &placed, &room);
        cx.notify();
    }
}

/// From 0 to 1. The middle of the knob stays on the line, so its ends are half a knob away from both sides.
fn along(at: Pixels, left: f32, width: f32) -> f32 {
    use crate::photo::panel::KNOB;
    ((f32::from(at) - left - KNOB / 2.0) / (width - KNOB).max(1.0)).clamp(0.0, 1.0)
}

/// The other corner, so that both sides have this ratio. The longer way of the mouse counts.
fn in_this_form(from: Point, to: Point, Ratio(wide, high): Ratio) -> Point {
    let ratio = wide.max(1) as f32 / high.max(1) as f32;
    let (x, y) = (to.x - from.x, to.y - from.y);
    let width = x.abs().max(y.abs() * ratio);
    Point {
        x: from.x + width.copysign(x),
        y: from.y + (width / ratio).copysign(y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    #[test]
    fn a_form_is_kept_in_every_direction() {
        let from = Point { x: 100.0, y: 100.0 };
        for (x, y) in [(180.0, 110.0), (20.0, 90.0), (110.0, 400.0), (90.0, -50.0)] {
            let to = in_this_form(from, Point { x, y }, Ratio(16, 9));
            let (width, height) = ((to.x - from.x).abs(), (to.y - from.y).abs());
            assert!((width / height - 16.0 / 9.0).abs() < 0.01);
            assert_eq!(to.x > from.x, x > from.x);
            assert_eq!(to.y > from.y, y > from.y);
        }
        let nowhere = in_this_form(from, from, Ratio(0, 0));
        assert!(nowhere.x.is_finite() && nowhere.y.is_finite());
    }

    #[test]
    fn a_slider_reaches_both_ends() {
        assert_eq!(along(px(0.0), 100.0, 113.0), 0.0);
        assert_eq!(along(px(108.0), 100.0, 113.0), 0.0);
        assert_eq!(along(px(205.0), 100.0, 113.0), 1.0);
        assert_eq!(along(px(900.0), 100.0, 113.0), 1.0);
        assert_eq!(along(px(5.0), 0.0, 0.0), 0.0);
    }
}
