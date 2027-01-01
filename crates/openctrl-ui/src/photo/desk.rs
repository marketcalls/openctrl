//! The picture in the middle, and on it what is no part of it: the grid, the chosen part, frames with their grips, numbers, and the
//! small buttons at the bottom.

use crate::parts::{SEMIBOLD, pressable, reachable};
use crate::photo::PhotoWindow;
use crate::photo::icon::Sign;
use crate::photo::list::area_of;
use crate::photo::mouse::Mouse;
use crate::photo::view::Placed;
use crate::theme::Theme;
use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, Corners, CursorStyle, Entity, InteractiveElement,
    IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement, PathBuilder, Pixels,
    RenderImage, Rgba, StatefulInteractiveElement, Styled, Toggled, Window, canvas, div, fill,
    point, px, rgb, rgba, size,
};
use openctrl_core::editor::{Amount, Area, Order, Point, Tool};
use openctrl_picture::{Frame, Grip, Kind};
use std::sync::Arc;

/// Between several marks and the frame around them, in points.
pub const AROUND: f32 = 8.0;
/// From one line of the grid to the next, in points of the picture.
const GRID: f32 = 20.0;
const GRIP: f32 = 8.0;
const WHITE: u32 = 0xffffff;

/// Everything to paint, in points from the corner of the desk.
struct Painting {
    picture: Option<(Arc<RenderImage>, bool)>,
    /// Where it lies.
    at: Area,
    /// The size of the picture is exactly that of the drawing, so no pixel is between two of the display.
    exact: bool,
    grid: Option<(Area, f32)>,
    /// Closed lines around the chosen part.
    part: Vec<Vec<(f32, f32)>>,
    /// An open line that follows the mouse.
    line: Vec<(f32, f32)>,
    /// What is marked to be cut, and whether it stays.
    cut: Option<(Area, bool)>,
    frames: Vec<Outline>,
    theme: Theme,
}

/// A frame with its grips.
struct Outline {
    /// Nothing for an arrow or a line, which has only grips.
    corners: Option<[(f32, f32); 4]>,
    /// Whether each is round.
    grips: Vec<((f32, f32), bool)>,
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
        let shown = self.screen.read(cx).shown();
        let on_desk = |at: &Point| placed.on_desk(*at);
        let exact = shown.is_some_and(|shown| shown.zoom() == placed.zoom);
        let sheet = self.work.sheet();
        let grid = self.ways.grid.then(|| {
            let whole = Area {
                x: 0.0,
                y: 0.0,
                width: sheet.ground.width() as f32,
                height: sheet.ground.height() as f32,
            };
            let gap = placed.points(GRID * sheet.scale);
            (placed.area_on_desk(&whole), gap)
        });
        let part = self.work.chosen_part();
        let (line, cut) = match &self.mouse {
            Mouse::Hand(line) => (line.iter().map(on_desk).collect(), None),
            Mouse::Corners { corners, to } => {
                let line = corners.iter().chain([to]).map(on_desk).collect();
                (line, None)
            }
            Mouse::Part { from, to } => {
                let part = placed.area_on_desk(&self.part(*from, *to));
                (Vec::new(), Some((part, self.work.tool() == Tool::Crop)))
            }
            _ => (Vec::new(), None),
        };
        Painting {
            picture: shown.map(|shown| (shown.picture.clone(), shown.covers)),
            at: placed.picture(),
            exact,
            grid,
            part: part
                .iter()
                .map(|line| line.iter().map(on_desk).collect())
                .collect(),
            line,
            cut,
            frames: self.outlines(placed),
            theme: self.theme,
        }
    }

    fn outlines(&self, placed: &Placed) -> Vec<Outline> {
        let frames = self.work.frames();
        if frames.len() > 1 {
            let all = self.around_all().unwrap_or_default();
            let all = placed.area_on_desk(&all).grown(AROUND);
            let corners = corners_of(&all, 0.0);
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
            let area = placed.area_on_desk(&frame.area);
            let grips = frame.grips.iter().map(|(grip, at)| {
                let round = is_line || matches!(grip, Grip::Rotate | Grip::Aim | Grip::Bend);
                (placed.on_desk(*at), round)
            });
            Outline {
                corners: (!is_line).then(|| corners_of(&area, frame.turned)),
                grips: grips.collect(),
            }
        };
        frames.iter().map(outline).collect()
    }

    /// Around everything that is chosen, in pixels of the sheet.
    pub fn around_all(&self) -> Option<Area> {
        let frames = self.work.frames();
        frames
            .into_iter()
            .map(|frame| frame.area)
            .reduce(|all, one| all.with(&one))
    }

    /// Either the numbers of the marks that are chosen, or those of an answer that openctrl waits for.
    fn numbers(&self, placed: &Placed, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if let Some(asked) = &self.asked {
            let places = asked.places.iter().enumerate();
            return places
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
                .collect();
        }
        let sheet = self.work.sheet();
        let chosen = self.work.chosen();
        let marks = sheet.marks.iter().enumerate();
        marks
            .filter(|(_, mark)| chosen.contains(&mark.id))
            .map(|(place, mark)| {
                let corner = match mark.kind {
                    // The corner of an arrow is often far from its line.
                    Kind::Arrow { from, .. } | Kind::Line { from, .. } => placed.on_desk(from),
                    _ => {
                        let area = area_of(mark, sheet.scale, &self.letters);
                        let area = placed.area_on_desk(&area);
                        (area.x, area.y)
                    }
                };
                let corner = (corner.0 - 4.0, corner.1 - 14.0);
                let id = format!("number of {}", mark.id.0);
                badge(place + 1, corner, &self.theme, div().id(id)).into_any_element()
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

/// To the right around the center.
fn corners_of(area: &Area, turned: f32) -> [(f32, f32); 4] {
    let center = area.center();
    let (sin, cos) = turned.to_radians().sin_cos();
    let corners = [
        (area.x, area.y),
        (area.right(), area.y),
        (area.right(), area.bottom()),
        (area.x, area.bottom()),
    ];
    corners.map(|(x, y)| {
        let (x, y) = (x - center.x, y - center.y);
        (center.x + x * cos - y * sin, center.y + x * sin + y * cos)
    })
}

impl Painting {
    fn paint(&self, desk: Bounds<Pixels>, window: &mut Window) {
        let at = |(x, y): (f32, f32)| desk.origin + point(px(x), px(y));
        let on_desk = |area: &Area| Bounds {
            origin: at((area.x, area.y)),
            size: size(px(area.width), px(area.height)),
        };
        self.paint_picture(on_desk(&self.at), window);
        if let Some((area, gap)) = self.grid {
            self.paint_grid(on_desk(&area), gap, window);
        }
        if let Some((area, stays)) = self.cut {
            self.paint_cut(on_desk(&self.at), on_desk(&area), stays, window);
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

    fn paint_picture(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let Some((picture, covers)) = &self.picture else {
            return;
        };
        if *covers {
            let shadow = |down: f32, soft: f32, color: u32| {
                BoxShadow::new(px(0.0), px(down), rgba(color).into()).blur_radius(px(soft))
            };
            let shadows = [shadow(2.0, 4.0, 0x1f112614), shadow(18.0, 44.0, 0x1f112624)];
            window.paint_drop_shadows(bounds, Corners::default(), &shadows);
        }
        let scale = window.scale_factor();
        let bounds = match self.exact {
            true => {
                let pixels = picture.size(0);
                let side = |pixels: gpui::DevicePixels| px(i32::from(pixels) as f32 / scale);
                Bounds {
                    origin: bounds.origin,
                    size: size(side(pixels.width), side(pixels.height)),
                }
            }
            false => bounds,
        };
        // It fails only if the graphics card has no room, and then the next drawing tries again.
        let _ = window.paint_image(
            bounds,
            bounds,
            Corners::default(),
            picture.clone(),
            0,
            false,
        );
    }

    fn paint_grid(&self, area: Bounds<Pixels>, gap: f32, window: &mut Window) {
        if gap < 4.0 {
            return; // closer lines would only make the picture gray
        }
        let color = Rgba {
            a: 0.18,
            ..self.theme.pointer
        };
        let count = |long: Pixels| (f32::from(long) / gap) as usize;
        for line in 1..=count(area.size.width) {
            let x = area.origin.x + px(line as f32 * gap);
            let line = Bounds::new(point(x, area.origin.y), size(px(1.0), area.size.height));
            window.paint_quad(fill(line, color));
        }
        for line in 1..=count(area.size.height) {
            let y = area.origin.y + px(line as f32 * gap);
            let line = Bounds::new(point(area.origin.x, y), size(area.size.width, px(1.0)));
            window.paint_quad(fill(line, color));
        }
    }

    /// Dark over what goes: around the part that stays, or over the strip itself.
    fn paint_cut(
        &self,
        picture: Bounds<Pixels>,
        part: Bounds<Pixels>,
        stays: bool,
        window: &mut Window,
    ) {
        let dark = rgba(0x1f112680);
        if !stays {
            window.paint_quad(fill(part, dark));
        } else {
            let (left, top) = (picture.left(), picture.top());
            let (right, bottom) = (picture.right(), picture.bottom());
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
        let corners = [
            part.origin,
            point(part.right(), part.top()),
            point(part.right(), part.bottom()),
            point(part.left(), part.bottom()),
        ];
        self.dashed(corners.into(), true, window);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_turns_around_its_center() {
        let area = Area {
            x: 10.0,
            y: 20.0,
            width: 40.0,
            height: 20.0,
        };
        assert_eq!(corners_of(&area, 0.0)[0], (10.0, 20.0));
        let [first, ..] = corners_of(&area, 90.0);
        assert!((first.0 - 40.0).abs() < 0.01 && (first.1 - 10.0).abs() < 0.01);
    }
}
