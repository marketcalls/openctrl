//! What the pictures are taken of, and where it is at this moment.

use super::between::Between;
use super::draw::{Measure, Piece, draw, place_of};
use super::subject::handle;
use crate::film::source::Subject;
use crate::windows::points::Area;
use crate::windows::system;
use openctrl_core::screen::Place;
use openctrl_core::taking::Of;
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::HWND;

/// Stays the same for the whole recording.
pub struct Target {
    /// Without one, it is the area.
    window: Option<u64>,
    /// In pixels over all displays.
    pub area: Area,
    measure: Measure,
    pub between: Arc<Between>,
}

/// A picture before anybody knows its time in the recording.
pub struct Drawn {
    pub pixels: Vec<u8>,
    pub place: Place,
    /// When the last change in it happened, by the clock of the system.
    pub stamp: Duration,
}

impl Target {
    pub fn new(subject: &Subject, between: &Arc<Between>) -> Target {
        let area = between.area();
        let (wide, high) = (area.width().unsigned_abs(), area.height().unsigned_abs());
        Target {
            window: match subject.of {
                Of::Window(number) => Some(number),
                Of::Area(_) | Of::Screen => None,
            },
            area,
            measure: Measure::of(wide, high),
            between: between.clone(),
        }
    }

    pub fn window(&self) -> Option<HWND> {
        self.window.map(handle)
    }

    pub fn size(&self) -> (u32, u32) {
        self.measure.size
    }

    /// The top left corner of what the pictures show now.
    pub fn corner(&self) -> (i32, i32) {
        let window = self.window().and_then(system::seen);
        let area = window.unwrap_or(self.area);
        (area.left, area.top)
    }

    /// `content` is how large the window is now, or the area.
    pub fn draw(&self, pieces: &[Piece], content: (u32, u32), stamps: &[Duration]) -> Drawn {
        let shows = self.measure.shows(content.0, content.1);
        Drawn {
            pixels: draw(pieces, shows, self.size()),
            place: place_of(self.corner(), shows, self.between.scale()),
            stamp: stamps.iter().max().copied().unwrap_or_default(),
        }
    }
}
