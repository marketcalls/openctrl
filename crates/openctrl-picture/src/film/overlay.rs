//! What lies over the picture of the screen.

mod camera;
mod pointer;
#[cfg(test)]
mod tests;

use crate::file::jpeg;
use crate::pixels::resized;
use camera::Frame;
use openctrl_core::editor::{Area, Color};
use openctrl_core::film::{Changes, Millis, Part, Recorded, Trail};
use pointer::Pointer;
use std::sync::Arc;
use tiny_skia::{Pixmap, PixmapMut};

/// The picture that is changed: blue, green, red and one byte that is not used, row by row from the top and without gaps.
pub struct Canvas<'a> {
    width: usize,
    height: usize,
    pixels: &'a mut [u8],
}

impl<'a> Canvas<'a> {
    /// Nothing if there are not as many bytes as the size says.
    pub fn new(width: u32, height: u32, pixels: &'a mut [u8]) -> Option<Canvas<'a>> {
        is_whole(width, height, pixels).then_some(Canvas {
            width: width as usize,
            height: height as usize,
            pixels,
        })
    }

    /// Fills an area with one color, in pixels of this picture: every pixel that shows a hair of it, and the one beside that, because
    /// two pixels of a video share a color and a picture that was made smaller mixes its neighbors. What lies beside the picture is
    /// passed over. If the area is no place at all, the whole picture is filled, because this is how something is hidden.
    pub fn paint(&mut self, area: Area, color: Color) {
        let sides = [area.x, area.y, area.right(), area.bottom()];
        let [left, top, right, bottom] = match sides.iter().all(|it| it.is_finite()) {
            true => [
                (sides[0] - BEYOND).floor(),
                (sides[1] - BEYOND).floor(),
                (sides[2] + BEYOND).ceil(),
                (sides[3] + BEYOND).ceil(),
            ]
            // Less than nothing becomes 0.
            .map(|it| it as usize),
            false => [0, 0, usize::MAX, usize::MAX],
        };
        let (right, bottom) = (right.min(self.width), bottom.min(self.height));
        if left >= right {
            return;
        }
        let Color(red, green, blue) = color;
        let rows = self.pixels.chunks_exact_mut(self.width * 4);
        for row in rows.take(bottom).skip(top) {
            let pixels = row[left * 4..right * 4].as_chunks_mut().0;
            pixels.fill([blue, green, red, 255]);
        }
    }

    /// To draw on it. Red and blue have changed places, and the byte that is not used is how much can be seen of a pixel. Nobody
    /// looks at that one: a color lies over the one before in the same way, whatever it says.
    fn as_pixels(&mut self) -> Option<PixmapMut<'_>> {
        PixmapMut::from_bytes(self.pixels, self.width as u32, self.height as u32)
    }

    /// As a small picture for the library, in JPEG.
    pub fn small(&self) -> Option<Vec<u8>> {
        let (width, height) = (self.width as u32, self.height as u32);
        let mut picture = Pixmap::new(width, height)?;
        let pixels = picture.data_mut().as_chunks_mut::<4>().0;
        for (new, [blue, green, red, _]) in pixels.iter_mut().zip(self.pixels.as_chunks::<4>().0) {
            *new = [*red, *green, *blue, 255];
        }
        let part = (SMALL as f32 / width.max(height) as f32).min(1.0);
        let side = |it: u32| ((it as f32 * part).round() as u32).max(1);
        jpeg(&resized(&picture, side(width), side(height))?, 80, 1.0)
    }
}

/// The longer side of a small picture.
const SMALL: u32 = 640;

const BEYOND: f32 = 1.0;

/// A picture of the camera, with the same kind of pixels.
#[derive(Clone, Copy)]
pub struct Still<'a> {
    pub width: u32,
    pub height: u32,
    pub pixels: &'a [u8],
}

impl<'a> Still<'a> {
    /// Nothing if there are not as many bytes as the size says.
    pub fn new(width: u32, height: u32, pixels: &'a [u8]) -> Option<Still<'a>> {
        is_whole(width, height, pixels).then_some(Still {
            width,
            height,
            pixels,
        })
    }
}

fn is_whole(width: u32, height: u32, pixels: &[u8]) -> bool {
    let bytes = u64::from(width) * u64::from(height) * 4;
    bytes > 0 && bytes == pixels.len() as u64
}

const BLACK: Color = Color(0, 0, 0);

/// Draws everything that is kept beside the video.
pub struct Overlay {
    /// Of the recording. All places are in its pixels, also if the picture is smaller.
    size: (u32, u32),
    /// Pixels of the recording for one point of the screen.
    scale: f32,
    pointer: Pointer,
    camera: Option<Frame>,
    /// Where the camera gave no pictures. The one before is an old one.
    without_camera: Vec<Part>,
}

impl Overlay {
    pub fn new(recorded: &Recorded, trail: Arc<Trail>) -> Overlay {
        Overlay {
            size: (recorded.width, recorded.height),
            scale: match recorded.scale {
                scale if scale.is_finite() && scale > 0.0 => scale,
                _ => 1.0,
            },
            pointer: Pointer::new(trail),
            camera: None,
            without_camera: recorded.without_camera.to_vec(),
        }
    }

    /// No picture of the camera has to be larger than this for a finished picture of this size.
    pub fn camera_at_most(width: u32, height: u32) -> (u32, u32) {
        camera::at_most(width, height)
    }

    /// Makes the finished picture of this moment out of the one that the recording shows then. `camera` is the picture of the camera
    /// at the same moment, if there is one. The picture can have any size.
    ///
    /// From the back to the front: the screen, the camera, the pointer with its clicks, and what is hidden. So an area that is hidden
    /// is black, whatever was in it: the pointer shows what somebody did there, and the camera can show what should not be seen.
    pub fn finish(
        &mut self,
        changes: &Changes,
        at: Millis,
        screen: &mut Canvas,
        camera: Option<Still>,
    ) {
        let is_old = self.without_camera.iter().any(|it| it.has(at));
        if let Some(still) = camera.filter(|_| changes.camera.is_on && !is_old) {
            self.camera = Frame::fitting(self.camera.take(), changes.camera, &still, screen);
            if let Some(frame) = &self.camera {
                frame.draw(&still, screen);
            }
        }
        let (across, down) = self.smaller(screen);
        if changes.pointer && across.is_finite() && down.is_finite() {
            let point = self.scale * across.min(down);
            self.pointer.draw(at, across, down, point, screen);
        }
        self.cover(changes, at, screen);
    }

    /// How many pixels of this picture one of the recording is, to the right and down. Without a size, as in a recording whose text
    /// file was lost, this is no number, and nothing of the picture is shown.
    fn smaller(&self, screen: &Canvas) -> (f32, f32) {
        let across = screen.width as f32 / self.size.0 as f32;
        (across, screen.height as f32 / self.size.1 as f32)
    }

    /// Only makes black what is hidden at this moment. Whoever knows that a finished picture is seen a little longer says this for that
    /// moment, too.
    pub fn cover(&self, changes: &Changes, at: Millis, screen: &mut Canvas) {
        let (across, down) = self.smaller(screen);
        for area in changes.hidden_at(at) {
            let here = Area {
                x: area.x * across,
                y: area.y * down,
                width: area.width * across,
                height: area.height * down,
            };
            screen.paint(here, BLACK);
        }
    }

    /// When the finished picture changes the next time although the screen stays the same: because the pointer moves, a ring fades,
    /// something begins or ends to be hidden, or the camera is not there any more. Nothing if that never happens again. Who has pictures of the camera knows when the next
    /// one of them comes.
    pub fn next_change(&self, changes: &Changes, after: Millis) -> Option<Millis> {
        let borders = changes.borders_of_hidden();
        let without = self.without_camera.iter().flat_map(|it| [it.from, it.to]);
        let borders = borders.chain(without.filter(|_| changes.camera.is_on));
        let pointer = changes.pointer.then(|| self.pointer.next_change(after));
        let all = borders.filter(|it| *it > after).chain(pointer.flatten());
        all.min()
    }
}
