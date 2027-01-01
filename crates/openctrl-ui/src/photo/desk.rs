//! The picture in the middle, and on it what is no part of it: the grid, the chosen part, frames with their grips, numbers, and the
//! small buttons at the bottom.

use crate::parts::{SEMIBOLD, pressable, reachable};
use crate::photo::PhotoWindow;
use crate::photo::icon::Sign;
use crate::photo::mouse::Mouse;
use crate::photo::view::{Placed, corners_of};
use crate::theme::Theme;
use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, Corners, CursorStyle, Entity, InteractiveElement,
    IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement, PathBuilder, Pixels,
    RenderImage, Rgba, StatefulInteractiveElement, Styled, Toggled, Window, canvas, div, fill,
    point, px, rgb, rgba, size,
};
use openctrl_core::editor::{Amount, Area, Order, Point, Tool};
use openctrl_picture::{Frame, Grip};
use std::sync::Arc;

/// Between several marks and the frame around them, in points.
const AROUND: f32 = 8.0;
/// Between two lines of the grid, in points.
const CLOSEST: f32 = 4.0;
const GRIP: f32 = 8.0;
const WHITE: u32 = 0xffffff;

/// Everything to paint, in points from the corner of the desk.
struct Painting {
    /// What is drawn of the picture, from the back to the front.
    drawn: Vec<Drawn>,
    /// Where the whole picture lies, and whether it lies there like a page.
    at: Area,
    is_a_page: bool,
    /// The lines of the grid, and those that something snaps to at the moment.
    grid: Vec<[Place; 2]>,
    guides: Vec<[Place; 2]>,
    /// Closed lines around the chosen part, and the frame that chooses several marks.
    part: Vec<Vec<Place>>,
    /// An open line that follows the mouse.
    line: Vec<Place>,
    /// Where the eraser was, and how wide it is.
    erased: Option<(Vec<Place>, f32)>,
    /// The corners of what is marked to be cut, and whether it stays.
    cut: Option<([Place; 4], bool)>,
    frames: Vec<Outline>,
    theme: Theme,
}

struct Drawn {
    picture: Arc<RenderImage>,
    at: Area,
    /// The size of the picture is exactly that of the drawing, so no pixel is between two of the display.
    exact: bool,
}

/// In points from the corner of the desk.
type Place = (f32, f32);

/// A frame with its grips.
struct Outline {
    /// Nothing for an arrow or a line, which has only grips.
    corners: Option<[Place; 4]>,
    /// Whether each is round.
    grips: Vec<(Place, bool)>,
}

impl PhotoWindow {
    pub fn desk(
        &self,
        placed: &Placed,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let painting = self.painting(placed, cx);
        let editor = cx.entity();
        let paint = canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                painting.paint(bounds, window);
                follow_the_mouse(&editor, window, cx);
            },
        );
        let cursor = match self.work.tool() {
            _ if self.ways.takes_color.is_some() => CursorStyle::Crosshair,
            Tool::Move | Tool::MyStyles => CursorStyle::Arrow,
            _ => CursorStyle::Crosshair,
        };
        div()
            .id("desk")
            .debug_selector(|| "desk".into())
            .relative()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .bg(self.theme.desk)
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Middle, cx.listener(Self::mouse_down))
            .on_scroll(cx.listener(Self::scrolled))
            .on_pinch(cx.listener(Self::pinched))
            .child(paint.absolute().size_full())
            .children(self.numbers(placed, cx))
            .children(self.lining(placed, cx))
            .children(self.word_field(placed, window, cx))
            .child(self.ways_to_see(cx))
            .child(self.zoom_buttons(placed, cx))
    }

    fn painting(&self, placed: &Placed, cx: &App) -> Painting {
        let screen = self.screen.read(cx);
        let drawn = screen.layers().map(|shown| Drawn {
            picture: shown.picture.clone(),
            at: shown
                .part
                .map_or_else(|| placed.picture(), |part| placed.part(&part)),
            exact: shown.zoom() == placed.zoom,
        });
        let on_desk = |at: &Point| placed.on_desk(*at);
        let line = |line: &[Point]| -> Vec<Place> { line.iter().map(on_desk).collect() };
        let chosen = self.work.chosen_part();
        let erases = self.work.tool() == Tool::Eraser && matches!(self.mouse, Mouse::Mark { .. });
        let band = self.work.band();
        let band = band.map(|band| placed.corners_on_desk(&band, 0.0).into());
        let (follows, cut) = match &self.mouse {
            Mouse::Hand(points) => (line(points), None),
            Mouse::Corners { corners, to } => {
                let points = corners.iter().chain([to]).map(on_desk).collect();
                (points, None)
            }
            Mouse::Part { from, to } => {
                let part = placed.corners_on_desk(&self.part(*from, *to), 0.0);
                (Vec::new(), Some((part, self.work.tool() == Tool::Crop)))
            }
            _ => (Vec::new(), None),
        };
        let (erased, part) = match chosen.first().filter(|_| erases) {
            Some(points) => {
                let width = self.work.style().width * self.work.sheet().scale;
                (Some((line(points), placed.points(width))), Vec::new())
            }
            None => (None, chosen.iter().map(|points| line(points)).collect()),
        };
        let guides = self.work.guides();
        Painting {
            drawn: drawn.collect(),
            at: placed.picture(),
            is_a_page: screen.shown().is_some_and(|shown| shown.is_a_page),
            grid: self.grid(placed),
            guides: guides
                .iter()
                .map(|(from, to)| [on_desk(from), on_desk(to)])
                .collect(),
            part: band.into_iter().chain(part).collect(),
            line: follows,
            erased,
            cut,
            frames: self.outlines(placed),
            theme: self.theme,
        }
    }

    /// The same lines that marks snap to.
    fn grid(&self, placed: &Placed) -> Vec<[Place; 2]> {
        let Some(gap) = self.work.grid().filter(|_| self.ways.grid) else {
            return Vec::new();
        };
        if placed.points(gap) < CLOSEST {
            return Vec::new(); // closer lines would only make the picture gray
        }
        let Area { width, height, .. } = self.whole_sheet();
        let on_desk = |x, y| placed.on_desk(Point { x, y });
        let lines = |long: f32| {
            let count = (long / gap) as usize;
            (1..=count).map(move |line| line as f32 * gap)
        };
        let down = lines(width).map(|x| [on_desk(x, 0.0), on_desk(x, height)]);
        let across = lines(height).map(|y| [on_desk(0.0, y), on_desk(width, y)]);
        down.chain(across).collect()
    }

    fn outlines(&self, placed: &Placed) -> Vec<Outline> {
        let frames = self.work.frames();
        if frames.len() > 1 {
            let all = self.around_all(placed).unwrap_or_default();
            let corners = placed.corners_on_desk(&all, 0.0);
            return vec![Outline {
                corners: Some(corners),
                grips: corners.map(|corner| (corner, false)).into(),
            }];
        }
        let outline = |frame: &Frame| {
            let is_line = frame
                .grips
                .iter()
                .any(|(grip, _)| matches!(grip, Grip::Start | Grip::End));
            let grips = frame.grips.iter().map(|(grip, at)| {
                let round = is_line || matches!(grip, Grip::Rotate | Grip::Aim | Grip::Bend);
                (placed.on_desk(*at), round)
            });
            Outline {
                corners: (!is_line).then(|| placed.corners_on_desk(&frame.area, frame.turned)),
                grips: grips.collect(),
            }
        };
        frames.iter().map(outline).collect()
    }

    /// Around everything that is chosen, with a little room. In pixels of the sheet.
    pub fn around_all(&self, placed: &Placed) -> Option<Area> {
        let frames = self.work.frames().into_iter();
        let corners = frames.flat_map(|frame| corners_of(&frame.area, frame.turned));
        let all = corners
            .map(|corner| Area::between(corner, corner))
            .reduce(|all, one| all.with(&one));
        Some(all?.grown(placed.pixels(AROUND)))
    }

    /// Those of a question that openctrl waits for.
    fn numbers(&self, placed: &Placed, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(asked) = &self.asked else {
            return Vec::new();
        };
        let places = asked.places.iter().enumerate();
        places
            .map(|(place, area)| {
                let number = place + 1;
                let middle = placed.on_desk(area.center());
                let name = format!("Number {number}");
                let selector = name.clone();
                badge(number, middle, &self.theme, pressable(name.clone(), name))
                    .debug_selector(move || selector)
                    .occlude()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let done = this.answer(number, window, cx);
                        this.tell_why_not(&done);
                    }))
                    .into_any_element()
            })
            .collect()
    }

    /// The grid, snapping and what is about the whole picture.
    fn ways_to_see(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let button = |sign: Sign, name: &'static str, on: bool| {
            let toggled = if on { Toggled::True } else { Toggled::False };
            reachable(pressable(name, name), &theme)
                .debug_selector(move || name.into())
                .aria_toggled(toggled)
                .rounded(px(4.0))
                .hover(|button| button.opacity(0.7))
                .child(sign.draw(px(17.0), theme.text))
        };
        let (grid, snap, whole) = (self.ways.grid, self.ways.snap, self.ways.whole);
        chip(&theme)
            .left(px(14.0))
            .pl(px(11.0))
            .pr(px(12.0))
            .gap(px(14.0))
            .child(button(Sign::Grid, "Show the grid", grid).on_click(
                cx.listener(move |this, _, window, cx| this.give(Order::Grid(!grid), window, cx)),
            ))
            .child(button(Sign::Snap, "Snap", snap).on_click(
                cx.listener(move |this, _, window, cx| this.give(Order::Snap(!snap), window, cx)),
            ))
            .child(
                button(Sign::Canvas, "The whole picture", whole).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.ways.whole = !whole;
                        this.ways.my_styles = false;
                        cx.notify();
                    },
                )),
            )
    }

    fn zoom_buttons(&self, placed: &Placed, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let button = |name: &'static str| {
            reachable(pressable(name, name), &theme)
                .debug_selector(move || name.into())
                .rounded(px(4.0))
                .hover(|button| button.opacity(0.7))
        };
        let zoom = |amount: Option<Amount>| {
            cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, window, cx| {
                this.give(Order::Zoom(amount), window, cx);
            })
        };
        let percent = (placed.zoom * 100.0).round();
        chip(&theme)
            .right(px(14.0))
            .px(px(13.0))
            .gap(px(12.0))
            .child(
                button("Zoom out")
                    .child(Sign::Less.draw(px(12.0), theme.text))
                    .on_click(zoom(Some(Amount::Steps(-1.0)))),
            )
            .child(
                button("Show all of it")
                    .aria_value(format!("{percent}%"))
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .child(format!("{percent}%"))
                    .on_click(zoom(None)),
            )
            .child(
                button("Zoom in")
                    .child(Sign::More.draw(px(12.0), theme.text))
                    .on_click(zoom(Some(Amount::Steps(1.0)))),
            )
    }
}

/// The mouse may leave the desk and even the window while it pulls something, so its moves are heard everywhere.
fn follow_the_mouse(editor: &Entity<PhotoWindow>, window: &mut Window, _: &mut App) {
    let moves = editor.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase.bubble() {
            moves.update(cx, |editor, cx| editor.mouse_moved(event, window, cx));
        }
    });
    let ends = editor.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        let was_it = matches!(event.button, MouseButton::Left | MouseButton::Middle);
        if phase.bubble() && was_it {
            ends.update(cx, |editor, cx| editor.mouse_up(window, cx));
        }
    });
}

/// A small white box on the desk, 40 above its end.
fn chip(theme: &Theme) -> gpui::Stateful<gpui::Div> {
    let shadow = BoxShadow::new(px(0.0), px(1.0), rgba(0x1f11261f).into()).blur_radius(px(2.0));
    div()
        .id("chip")
        .absolute()
        .bottom(px(40.0))
        .h(px(34.0))
        .flex()
        .items_center()
        .rounded(px(8.0))
        .bg(theme.surface)
        .shadow(vec![shadow])
        // A press beside a button in it is not one on the picture.
        .occlude()
}

fn badge(
    number: usize,
    (x, y): (f32, f32),
    theme: &Theme,
    base: gpui::Stateful<gpui::Div>,
) -> gpui::Stateful<gpui::Div> {
    base.absolute()
        .left(px(x - 9.0))
        .top(px(y - 9.0))
        .h(px(18.0))
        .min_w(px(18.0))
        .flex()
        .items_center()
        .justify_center()
        .px(px(4.0))
        .rounded(px(5.0))
        .border_1()
        .border_color(theme.pointer)
        .bg(theme.surface)
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(SEMIBOLD)
        .text_color(theme.text)
        .child(number.to_string())
}

impl Painting {
    fn paint(&self, desk: Bounds<Pixels>, window: &mut Window) {
        let at = |(x, y): (f32, f32)| desk.origin + point(px(x), px(y));
        let on_desk = |area: &Area| Bounds {
            origin: at((area.x, area.y)),
            size: size(px(area.width), px(area.height)),
        };
        if self.is_a_page {
            self.paint_page(on_desk(&self.at), window);
        }
        for drawn in &self.drawn {
            self.paint_drawn(drawn, on_desk(&drawn.at), window);
        }
        let fine = Rgba {
            a: 0.18,
            ..self.theme.pointer
        };
        for (lines, color) in [(&self.grid, fine), (&self.guides, self.theme.pointer)] {
            for line in lines {
                straight(line.map(at), color, window);
            }
        }
        if let Some((corners, stays)) = self.cut {
            self.paint_cut(on_desk(&self.at), corners.map(at), stays, window);
        }
        if let Some((line, width)) = &self.erased {
            let line: Vec<_> = line.iter().map(|point| at(*point)).collect();
            self.paint_erased(&line, *width, window);
        }
        for line in &self.part {
            self.dashed(line.iter().map(|point| at(*point)).collect(), true, window);
        }
        self.dashed(
            self.line.iter().map(|point| at(*point)).collect(),
            false,
            window,
        );
        for frame in &self.frames {
            if let Some(corners) = frame.corners {
                self.dashed(corners.map(at).into(), true, window);
            }
            for (place, round) in &frame.grips {
                self.grip(at(*place), *round, window);
            }
        }
    }

    fn paint_page(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let shadow = |down: f32, soft: f32, color: u32| {
            BoxShadow::new(px(0.0), px(down), rgba(color).into()).blur_radius(px(soft))
        };
        let shadows = [shadow(2.0, 4.0, 0x1f112614), shadow(18.0, 44.0, 0x1f112624)];
        window.paint_drop_shadows(bounds, Corners::default(), &shadows);
        // Or the shadow could be seen through what was taken out of the picture.
        window.paint_quad(fill(bounds, self.theme.desk));
    }

    fn paint_drawn(&self, drawn: &Drawn, bounds: Bounds<Pixels>, window: &mut Window) {
        let scale = window.scale_factor();
        let bounds = match drawn.exact {
            true => {
                let pixels = drawn.picture.size(0);
                let side = |pixels: gpui::DevicePixels| px(i32::from(pixels) as f32 / scale);
                Bounds {
                    origin: bounds.origin,
                    size: size(side(pixels.width), side(pixels.height)),
                }
            }
            false => bounds,
        };
        // What lies below it is the same picture, only less sharp, and must not be seen through this one.
        window.paint_quad(fill(bounds, self.theme.desk));
        // It fails only if the graphics card has no room, and then the next drawing tries again.
        let _ = window.paint_image(
            bounds,
            bounds,
            Corners::default(),
            drawn.picture.clone(),
            0,
            false,
        );
    }

    /// Dark over what goes: around the part that stays, or over the strip itself.
    fn paint_cut(
        &self,
        picture: Bounds<Pixels>,
        part: [gpui::Point<Pixels>; 4],
        stays: bool,
        window: &mut Window,
    ) {
        let dark = rgba(0x1f112680);
        let (left, top) = (picture.left(), picture.top());
        let (right, bottom) = (picture.right(), picture.bottom());
        match (stays, a_box(&part)) {
            (false, _) => fill_between(part, dark, window),
            (true, Some(part)) => {
                let pieces = [
                    (left, top, right, part.top()),
                    (left, part.bottom(), right, bottom),
                    (left, part.top(), part.left(), part.bottom()),
                    (part.right(), part.top(), right, part.bottom()),
                ];
                for (left, top, right, bottom) in pieces {
                    let piece = Bounds::from_corners(point(left, top), point(right, bottom));
                    window.paint_quad(fill(piece, dark));
                }
            }
            (true, None) => {
                let around = [(left, top), (right, top), (right, bottom), (left, bottom)];
                let around = around.map(|(x, y)| point(x, y));
                for side in 0..4 {
                    let next = (side + 1) % 4;
                    let piece = [around[side], around[next], part[next], part[side]];
                    fill_between(piece, dark, window);
                }
            }
        }
        self.dashed(part.into(), true, window);
    }

    /// The picture changes only when the button goes up, so until then a light stroke shows what goes.
    fn paint_erased(&self, line: &[gpui::Point<Pixels>], width: f32, window: &mut Window) {
        let [first, rest @ ..] = line else {
            return;
        };
        let mut path = PathBuilder::stroke(px(width.max(1.0)));
        path.move_to(*first);
        for place in rest {
            path.line_to(*place);
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, rgba(0xffffffb0));
        }
    }

    fn dashed(&self, line: Vec<gpui::Point<Pixels>>, closed: bool, window: &mut Window) {
        let [first, rest @ ..] = line.as_slice() else {
            return;
        };
        let mut path = PathBuilder::stroke(px(1.5)).dash_array(&[px(5.0), px(4.0)]);
        path.move_to(*first);
        for place in rest {
            path.line_to(*place);
        }
        if closed {
            path.line_to(*first);
        }
        // Without any length there is nothing to draw.
        if let Ok(path) = path.build() {
            window.paint_path(path, self.theme.pointer);
        }
    }

    fn grip(&self, at: gpui::Point<Pixels>, round: bool, window: &mut Window) {
        // The round ones have a radius of 5 to the middle of a line that is 2.5 wide.
        let (long, radius, line) = match round {
            true => (12.5, 6.25, 2.5),
            false => (GRIP, 1.0, 2.0),
        };
        let half = px(long / 2.0);
        let bounds = Bounds::new(at - point(half, half), size(px(long), px(long)));
        let grip = gpui::quad(
            bounds,
            px(radius),
            rgb(WHITE),
            px(line),
            self.theme.pointer,
            gpui::BorderStyle::Solid,
        );
        window.paint_quad(grip);
    }
}

/// One point wide. Nearly all of them go straight across or down, and only then they are sharp.
fn straight([from, to]: [gpui::Point<Pixels>; 2], color: Rgba, window: &mut Window) {
    let (across, down) = (to.x - from.x, to.y - from.y);
    let still = px(0.01);
    if across.abs() < still || down.abs() < still {
        let size = size(across.max(px(1.0)), down.max(px(1.0)));
        return window.paint_quad(fill(Bounds::new(from, size), color));
    }
    let mut path = PathBuilder::stroke(px(1.0));
    path.move_to(from);
    path.line_to(to);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Without a slant, four corners are a box with straight sides, which is sharper than any other form.
fn a_box(corners: &[gpui::Point<Pixels>; 4]) -> Option<Bounds<Pixels>> {
    let [one, two, three, four] = corners;
    let near = |one: Pixels, other: Pixels| (one - other).abs() < px(0.01);
    let straight = near(one.y, two.y) && near(two.x, three.x);
    let straight = straight && near(three.y, four.y) && near(four.x, one.x);
    straight.then(|| Bounds::from_corners(*one, *three))
}

fn fill_between(corners: [gpui::Point<Pixels>; 4], color: Rgba, window: &mut Window) {
    if let Some(area) = a_box(&corners) {
        return window.paint_quad(fill(area, color));
    }
    let mut path = PathBuilder::fill();
    path.add_polygon(&corners, true);
    // Without any area there is nothing to fill.
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
