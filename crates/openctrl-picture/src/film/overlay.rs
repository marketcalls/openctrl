//! What lies over the picture of the screen.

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

    /// Black from here to there, without the last column and row. What lies beside the picture is passed over.
    fn black_out(&mut self, (left, top): (usize, usize), (right, bottom): (usize, usize)) {
        const BLACK: [u8; 4] = [0, 0, 0, 255];
        let (right, bottom) = (right.min(self.width), bottom.min(self.height));
        if left >= right {
            return;
        }
        let rows = self.pixels.chunks_exact_mut(self.width * 4);
        for row in rows.take(bottom).skip(top) {
            row[left * 4..right * 4].as_chunks_mut().0.fill(BLACK);
        }
    }
}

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

/// Two pixels of a video share a color, and a picture that was made smaller mixes its neighbors. So a hidden area is covered a pixel
/// further.
const BEYOND: f64 = 1.0;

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
        for area in changes.hidden_at(at) {
            let factor = |own: usize, recorded: u32| own as f64 / f64::from(recorded);
            let (across, down) = (
                factor(screen.width, self.size.0),
                factor(screen.height, self.size.1),
            );
            let first = |at: f32, factor: f64| (f64::from(at) * factor - BEYOND).floor();
            let last = |at: f32, factor: f64| (f64::from(at) * factor + BEYOND).ceil();
            let sides = [
                first(area.x, across),
                first(area.y, down),
                last(area.right(), across),
                last(area.bottom(), down),
            ];
            // Nobody knows where it is, such as in a recording whose text file was lost. Then nothing of the picture is shown.
            let [left, top, right, bottom] = match sides.iter().all(|it| it.is_finite()) {
                true => sides.map(|it| it.max(0.0) as usize),
                false => [0, 0, usize::MAX, usize::MAX],
            };
            screen.black_out((left, top), (right, bottom));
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
