//! Draws pictures away from the UI thread, so that the mouse never waits for one.

use crate::photo::work::is_the_same;
use gpui::{AppContext, Context, RenderImage};
use image::{Frame, RgbaImage};
use openctrl_picture::{Painter, Pixmap, Sheet};
use std::sync::Arc;

/// The graphics cards of both systems take no longer side.
const LONGEST_SIDE: f32 = 16_384.0;
/// A little more than the largest usual display. Zoomed in further, the same picture is only shown larger, or a few turns of the
/// wheel would need gigabytes.
const MOST_PIXELS: f32 = 24_000_000.0;

/// Draws one picture at a time, and always the newest one. Whatever became old in the meantime is never drawn.
pub struct Drawing {
    /// Away while it draws.
    painter: Option<Painter>,
    /// It knows more than that one, and takes its place as soon as that is back.
    better: Option<Painter>,
    /// What comes next, if it is not what is drawn already.
    wanted: Option<Wanted>,
    shown: Option<Shown>,
}

struct Wanted {
    sheet: Sheet,
    zoom: f32,
}

pub struct Shown {
    pub picture: Arc<RenderImage>,
    /// Nothing behind it can be seen.
    pub covers: bool,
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
            if let Some(shown) = this.shown.take() {
                cx.drop_image(shown.picture, None);
            }
        })
        .detach();
        Drawing {
            painter: Some(painter),
            better: None,
            wanted: None,
            shown: None,
        }
    }

    pub fn shown(&self) -> Option<&Shown> {
        self.shown.as_ref()
    }

    /// The fonts are there, or the pictures of the person. What is shown stays until the same is drawn again with them.
    pub fn use_painter(&mut self, painter: Painter, cx: &mut Context<Self>) {
        self.better = Some(painter);
        if self.painter.is_none() {
            return; // whoever draws takes it afterwards
        }
        self.painter = self.better.take();
        if self.wanted.is_none() {
            self.wanted = self.shown.as_ref().map(|shown| Wanted {
                sheet: shown.sheet.clone(),
                zoom: shown.zoom,
            });
        }
        self.draw(cx);
    }

    /// `width` and `height` are those of the finished picture at a zoom of 1.
    pub fn want(&mut self, sheet: &Sheet, zoom: f32, size: (f32, f32), cx: &mut Context<Self>) {
        let zoom = possible(zoom, size);
        let is_new =
            |before: &Sheet, before_zoom: f32| before_zoom != zoom || !is_the_same(before, sheet);
        let new = match (&self.wanted, &self.shown) {
            (Some(wanted), _) => is_new(&wanted.sheet, wanted.zoom),
            (None, Some(shown)) => is_new(&shown.sheet, shown.zoom),
            (None, None) => true,
        };
        if new {
            self.wanted = Some(Wanted {
                sheet: sheet.clone(),
                zoom,
            });
            self.draw(cx);
        }
    }

    fn draw(&mut self, cx: &mut Context<Self>) {
        let Some(wanted) = &self.wanted else {
            return;
        };
        let (sheet, zoom) = (wanted.sheet.clone(), wanted.zoom);
        // Whoever draws at the moment looks for the next one afterwards.
        let Some(mut painter) = self.painter.take() else {
            return;
        };
        let drawing = cx.background_spawn(async move {
            let picture = for_the_screen(painter.draw(&sheet, zoom));
            (painter, picture, sheet)
        });
        cx.spawn(async move |this, cx| {
            let (painter, picture, sheet) = drawing.await;
            let _ = this.update(cx, |this, cx| {
                let better = this.better.take();
                // The same once more, if it was drawn without something.
                let is_old = better.is_some();
                this.painter = better.or(Some(painter));
                this.show(picture, sheet, zoom, is_old, cx);
            });
        })
        .detach();
    }

    fn show(
        &mut self,
        picture: Option<(RenderImage, bool)>,
        sheet: Sheet,
        zoom: f32,
        is_old: bool,
        cx: &mut Context<Self>,
    ) {
        let is_the_newest = self
            .wanted
            .as_ref()
            .is_none_or(|wanted| wanted.zoom == zoom && is_the_same(&wanted.sheet, &sheet));
        if let Some((picture, covers)) = picture {
            let before = self.shown.replace(Shown {
                picture: Arc::new(picture),
                covers,
                sheet,
                zoom,
            });
            if let Some(before) = before {
                cx.drop_image(before.picture, None); // or the graphics card keeps every one of them
            }
        }
        if is_the_newest && !is_old {
            self.wanted = None;
        } else {
            self.draw(cx);
        }
        cx.notify();
    }
}

/// As wanted, or as large as can be drawn.
fn possible(zoom: f32, (width, height): (f32, f32)) -> f32 {
    let (width, height) = (width.max(1.0), height.max(1.0));
    let by_side = LONGEST_SIDE / width.max(height);
    let by_pixels = (MOST_PIXELS / (width * height)).sqrt();
    zoom.min(by_side).min(by_pixels)
}

/// GPUI wants blue first, and colors that are not weakened by what can be seen through. Also says whether nothing can be.
pub fn for_the_screen(picture: Pixmap) -> Option<(RenderImage, bool)> {
    let (width, height) = (picture.width(), picture.height());
    let mut bytes = picture.take();
    let mut covers = true;
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
        let seen = u16::from(pixel[3]);
        if seen == 255 {
            continue;
        }
        covers = false;
        for part in &mut pixel[..3] {
            let full = (u16::from(*part) * 255 + seen / 2).checked_div(seen);
            *part = full.unwrap_or(0).min(255) as u8;
        }
    }
    let buffer = RgbaImage::from_raw(width, height, bytes)?;
    Some((RenderImage::new(vec![Frame::new(buffer)]), covers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photo::tests::sheet;
    use gpui::{AppContext, Entity, TestAppContext};
    use openctrl_picture::Letters;

    fn pixels(picture: &RenderImage) -> &[u8] {
        picture.as_bytes(0).unwrap()
    }

    #[test]
    fn colors_reach_the_screen_as_they_are() {
        let mut picture = Pixmap::new(3, 1).unwrap();
        // Red, half a green as the picture keeps it, and nothing.
        picture
            .data_mut()
            .copy_from_slice(&[255, 0, 0, 255, 0, 100, 0, 128, 0, 0, 0, 0]);
        let (drawn, covers) = for_the_screen(picture).unwrap();
        assert_eq!(pixels(&drawn)[..4], [0, 0, 255, 255]);
        assert_eq!(pixels(&drawn)[4..8], [0, 199, 0, 128]);
        assert_eq!(pixels(&drawn)[8..], [0, 0, 0, 0]);
        assert!(!covers);
        let mut full = Pixmap::new(2, 2).unwrap();
        full.data_mut().fill(255);
        assert!(for_the_screen(full).unwrap().1);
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

    fn drawing(cx: &mut TestAppContext) -> Entity<Drawing> {
        let painter = Painter::new(Letters::new());
        cx.new(|cx| Drawing::new(painter, cx))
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
        let size = (40.0, 30.0);
        drawing.update(cx, |drawing, cx| {
            for zoom in [1.0, 2.0, 3.0, 4.0] {
                drawing.want(&sheet(40, 30), zoom, size, cx);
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
            drawing.update(cx, |drawing, cx| {
                drawing.want(&sheet, 1.0, (40.0, 30.0), cx)
            });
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
            drawing.update(cx, |drawing, cx| {
                drawing.want(&sheet, 1.0, (40.0, 30.0), cx);
            });
            cx.run_until_parked();
            let before = shown(cx);
            drawing.update(cx, |drawing, cx| {
                if waits {
                    drawing.want(&sheet, 2.0, (40.0, 30.0), cx);
                }
                drawing.use_painter(Painter::new(Letters::new()), cx);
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
