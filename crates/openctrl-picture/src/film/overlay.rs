//! What lies over the picture of the screen.

use openctrl_core::editor::{Area, Color};
use openctrl_core::film::{Changes, Millis, Recorded, Trail};
use std::sync::Arc;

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
}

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
    trail: Arc<Trail>,
}

impl Overlay {
    pub fn new(recorded: &Recorded, trail: Arc<Trail>) -> Overlay {
        Overlay {
            size: (recorded.width, recorded.height),
            trail,
        }
    }

    /// Makes the finished picture of this moment out of the one that the recording shows then. `camera` is the picture of the camera
    /// at the same moment, if there is one. The picture can have any size.
    ///
    /// From the back to the front: the screen, what is hidden, the pointer with its clicks, and the camera. So nothing that was hidden
    /// can be seen through anything else. The pointer and the camera are not drawn yet.
    pub fn finish(
        &mut self,
        changes: &Changes,
        at: Millis,
        screen: &mut Canvas,
        _camera: Option<Still>,
    ) {
        // Without a size, as in a recording whose text file was lost, this is no number, and nothing of the picture is shown.
        let across = screen.width as f32 / self.size.0 as f32;
        let down = screen.height as f32 / self.size.1 as f32;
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

    /// When the finished picture changes the next time although the screen stays the same: because the pointer moves, or because
    /// something begins or ends to be hidden. Nothing if that never happens again.
    pub fn next_change(&self, changes: &Changes, after: Millis) -> Option<Millis> {
        let hidden = changes.hidden.iter();
        let borders = hidden.flat_map(|it| [it.during.from, it.during.to]);
        let pointer = changes.pointer.then(|| self.trail.next(after)).flatten();
        let all = borders.filter(|it| *it > after).chain(pointer);
        all.min()
    }
}
