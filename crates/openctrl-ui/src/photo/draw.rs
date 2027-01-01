//! Draws pictures away from the UI thread, so that the mouse never waits for one.

use crate::photo::view::Placed;
use crate::photo::work::is_the_same;
use gpui::{AppContext, Context, RenderImage};
use image::{Frame, RgbaImage};
use openctrl_core::editor::Area;
use openctrl_picture::{Letters, Painter, Pixmap, Sheet, for_a_window};
use std::sync::Arc;

/// The graphics cards of both systems take no longer side.
const LONGEST_SIDE: f32 = 16_384.0;
/// A little more than the largest usual display. Zoomed in further, the same picture is only shown larger, or a few turns of the
/// wheel would need gigabytes.
const MOST_PIXELS: f32 = 24_000_000.0;
/// So much more than what is in view is drawn on each side, as a part of its longer side. Whoever pushes the picture along then
/// does not see its end before the next part is there.
const BEYOND: f32 = 0.125;
/// A part has to save at least this much of the whole picture.
const WORTH_A_PART: f32 = 0.6;

/// Draws one picture at a time, and always the newest one. Whatever became old in the meantime is never drawn.
pub struct Drawing {
    /// Away while it draws.
    painter: Option<Painter>,
    /// It knows more than that one, and takes its place as soon as that is back.
    better: Option<Painter>,
    /// What comes next, if it is not what is drawn already.
    wanted: Option<Wanted>,
    shown: Option<Shown>,
    /// The whole picture as it is now, while only a part of it is drawn sharply.
    below: Option<Shown>,
    /// Those of the newest painter.
    letters: Letters,
}

struct Wanted {
    sheet: Sheet,
    /// Only this part of the sheet.
    part: Option<Area>,
    zoom: f32,
}

/// How much of a picture the person wants to see, and how large.
#[derive(Clone, Copy)]
pub struct View {
    pub zoom: f32,
    /// The size of the finished picture at a zoom of 1.
    pub size: (f32, f32),
    /// What of the sheet is in view. Nothing for all of it.
    pub seen: Option<Area>,
}

impl View {
    pub fn of(placed: &Placed) -> View {
        View {
            zoom: placed.zoom,
            size: placed.size(),
            seen: Some(placed.seen()),
        }
    }
}

pub struct Shown {
    pub picture: Arc<RenderImage>,
    /// Its corners are there, so it lies on the desk like a page and has a shadow.
    pub is_a_page: bool,
    /// Which part of the sheet it is, if it is not all of it.
    pub part: Option<Area>,
    sheet: Sheet,
    zoom: f32,
}

impl Shown {
    /// How many pixels it has for one pixel of the picture.
    pub fn zoom(&self) -> f32 {
        self.zoom
    }
}

impl Drawing {
    pub fn new(painter: Painter, cx: &mut Context<Self>) -> Drawing {
        cx.on_release(|this, cx| {
            for shown in [this.shown.take(), this.below.take()].into_iter().flatten() {
                cx.drop_image(shown.picture, None);
            }
        })
        .detach();
        Drawing {
            letters: painter.letters().clone(),
            painter: Some(painter),
            better: None,
            wanted: None,
            shown: None,
            below: None,
        }
    }

    /// The fonts are there, or the pictures of the person. What is shown stays until the same is drawn again with them.
    pub fn use_painter(&mut self, painter: Painter, cx: &mut Context<Self>) {
        self.letters = painter.letters().clone();
        self.better = Some(painter);
        if self.painter.is_none() {
            return; // whoever draws takes it afterwards
        }
        if let Some(below) = self.below.take() {
            cx.drop_image(below.picture, None); // it was drawn without them
        }
        if self.wanted.is_none() {
            self.wanted = self.shown.as_ref().map(|shown| Wanted {
                sheet: shown.sheet.clone(),
                part: shown.part,
                zoom: shown.zoom,
            });
        }
        self.draw(cx);
    }

    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// Everything that can be seen now, from the back to the front.
    pub fn layers(&self) -> impl Iterator<Item = &Shown> {
        self.below.iter().chain(&self.shown)
    }

    pub fn want(&mut self, sheet: &Sheet, view: &View, cx: &mut Context<Self>) {
        let part = self.part(sheet, view);
        let size = part.map_or(view.size, |part| (part.width, part.height));
        let zoom = possible(view.zoom, size);
        let is_new = |before: &Sheet, before_part: Option<Area>, before_zoom: f32| {
            before_zoom != zoom || before_part != part || !is_the_same(before, sheet)
        };
        let new = match (&self.wanted, &self.shown) {
            (Some(wanted), _) => is_new(&wanted.sheet, wanted.part, wanted.zoom),
            (None, Some(shown)) => is_new(&shown.sheet, shown.part, shown.zoom),
            (None, None) => true,
        };
        if new {
            self.wanted = Some(Wanted {
                sheet: sheet.clone(),
                part,
                zoom,
            });
            self.draw(cx);
        }
    }

    /// The part that is worth drawing alone. The one that is there already stays for as long as it shows all that is in view.
    fn part(&self, sheet: &Sheet, view: &View) -> Option<Area> {
        let pixels = |(width, height): (f32, f32)| width * view.zoom * height * view.zoom;
        let is_worth_it =
            |part: &Area| pixels((part.width, part.height)) < WORTH_A_PART * pixels(view.size);
        let seen = view.seen?;
        let beyond = seen.width.max(seen.height) * BEYOND;
        let needed = |beyond: f32| {
            let part = Painter::needed_for(sheet, &seen.grown(beyond), &self.letters);
            part.filter(is_worth_it)
        };
        // Half of what is beyond is for the time until the next part is there.
        let least = needed(beyond / 2.0)?;
        let wanted = self
            .wanted
            .as_ref()
            .map(|wanted| (wanted.part, wanted.zoom));
        let shown = self.shown.as_ref().map(|shown| (shown.part, shown.zoom));
        let (before, zoom) = wanted.or(shown).unwrap_or_default();
        let stays = |part: &Area| {
            let holds = part.with(&least) == *part;
            holds && part.width * part.height < 2.0 * least.width * least.height
        };
        let before = before.filter(|part| zoom == view.zoom && stays(part));
        before.or_else(|| needed(beyond)).or(Some(least))
    }

    fn draw(&mut self, cx: &mut Context<Self>) {
        let Some(wanted) = &self.wanted else {
            return;
        };
        let (sheet, part, zoom) = (wanted.sheet.clone(), wanted.part, wanted.zoom);
        // Whoever draws at the moment looks for the next one afterwards.
        let Some(painter) = self.painter.take() else {
            return;
        };
        let mut painter = self.better.take().unwrap_or(painter);
        let drawing = cx.background_spawn(async move {
            let drawn = match &part {
                Some(part) => painter.draw_part(&sheet, part, zoom),
                None => Some(painter.draw(&sheet, zoom)),
            };
            let is_a_page = match &part {
                Some(_) => has_corners(&sheet.ground),
                None => drawn.as_ref().is_some_and(has_corners),
            };
            let shown = drawn.and_then(for_the_screen).map(|picture| Shown {
                picture: Arc::new(picture),
                is_a_page,
                part,
                sheet,
                zoom,
            });
            (painter, shown)
        });
        cx.spawn(async move |this, cx| {
            let (painter, shown) = drawing.await;
            let _ = this.update(cx, |this, cx| {
                this.painter = Some(painter);
                this.show(shown, cx);
            });
        })
        .detach();
    }

    fn show(&mut self, shown: Option<Shown>, cx: &mut Context<Self>) {
        // The same once more, if it was drawn without something.
        let is_the_best = self.better.is_none();
        let is_the_newest = match (&self.wanted, &shown) {
            (Some(wanted), Some(shown)) => {
                is_the_best
                    && wanted.zoom == shown.zoom
                    && wanted.part == shown.part
                    && is_the_same(&wanted.sheet, &shown.sheet)
            }
            // What cannot be drawn is not tried again by itself.
            _ => true,
        };
        if let Some(shown) = shown {
            self.replace(shown, cx);
            cx.notify(); // and only then, or the window would ask for the same again without an end
        }
        if is_the_newest {
            self.wanted = None;
        } else {
            self.draw(cx);
        }
    }

    /// Whatever goes is taken from the graphics card, or it keeps every one of them.
    fn replace(&mut self, shown: Shown, cx: &mut Context<Self>) {
        let is_all = |shown: &Shown| shown.part.is_none();
        let mut old = [self.shown.take(), self.below.take()];
        // An old state is never shown beside a new one: something may be hidden in the meantime.
        let whole = old.iter_mut().find(|old| {
            let fits = |old: &Shown| is_all(old) && is_the_same(&old.sheet, &shown.sheet);
            old.as_ref().is_some_and(fits)
        });
        self.below = whole.filter(|_| !is_all(&shown)).and_then(Option::take);
        self.shown = Some(shown);
        for gone in old.into_iter().flatten() {
            cx.drop_image(gone.picture, None);
        }
    }
}

/// As wanted, or as large as can be drawn.
fn possible(zoom: f32, (width, height): (f32, f32)) -> f32 {
    let (width, height) = (width.max(1.0), height.max(1.0));
    let by_side = LONGEST_SIDE / width.max(height);
    let by_pixels = (MOST_PIXELS / (width * height)).sqrt();
    zoom.min(by_side).min(by_pixels)
}

fn has_corners(picture: &Pixmap) -> bool {
    let (right, bottom) = (picture.width() - 1, picture.height() - 1);
    let corners = [(0, 0), (right, 0), (0, bottom), (right, bottom)];
    let pixels = corners.map(|(x, y)| picture.pixel(x, y));
    pixels.iter().flatten().all(|pixel| pixel.alpha() == 255)
}

pub fn for_the_screen(picture: Pixmap) -> Option<RenderImage> {
    let (width, height) = (picture.width(), picture.height());
    let buffer = RgbaImage::from_raw(width, height, for_a_window(picture))?;
    Some(RenderImage::new(vec![Frame::new(buffer)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photo::tests::{letters, sheet};
    use gpui::{AppContext, Entity, TestAppContext};

    #[test]
    fn a_picture_with_all_corners_is_a_page() {
        let mut picture = Pixmap::new(3, 2).unwrap();
        assert!(!has_corners(&picture));
        picture.data_mut().fill(255);
        assert!(has_corners(&picture));
    }

    #[test]
    fn no_zoom_asks_for_more_than_the_graphics_card_takes() {
        assert_eq!(possible(1.0, (2880.0, 1800.0)), 1.0);
        assert_eq!(possible(0.25, (9000.0, 9000.0)), 0.25);
        for size in [
            (2880.0, 1800.0),
            (100_000.0, 10.0),
            (10.0, 90_000.0),
            (0.0, 0.0),
        ] {
            let zoom = possible(64.0, size);
            let (width, height) = (size.0 * zoom, size.1 * zoom);
            assert!(width.max(height) <= LONGEST_SIDE + 1.0, "{size:?}");
            assert!(width * height <= MOST_PIXELS * 1.001, "{size:?}");
        }
    }

    fn view(zoom: f32) -> View {
        View {
            zoom,
            size: (40.0, 30.0),
            seen: None,
        }
    }

    fn drawing(cx: &mut TestAppContext) -> Entity<Drawing> {
        cx.new(|cx| Drawing::new(Painter::new(letters()), cx))
    }

    #[gpui::test]
    fn only_the_newest_picture_is_drawn(cx: &mut TestAppContext) {
        let drawing = drawing(cx);
        let drawn = std::rc::Rc::new(std::cell::Cell::new(0));
        let count = drawn.clone();
        cx.update(|cx| {
            cx.observe(&drawing, move |_, _| count.set(count.get() + 1))
                .detach();
        });
        drawing.update(cx, |drawing, cx| {
            for zoom in [1.0, 2.0, 3.0, 4.0] {
                drawing.want(&sheet(40, 30), &view(zoom), cx);
            }
        });
        cx.run_until_parked();
        assert_eq!(drawn.get(), 2, "the first and the last");
        let shown = |drawing: &Drawing, _: &gpui::App| drawing.shown().unwrap().picture.size(0);
        assert_eq!(drawing.read_with(cx, shown).width.0, 160);
    }

    #[gpui::test]
    fn the_same_again_is_not_drawn_again(cx: &mut TestAppContext) {
        let drawing = drawing(cx);
        let sheet = sheet(40, 30);
        let want = |cx: &mut TestAppContext| {
            drawing.update(cx, |drawing, cx| drawing.want(&sheet, &view(1.0), cx));
            cx.run_until_parked();
            drawing.read_with(cx, |drawing, _| drawing.shown().unwrap().picture.id)
        };
        assert_eq!(want(cx), want(cx));
    }

    /// Also if it comes while another one draws.
    #[gpui::test]
    fn a_better_painter_draws_the_same_once_more(cx: &mut TestAppContext) {
        let drawing = drawing(cx);
        let sheet = sheet(40, 30);
        let shown = |cx: &mut TestAppContext| {
            drawing.read_with(cx, |drawing, _| drawing.shown().unwrap().picture.id)
        };
        for waits in [false, true] {
            drawing.update(cx, |drawing, cx| drawing.want(&sheet, &view(1.0), cx));
            cx.run_until_parked();
            let before = shown(cx);
            drawing.update(cx, |drawing, cx| {
                if waits {
                    drawing.want(&sheet, &view(2.0), cx);
                }
                drawing.use_painter(Painter::new(letters()), cx);
                assert_eq!(drawing.shown().unwrap().picture.id, before, "it stays");
            });
            cx.run_until_parked();
            assert_ne!(shown(cx), before);
            drawing.read_with(cx, |drawing, _| {
                assert!(drawing.wanted.is_none() && drawing.better.is_none());
            });
        }
    }
}
