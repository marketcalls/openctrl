//! The usual way to the pictures: Windows gives a new one whenever something changes, from the graphics card.

use super::between::Bell;
use super::capture::{Capture, Content, Whose};
use super::draw::{Piece, Tile, tiles};
use super::graphics::{Card, Memory};
use super::system::stamp;
use super::target::{Drawn, Target};
use crate::windows::points::Area;
use crate::windows::system;
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_TIMEOUT, POINT};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONULL, MonitorFromPoint};
use windows::core::Result;

pub struct Quick {
    card: Card,
    parts: Vec<Part>,
}

/// A window, or what is wanted of a display.
struct Part {
    capture: Capture,
    /// What is wanted of a display, and a point on it. Nothing for a window, because all of it is wanted.
    tile: Option<(Tile, (i32, i32))>,
    /// When something came the last time, or when it was opened, by the clock of the system.
    arrived: Duration,
}

/// So long Windows may take for the first picture.
const FIRST: Duration = Duration::from_secs(3);
/// If nothing has come for so long, the last picture is the newest one. Shorter than the time for which the place of a hidden window
/// stays covered, see `veil.rs`.
const SETTLED: Duration = Duration::from_millis(400);

/// What is recorded of each display. Nothing if it is a window.
fn tiles_of(target: &Target, displays: &[Area]) -> Vec<Tile> {
    match target.window() {
        Some(_) => Vec::new(),
        None => tiles(target.area, displays),
    }
}

impl Quick {
    /// `displays` are where all of them are now.
    pub fn open(target: &Target, displays: &[Area], bell: &Arc<Bell>) -> Result<Quick> {
        let mut quick = Quick {
            card: Card::open()?,
            parts: Vec::new(),
        };
        if target.window().is_some() {
            quick.parts.push(quick.part(target, None, bell)?);
        }
        for tile in tiles_of(target, displays) {
            let middle = displays.get(tile.display).map(Area::middle);
            let part = Some((tile, middle.unwrap_or_default()));
            quick.parts.push(quick.part(target, part, bell)?);
        }
        Ok(quick)
    }

    /// For a display with what is wanted of it and a point on it.
    fn part(
        &self,
        target: &Target,
        tile: Option<(Tile, (i32, i32))>,
        bell: &Arc<Bell>,
    ) -> Result<Part> {
        let whose = match target.window() {
            Some(window) => Whose::Window(window),
            None => {
                let (x, y) = tile.map_or((i32::MIN, i32::MIN), |it| it.1);
                // SAFETY: only reads a state. Without a display there it gives none, and the next call an error.
                let display = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL) };
                Whose::Display(display)
            }
        };
        let capture = Capture::open(whose, &self.card, bell)?;
        if target.window().is_some() {
            target.between.show_others(capture.show_menus());
        }
        Ok(Part {
            capture,
            tile,
            arrived: stamp(),
        })
    }

    /// Whether something has changed since the last time.
    pub fn arrived(&mut self) -> bool {
        let mut has_arrived = false;
        for part in &mut self.parts {
            if part.capture.arrived() {
                part.arrived = stamp();
                has_arrived = true;
            }
        }
        has_arrived
    }

    /// Windows says that what is recorded is not there any more.
    pub fn is_closed(&self) -> bool {
        self.parts.iter().any(|it| it.capture.is_closed())
    }

    /// Whether the pictures are from after this moment, and none was left out after them. Then the screen still looks like this.
    pub fn is_sure(&self, stirred: Duration) -> bool {
        self.parts.iter().all(|it| it.capture.is_sure(stirred))
    }

    /// Begins anew where that is not so and nothing comes by itself, because a new beginning brings a picture of that moment. Until
    /// it is there, [`draw`](Quick::draw) gives nothing. An error if Windows gives no first picture.
    pub fn refresh(&mut self, target: &Target, bell: &Arc<Bell>, stirred: Duration) -> Result<()> {
        // Windows makes none of a minimized window.
        if target.window().is_some_and(system::is_minimized) {
            return Ok(());
        }
        for at in 0..self.parts.len() {
            let Part {
                capture,
                tile,
                arrived,
            } = &self.parts[at];
            let silence = stamp().saturating_sub(*arrived);
            let has_content = capture.in_memory().is_some() || capture.has_newer();
            if !has_content && silence > FIRST {
                return Err(ERROR_TIMEOUT.into());
            }
            // Before that moment is over, a new one would not be new enough either.
            let is_over = stamp() > stirred;
            if has_content && silence > SETTLED && is_over && !capture.is_sure(stirred) {
                self.parts[at] = self.part(target, *tile, bell)?;
            }
        }
        Ok(())
    }

    /// The newest picture. Nothing if a display has not given one yet.
    pub fn draw(&mut self, target: &Target) -> Result<Option<Drawn>> {
        for part in &mut self.parts {
            let wanted = part.tile.map(|it| it.0.from);
            part.capture.bring(&self.card, wanted)?;
        }
        let all = self.parts.iter().map(|it| it.capture.in_memory());
        let Some(all) = all.collect::<Option<Vec<(&Memory, Content)>>>() else {
            return Ok(None);
        };
        let opened = (all.iter()).map(|it| self.card.open_memory(it.0, it.1.part));
        let opened = opened.collect::<Result<Vec<_>>>()?;
        let pieces = opened.iter().zip(&self.parts).map(|(opened, part)| Piece {
            surface: opened.surface(),
            at: part.tile.map_or((0, 0), |it| it.0.at),
        });
        let pieces: Vec<Piece> = pieces.collect();
        let size = match (target.window(), &all[..]) {
            (Some(_), [(_, content)]) => (content.width, content.height),
            _ => {
                let side = |it: i32| it.unsigned_abs();
                (side(target.area.width()), side(target.area.height()))
            }
        };
        let stamps: Vec<Duration> = all.iter().map(|it| it.1.stamp).collect();
        Ok(Some(target.draw(&pieces, size, &stamps)))
    }
}
