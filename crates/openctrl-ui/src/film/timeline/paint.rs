//! Paints the timeline, from the back to the front: the small pictures, the loudness, the veils over what is cut out, the remembered
//! places, the part that can be pulled, and the line for now. Places and sizes are those of the design.

use super::TRACKS;
use super::scope::Cell;
use crate::film::FilmWindow;
use crate::parts::SEMIBOLD;
use crate::theme::Theme;
use gpui::{
    Bounds, Context, Corners, CursorStyle, Div, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, PathBuilder, Pixels, Point, RenderImage, Rgba, Styled, Window,
    canvas, div, fill, point, px, rgb, rgba, size,
};
use std::rc::Rc;
use std::sync::Arc;

/// The top of each thing and how high it is.
const PICTURES: (f32, f32) = (18.0, 50.0);
const SOUND: (f32, f32) = (72.0, 36.0);
const PART: (f32, f32) = (14.0, 94.0);
const ROUND: f32 = 5.0;
/// The line around the part that can be pulled.
const EDGE: f32 = 2.5;
const HANDLE: (f32, f32) = (7.0, 28.0);
/// One line of the loudness is so wide, and at least and at most so long from its middle.
const LINE: f32 = 2.5;
const LINES: (f32, f32) = (2.0, 16.0);
/// A bar at the top of the small pictures says when something is black, and its place.
const BLACK: f32 = 5.0;
const BLACK_TOP: f32 = 21.0;
/// A remembered place, and where its middle is.
const MARK: f32 = 6.0;
const MARK_MIDDLE: f32 = 16.0;

/// Something that is not in the video.
#[derive(Clone, Debug, PartialEq)]
pub struct Veil {
    pub left: f32,
    pub right: f32,
    /// Such as "6 s out", if there is room.
    pub words: Option<String>,
}

/// Everything to paint, in points from the corner of the timeline.
#[derive(Clone)]
pub struct Painting {
    pub width: f32,
    pub pictures: Vec<(Cell, Option<Arc<RenderImage>>)>,
    /// Where each line stands, and from 0 to 1 how loud it is.
    pub lines: Rc<Vec<(f32, f32)>>,
    pub veils: Vec<Veil>,
    /// From where to where something is black, and whether this one is chosen.
    pub hidden: Vec<(f32, f32, bool)>,
    pub marks: Vec<f32>,
    /// The part with the two handles, and whether it has a line around it.
    pub held: Option<(f32, f32, bool)>,
    pub now: Option<f32>,
    pub theme: Theme,
}

impl Painting {
    /// What lies below the words. It hears the mouse, too: moves are heard everywhere, because it may leave the timeline while it pulls.
    /// `handles` are the places where it shows that it can pull something.
    pub fn ground(
        &self,
        handles: Vec<f32>,
        cx: &mut Context<FilmWindow>,
    ) -> impl IntoElement + use<> {
        let painting = self.clone();
        let film = cx.entity();
        canvas(
            move |bounds, window, _| {
                let near = super::NEAR;
                // The handles at both ends of the recording reach a little further.
                let beside = Bounds::new(
                    bounds.origin - point(px(near), px(0.0)),
                    size(bounds.size.width + px(2.0 * near), bounds.size.height),
                );
                let all = window.insert_hitbox(beside, HitboxBehavior::Normal);
                let handles = handles.iter().map(|x| {
                    let place = Bounds::new(
                        bounds.origin + point(px(x - near), px(PART.0)),
                        size(px(2.0 * near), px(PART.1)),
                    );
                    window.insert_hitbox(place, HitboxBehavior::Normal)
                });
                (all, handles.collect::<Vec<_>>())
            },
            move |bounds, (all, handles), window, _| {
                for handle in &handles {
                    window.set_cursor_style(CursorStyle::ResizeLeftRight, handle);
                }
                painting.paint_ground(bounds, window);
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    let is_it = event.button == MouseButton::Left && all.is_hovered(window);
                    if phase.bubble() && is_it {
                        window.prevent_default();
                        film.update(cx, |film, cx| film.timeline_down(event, window, cx));
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    /// How much is out, in the middle of each veil as far as it is in view.
    pub fn words(&self) -> Vec<Div> {
        let (top, height) = PART;
        let veils = self.veils.iter().filter_map(|veil| {
            let (left, right) = (veil.left.max(0.0), veil.right.min(self.width));
            let words = veil.words.clone();
            let words = words.filter(|it| right - left >= super::width_of(it))?;
            Some(
                div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(right - left))
                    .h(px(height))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .font_weight(SEMIBOLD)
                    .text_color(self.theme.text)
                    .whitespace_nowrap()
                    .child(words),
            )
        });
        veils.collect()
    }

    /// What lies over the words.
    pub fn front(&self) -> impl IntoElement + use<> {
        let painting = self.clone();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, _| painting.paint_front(bounds, window),
        )
        .absolute()
        .size_full()
    }

    fn paint_ground(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
        for (cell, picture) in &self.pictures {
            self.paint_picture(*cell, picture.as_ref(), bounds.origin, window);
        }
        let color = rgb(if self.theme.is_dark() {
            0x7d7185
        } else {
            0xa79dad
        });
        let middle = SOUND.0 + SOUND.1 / 2.0;
        for (x, loud) in self.lines.iter() {
            // Round ends reach a little further than the line.
            let long = LINES.0 + loud * (LINES.1 - LINES.0) + LINE / 2.0;
            let line = Bounds::new(
                at(x - LINE / 2.0, middle - long),
                size(px(LINE), px(2.0 * long)),
            );
            window.paint_quad(fill(line, color).corner_radii(px(LINE / 2.0)));
        }
        let veil = rgba(if self.theme.is_dark() {
            0x1d1721b8
        } else {
            0xffffffc4
        });
        for it in &self.veils {
            let (left, right) = (it.left.max(0.0), it.right.min(self.width));
            let wide = (right - left).max(1.0);
            let place = Bounds::new(at(left, PART.0), size(px(wide), px(PART.1)));
            window.paint_quad(fill(place, veil).corner_radii(px(ROUND.min(wide / 2.0))));
        }
        for (left, right, chosen) in &self.hidden {
            self.paint_hidden((*left, *right), *chosen, bounds.origin, window);
        }
        for x in &self.marks {
            let place = Bounds::new(
                at(x - MARK / 2.0, MARK_MIDDLE - MARK / 2.0),
                size(px(MARK), px(MARK)),
            );
            let mark = self.outlined(place, self.theme.action, MARK / 2.0);
            window.paint_quad(mark);
        }
    }

    /// Cut to the height of the timeline from its middle. The first and the last one have round corners.
    fn paint_picture(
        &self,
        cell: Cell,
        picture: Option<&Arc<RenderImage>>,
        origin: Point<Pixels>,
        window: &mut Window,
    ) {
        let (left, right) = (cell.left.max(0.0), cell.right.min(self.width));
        let place = Bounds::new(
            origin + point(px(left), px(PICTURES.0)),
            size(px(right - left), px(PICTURES.1)),
        );
        let round = |is_end: bool| px(if is_end { ROUND } else { 0.0 });
        let (first, last) = (round(left <= 0.0), round(right >= self.width));
        let corners = Corners {
            top_left: first,
            bottom_left: first,
            top_right: last,
            bottom_right: last,
        };
        let Some(picture) = picture else {
            window.paint_quad(fill(place, self.theme.quiet).corner_radii(corners));
            return;
        };
        let own = picture.size(0);
        let (wide, high) = (i32::from(own.width).max(1), i32::from(own.height).max(1));
        let cell_wide = cell.right - cell.left;
        let zoom = (cell_wide / wide as f32).max(PICTURES.1 / high as f32);
        let (wide, high) = (wide as f32 * zoom, high as f32 * zoom);
        let whole = Bounds::new(
            origin
                + point(
                    px(cell.left + (cell_wide - wide) / 2.0),
                    px(PICTURES.0 + (PICTURES.1 - high) / 2.0),
                ),
            size(px(wide), px(high)),
        );
        // It fails only if the graphics card has no room, and then the next drawing tries again.
        let _ = window.paint_image(place, whole, corners, picture.clone(), 0, false);
    }

    fn paint_hidden(
        &self,
        (left, right): (f32, f32),
        chosen: bool,
        origin: Point<Pixels>,
        window: &mut Window,
    ) {
        let (left, right) = (left.max(0.0), right.min(self.width));
        let place = Bounds::new(
            origin + point(px(left), px(BLACK_TOP)),
            size(px((right - left).max(BLACK)), px(BLACK)),
        );
        let color = if chosen {
            self.theme.pointer
        } else {
            rgb(0x000000)
        };
        window.paint_quad(self.outlined(place, color, BLACK / 2.0));
    }

    /// With a thin light line around it, so that it can be seen on every picture.
    fn outlined(&self, place: Bounds<Pixels>, color: Rgba, round: f32) -> gpui::PaintQuad {
        let around = px(1.0);
        let wider = Bounds::new(
            place.origin - point(around, around),
            size(
                place.size.width + around * 2.0,
                place.size.height + around * 2.0,
            ),
        );
        gpui::quad(
            wider,
            px(round + 1.0),
            color,
            around,
            self.theme.surface,
            gpui::BorderStyle::Solid,
        )
    }

    fn paint_front(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        if let Some((left, right, has_line)) = self.held {
            self.paint_held((left, right), has_line, bounds, window);
        }
        if let Some(x) = self.now {
            self.paint_now(bounds.origin + point(px(x - 7.0), px(2.0)), window);
        }
    }

    fn paint_held(
        &self,
        (left, right): (f32, f32),
        has_line: bool,
        bounds: Bounds<Pixels>,
        window: &mut Window,
    ) {
        let at = |x: f32, y: f32| bounds.origin + point(px(x), px(y));
        // Beyond the edge of the timeline nothing of it is seen, so what is cut off there has no end.
        let seen = Bounds::new(at(-5.0, 0.0), size(px(self.width + 10.0), px(TRACKS)));
        let mask = gpui::ContentMask { bounds: seen };
        window.with_content_mask(Some(mask), |window| {
            if has_line {
                let place = Bounds::new(
                    at(left, PART.0),
                    size(px((right - left).max(2.0 * EDGE)), px(PART.1)),
                );
                let line = gpui::quad(
                    place,
                    px(ROUND),
                    rgba(0x00000000),
                    px(EDGE),
                    self.theme.pointer,
                    gpui::BorderStyle::Solid,
                );
                window.paint_quad(line);
            }
            let middle = match has_line {
                true => PART.0 + PART.1 / 2.0,
                false => BLACK_TOP + BLACK / 2.0,
            };
            let high = if has_line { HANDLE.1 } else { HANDLE.1 / 2.0 };
            // In the middle of the line around the part, not of its edge.
            let inside = if has_line { EDGE / 2.0 } else { 0.0 };
            for x in [left + inside, right - inside] {
                let place = Bounds::new(
                    at(x - HANDLE.0 / 2.0, middle - high / 2.0),
                    size(px(HANDLE.0), px(high)),
                );
                let handle = self.outlined(place, self.theme.pointer, HANDLE.0 / 2.0);
                window.paint_quad(handle);
            }
        });
    }

    fn paint_now(&self, origin: Point<Pixels>, window: &mut Window) {
        let at = |x: f32, y: f32| origin + point(px(x), px(y));
        let line = Bounds::new(at(6.0, 9.0), size(px(2.0), px(98.0)));
        window.paint_quad(fill(line, self.theme.text).corner_radii(px(1.0)));
        let mut head = PathBuilder::fill();
        let corners = [
            (1.0, 2.0),
            (13.0, 2.0),
            (13.0, 8.0),
            (7.0, 14.0),
            (1.0, 8.0),
        ];
        head.add_polygon(&corners.map(|(x, y)| at(x, y)), true);
        // A form with five corners can always be drawn.
        if let Ok(head) = head.build() {
            window.paint_path(head, self.theme.text);
        }
    }
}
