//! The middle of the window: the picture of the video, what one draws on it, and the card with the timeline below.

use super::FilmWindow;
use crate::editors::{PANEL, STRIP, Sign, TITLE, TOOLS, badge, dashed};
use crate::film::mouse::Mouse;
use crate::film::place::{Place, Room, Shape};
use crate::film::rows::Press;
use crate::parts::pressable;
use crate::theme::Theme;
use gpui::{
    Bounds, BoxShadow, Context, Corners, CursorStyle, Entity, InteractiveElement, IntoElement,
    MouseButton, MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, RenderImage,
    StatefulInteractiveElement, Styled, Window, canvas, div, fill, point, px, rgb, rgba, size,
};
use openctrl_core::editor::{Area, Point};
use std::sync::Arc;

/// Of the picture, and of the card below it.
const ROUND: f32 = 4.0;

/// Left, top, width and height, in points from the corner of the desk.
type Sides = (f32, f32, f32, f32);

struct Painting {
    /// Where the video lies.
    place: Sides,
    /// Its picture, which can have another form if the window that was recorded was made larger or smaller.
    picture: Option<(Arc<RenderImage>, Sides)>,
    /// Around what is black now, and around what is drawn at the moment.
    frames: Vec<Sides>,
    theme: Theme,
}

impl FilmWindow {
    pub(super) fn place(&self, window: &Window) -> Place {
        let all = window.viewport_size();
        let room = Room {
            width: (f32::from(all.width) - TOOLS - PANEL).max(1.0),
            height: (f32::from(all.height) - TITLE - STRIP).max(1.0),
            scale: window.scale_factor(),
        };
        Place::new(&room, &Shape::of(&self.recorded))
    }

    pub(super) fn desk(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let place = self.place(window);
        self.fit_into(place.width as u32, place.height as u32, cx);
        let painting = self.painting(&place);
        let film = cx.entity();
        let paint = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                painting.paint(bounds, window);
                follow_the_mouse(&film, window);
            },
        );
        let cursor = match self.draws_boxes() {
            true => CursorStyle::Crosshair,
            false => CursorStyle::Arrow,
        };
        let only_sound = self.is_only_sound().then(|| self.only_sound(&place));
        let numbers = self.numbers(&place, cx);
        div()
            .id("desk")
            .debug_selector(|| "desk".into())
            .relative()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .bg(self.theme.desk)
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::desk_down))
            .child(paint.absolute().size_full())
            .children(only_sound)
            .children(numbers)
            .child(self.card(window, cx))
    }

    fn painting(&self, place: &Place) -> Painting {
        let picture = self.screen.picture().filter(|_| !self.is_only_sound());
        let sides = |area: &Area| {
            let (left, top) = place.on_desk(Point {
                x: area.x,
                y: area.y,
            });
            let (right, bottom) = place.on_desk(Point {
                x: area.right(),
                y: area.bottom(),
            });
            (left, top, right - left, bottom - top)
        };
        let drawn = match &self.mouse {
            Mouse::Box { from, to } => Some(sides(&Area::between(*from, *to))),
            _ => None,
        };
        let black = self.black_now().into_iter().map(|(.., area)| sides(&area));
        Painting {
            place: place.in_points(),
            picture: picture.map(|it| (it.picture.clone(), place.of_picture(it.width, it.height))),
            frames: black.chain(drawn).collect(),
            theme: self.theme,
        }
    }

    /// The places that are black at this moment, each with its number and its id. Only whoever hides something wants to see them.
    fn black_now(&self) -> Vec<(usize, u64, Area)> {
        if !self.draws_boxes() {
            return Vec::new();
        }
        let here = self.here();
        let (width, height) = (self.recorded.width as f32, self.recorded.height as f32);
        // Something can reach beyond the picture, or be everywhere if nobody knows where it is.
        let in_it = |area: Area| {
            let corner = Point {
                x: area.x.max(0.0),
                y: area.y.max(0.0),
            };
            let other = Point {
                x: area.right().min(width),
                y: area.bottom().min(height),
            };
            Area::between(corner, other)
        };
        let all = self.shown().changes().hidden.iter().zip(1..);
        all.filter_map(|(it, number)| Some((number, it.id, in_it(it.area_at(here)?))))
            .collect()
    }

    /// A press on the number chooses the place.
    fn numbers(&self, place: &Place, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let all = self.black_now().into_iter();
        all.map(|(number, id, area)| {
            let corner = place.on_desk(Point {
                x: area.x,
                y: area.y,
            });
            let name = format!("Hidden {number}");
            let selector = name.clone();
            badge(number, corner, &self.theme, pressable(name.clone(), name))
                .debug_selector(move || selector)
                .occlude()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.press(Press::Hidden(id), window, cx);
                }))
                .into_any_element()
        })
        .collect()
    }

    /// Instead of a picture that is black from the beginning to the end.
    fn only_sound(&self, place: &Place) -> impl IntoElement + use<> {
        let (left, top, width, height) = place.in_points();
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .rounded(px(ROUND))
            .bg(self.theme.surface)
            .child(Sign::Sound.draw(px(32.0), self.theme.muted))
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .text_color(self.theme.muted)
                    .child("Only the sound was recorded."),
            )
    }
}

/// The mouse may leave the desk and even the window while it pulls something, so its moves are heard everywhere.
fn follow_the_mouse(film: &Entity<FilmWindow>, window: &mut Window) {
    let moves = film.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase.bubble() {
            moves.update(cx, |film, cx| film.mouse_moved(event, window, cx));
        }
    });
    let ends = film.clone();
    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
        if phase.bubble() && event.button == MouseButton::Left {
            ends.update(cx, |film, cx| film.mouse_up(window, cx));
        }
    });
}

impl Painting {
    fn paint(&self, desk: Bounds<Pixels>, window: &mut Window) {
        let on_desk = |(left, top, width, height): Sides| {
            Bounds::new(
                desk.origin + point(px(left), px(top)),
                size(px(width), px(height)),
            )
        };
        let whole = on_desk(self.place);
        let round = Corners::all(px(ROUND));
        let shadow = BoxShadow::new(px(0.0), px(1.0), rgba(0x1f112630).into()).blur_radius(px(3.0));
        window.paint_drop_shadows(whole, round, &[shadow]);
        match &self.picture {
            None => window.paint_quad(fill(whole, self.theme.quiet).corner_radii(round)),
            Some((picture, sides)) => {
                let place = on_desk(*sides);
                let is_all = place == whole;
                if !is_all {
                    window.paint_quad(fill(whole, rgb(0x000000)).corner_radii(round));
                }
                let round = if is_all { round } else { Corners::default() };
                // It fails only if the graphics card has no room, and then the next picture tries again.
                let _ = window.paint_image(place, place, round, picture.clone(), 0, false);
            }
        }
        for sides in &self.frames {
            let frame = on_desk(*sides);
            let corners = [
                frame.origin,
                point(frame.right(), frame.top()),
                point(frame.right(), frame.bottom()),
                point(frame.left(), frame.bottom()),
            ];
            dashed(&corners, true, &self.theme, window);
        }
    }
}
