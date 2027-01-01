//! The way from the sources to the worker. Whoever gives something never waits, because the threads of the system must not.

use super::clock::Clock;
use crate::video::{Picture, Sound};
use openctrl_core::editor::{Area, Color};
use openctrl_core::film::{Check, Pointed, Source};
use openctrl_core::screen::Place;
use openctrl_picture::film::Canvas;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// Something that was recorded. All times are those of the [`Clock`].
pub(super) enum Piece {
    Screen(Frame),
    /// One channel.
    Voice(Sound),
    /// Two channels.
    Computer(Sound),
    Camera(Picture),
    /// In points of the screen.
    Pointer {
        at: Duration,
        x: f32,
        y: f32,
        what: Pointed,
    },
    /// Somebody has looked at the windows. Nothing if they wanted to and could not.
    Looked(Option<Check>),
    /// The window was closed, or the display is not connected any more. The recording ends, and what came before is good.
    Gone,
    /// Something about this one is not as usual, but it goes on. In words for the person.
    Note(Source, String),
    /// This one does not go on, and why, in words for the person. Without the screen the recording ends, and without anything else it
    /// goes on.
    Lost(Source, String),
    /// One that was lost is there again. In words for the person.
    Back(Source, String),
}

/// A picture of the screen.
pub(super) struct Frame {
    /// Its time is when the screen looked like this, and not when the picture arrived.
    pub picture: Picture,
    /// When the system drew it. That is earlier if nothing has changed since and the same picture comes again.
    pub drawn: Duration,
    /// The part of the screen that the whole picture shows, in points. A window that moves takes it along. If a window became smaller
    /// and the rest of the picture is empty, the empty part counts as well.
    pub place: Place,
    /// The windows that the system left out in exactly this picture.
    pub without: Vec<u64>,
}

/// What lies over a window that is kept out.
pub(super) const COVER: Color = Color(128, 128, 128);

impl Frame {
    /// The picture, with these parts of the screen painted over. Nothing if its size makes no sense.
    pub fn covered(self, parts: &[Place]) -> Option<Picture> {
        let Frame {
            mut picture, place, ..
        } = self;
        let (width, height) = (picture.width, picture.height);
        let mut canvas = Canvas::new(width, height, &mut picture.pixels)?;
        // A place that nobody knows is no number here, and then everything is painted over.
        let (across, down) = (width as f32 / place.width, height as f32 / place.height);
        for part in parts {
            let area = Area {
                x: (part.x - place.x) * across,
                y: (part.y - place.y) * down,
                width: part.width * across,
                height: part.height * down,
            };
            canvas.paint(area, COVER);
        }
        Some(picture)
    }
}

/// So many pictures of each kind wait at most. Each can take 30 MB.
const PICTURES: usize = 4;

/// Clones belong together.
#[derive(Clone)]
pub(super) struct Pieces(Arc<Line>);

struct Line {
    clock: Clock,
    waiting: Mutex<Waiting>,
    came: Condvar,
}

#[derive(Default)]
struct Waiting {
    pieces: VecDeque<Piece>,
    left_out: u64,
}

impl Pieces {
    pub fn new(clock: Clock) -> Pieces {
        Pieces(Arc::new(Line {
            clock,
            waiting: Mutex::default(),
            came: Condvar::new(),
        }))
    }

    /// For the times of everything that is given.
    pub fn clock(&self) -> Clock {
        self.0.clock
    }

    fn lock(&self) -> MutexGuard<'_, Waiting> {
        let waiting = self.0.waiting.lock();
        waiting.unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns at once. If the worker is too slow, the oldest picture of this kind goes, and never a sound.
    pub fn give(&self, piece: Piece) {
        let is_same: fn(&Piece) -> bool = match piece {
            Piece::Screen(_) => |it| matches!(it, Piece::Screen(_)),
            Piece::Camera(_) => |it| matches!(it, Piece::Camera(_)),
            _ => |_| false,
        };
        let mut waiting = self.lock();
        let same = waiting.pieces.iter().filter(|it| is_same(it)).count();
        if same >= PICTURES {
            let oldest = waiting.pieces.iter().position(is_same);
            oldest.and_then(|it| waiting.pieces.remove(it));
            waiting.left_out += 1;
        }
        waiting.pieces.push_back(piece);
        drop(waiting);
        self.0.came.notify_all();
    }

    /// Waits for the next one, but not longer than this.
    pub fn next(&self, limit: Duration) -> Option<Piece> {
        let waits = |waiting: &mut Waiting| waiting.pieces.is_empty();
        let waiting = self.0.came.wait_timeout_while(self.lock(), limit, waits);
        let mut waiting = waiting.unwrap_or_else(PoisonError::into_inner).0;
        waiting.pieces.pop_front()
    }

    /// How many pictures nobody had time for.
    pub fn left_out(&self) -> u64 {
        self.lock().left_out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(number: u64) -> Picture {
        Picture {
            time: Duration::from_millis(number),
            width: 1,
            height: 1,
            pixels: vec![0; 4],
        }
    }

    #[test]
    fn a_worker_that_is_too_slow_loses_pictures_and_no_sound() {
        let pieces = Pieces::new(Clock::start());
        for number in 0..10 {
            pieces.give(Piece::Camera(picture(number)));
            let sound = Sound {
                time: Duration::from_millis(number),
                samples: vec![0.0],
            };
            pieces.give(Piece::Voice(sound));
        }
        assert_eq!(pieces.left_out(), 6);
        let (mut sounds, mut pictures) = (Vec::new(), Vec::new());
        while let Some(piece) = pieces.next(Duration::ZERO) {
            match piece {
                Piece::Voice(sound) => sounds.push(sound.time.as_millis()),
                Piece::Camera(picture) => pictures.push(picture.time.as_millis()),
                _ => panic!("nobody gave anything else"),
            }
        }
        assert_eq!(sounds, (0..10).collect::<Vec<_>>());
        assert_eq!(pictures, [6, 7, 8, 9]);
    }
}
