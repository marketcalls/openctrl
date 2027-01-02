//! Takes the pictures of the screen, one thread for each recording. It asks for each of them by itself, because the thread on which
//! Windows announces them belongs to Windows and must not wait.
//!
//! What can go wrong is tried again: a graphics card can be reset, and a display can get another size in the middle of a game. If it
//! does not get better, the slow way takes over, and only if that gives nothing either, the recording ends.

use super::between::{Bell, Between, Running};
use super::corners::{Corner, Corners};
use super::draw::tiles;
use super::pace::{Next, Pace};
use super::quick::Quick;
use super::target::{Drawn, Target};
use super::{capture, slow, subject, system::stamp};
use crate::film::Trouble;
use crate::film::pieces::{Frame, Piece, Pieces};
use crate::film::source::{Screen, Subject};
use crate::microphone::prepare;
use crate::video::Picture;
use crate::windows::points::Area;
use crate::windows::system;
use openctrl_core::film::Source;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

/// So long Windows may take for the first picture.
const PATIENCE: Duration = Duration::from_secs(20);
/// A window that moves gives no new picture, and the pointer has to stay where it is on it.
const MOVES: Duration = Duration::from_millis(50);
/// So often it looks whether what is recorded is still there.
const CHECKS: Duration = Duration::from_millis(250);
/// A window that is not to be seen for so long was closed, also if its app only put it away.
const PUT_AWAY: Duration = Duration::from_secs(3);
/// So often in a row the quick way may fail while it records, and in the beginning.
const TRIES: u32 = 4;
const FIRST_TRIES: u32 = 1;
/// So many pictures in a row the slow way may miss.
const MISSES: u32 = 40;
const BETWEEN_TRIES: Duration = Duration::from_millis(400);

const NO_PICTURES: &str = "Windows gives openctrl no pictures of this";

/// Returns when the first picture is there.
pub fn open(
    subject: &Subject,
    between: &Arc<Between>,
    pieces: &Pieces,
) -> Result<Box<dyn Screen>, Trouble> {
    let bell = Arc::new(Bell::default());
    let running = Running(bell.clone());
    let (target, pieces) = (Target::new(subject, between), pieces.clone());
    let window = target.window();
    let (began, has_begun) = channel();
    let work = move || {
        system::count_in_pixels();
        prepare();
        Film {
            target,
            pieces,
            bell,
            pace: Pace::new(subject::RATE),
            failures: 0,
            misses: 0,
            has_picture: false,
            corner: None,
            corners: Corners::default(),
            displays: displays(),
            next_check: Duration::ZERO,
            in_sight: stamp(),
        }
        .run(&began);
    };
    let thread = thread::Builder::new().name("recording screen".into());
    thread
        .spawn(work)
        .map_err(|why| Trouble::Failed(why.to_string()))?;
    match has_begun.recv_timeout(PATIENCE) {
        Ok(()) => Ok(Box::new(Films(running))),
        // It was closed a moment ago.
        Err(_) if window.is_some_and(|it| !system::exists(it)) => {
            Err(Trouble::Missing(Source::Screen))
        }
        Err(_) => Err(Trouble::Failed(NO_PICTURES.into())),
    }
}

/// Until it is dropped.
struct Films(#[expect(dead_code, reason = "it ends the thread")] Running);

impl Screen for Films {
    /// Windows can leave out only the windows of openctrl, and it does that from the first look on. All others are painted over.
    fn leave_out(&mut self, _windows: &[u64]) {}
}

fn displays() -> Vec<Area> {
    system::monitors().iter().map(|it| it.area).collect()
}

enum Way {
    Quick(Quick),
    Slow,
}

struct Film {
    target: Target,
    pieces: Pieces,
    bell: Arc<Bell>,
    pace: Pace,
    failures: u32,
    misses: u32,
    has_picture: bool,
    /// Where the window was in the last picture that was given on. Nothing if Windows has given a newer one.
    corner: Option<Corner>,
    corners: Corners,
    /// Where all of them are, as far as it is known.
    displays: Vec<Area>,
    next_check: Duration,
    /// When the window was seen the last time.
    in_sight: Duration,
}

/// Why it does not go on.
enum End {
    /// Nobody wants any more pictures.
    Over,
    Gone,
    Lost(String),
}

impl Film {
    /// Says it once as soon as there is a picture.
    fn run(mut self, began: &Sender<()>) {
        let mut way = self.begin();
        let end = loop {
            if self.bell.is_over() {
                break End::Over;
            }
            if let Some(end) = self.check(&mut way) {
                break end;
            }
            let had_picture = self.has_picture;
            if let Err(why) = self.step(&mut way)
                && let Some(end) = self.again(&mut way, &why)
            {
                break end;
            }
            if self.has_picture && !had_picture {
                let _ = began.send(()); // whoever waited may have given up, and then the bell ends it
            }
        };
        match end {
            End::Over => {}
            End::Gone => self.pieces.give(Piece::Gone),
            End::Lost(why) => self.pieces.give(Piece::Lost(Source::Screen, why)),
        }
    }

    /// The quick way if this Windows has it.
    fn begin(&mut self) -> Way {
        if !capture::is_there() {
            return self.take_it_slowly();
        }
        match Quick::open(&self.target, &self.displays, &self.bell) {
            Ok(quick) => Way::Quick(quick),
            Err(_) => self.take_it_slowly(),
        }
    }

    fn take_it_slowly(&mut self) -> Way {
        self.target.between.show_others(false);
        self.pace = Pace::after(&self.pace, slow::RATE);
        let why = slow::WHY.into();
        self.pieces.give(Piece::Note(Source::Screen, why));
        Way::Slow
    }

    /// After something went wrong. Waits a little, because a graphics card needs a moment to come back.
    fn again(&mut self, way: &mut Way, why: &str) -> Option<End> {
        // The old way goes first. Windows still draws for it, and ends all of openctrl if it finds no card for that any more.
        *way = Way::Slow;
        self.failures += 1;
        if self.misses >= MISSES {
            return Some(End::Lost(format!("{NO_PICTURES}: {why}")));
        }
        let most = if self.has_picture { TRIES } else { FIRST_TRIES };
        if self.failures > most {
            *way = self.take_it_slowly();
            return None;
        }
        thread::sleep(BETWEEN_TRIES);
        self.corner = None;
        match Quick::open(&self.target, &self.displays, &self.bell) {
            Ok(quick) => {
                *way = Way::Quick(quick);
                None
            }
            Err(why) => self.again(way, &why.message()),
        }
    }

    /// Whether there is still something to record.
    fn check(&mut self, way: &mut Way) -> Option<End> {
        let now = stamp();
        let is_closed = matches!(way, Way::Quick(quick) if quick.is_closed());
        if now < self.next_check && !is_closed {
            return None;
        }
        self.next_check = now + CHECKS;
        if let Some(window) = self.target.window() {
            if !system::exists(window) || is_closed {
                return Some(End::Gone);
            }
            // Windows shows a copy of it instead while its app does not answer, and that can end again.
            if system::is_visible(window) || system::is_hung(window) {
                self.in_sight = now;
            }
            return (now.saturating_sub(self.in_sight) > PUT_AWAY).then_some(End::Gone);
        }
        let now = displays();
        let has_changed = now != self.displays;
        self.displays = now;
        if has_changed && tiles(self.target.area, &self.displays).is_empty() {
            return Some(End::Gone);
        }
        // The slow way takes the screen as it is.
        if matches!(way, Way::Slow) || !has_changed && !is_closed {
            return None;
        }
        self.again(way, "the displays have changed")
    }

    /// One turn: waits, or gives a picture on.
    fn step(&mut self, way: &mut Way) -> Result<(), String> {
        match way {
            Way::Quick(quick) => self.quick_step(quick),
            Way::Slow => self.slow_step(),
        }
    }

    fn quick_step(&mut self, quick: &mut Quick) -> Result<(), String> {
        let words = |why: windows::core::Error| why.message();
        if quick.arrived() {
            self.corner = None;
        }
        // A hidden window may have moved since the last picture.
        let stirred = self.target.between.stirred();
        let refreshed = quick.refresh(&self.target, &self.bell, stirred);
        refreshed.map_err(words)?;
        let corner = self.look_where_it_is();
        // Pictures of a window that moves are new ones as well, because they show another part of the screen.
        let is_new = self.corner != Some(corner);
        match self.pace.next(stamp(), is_new) {
            Next::Picture => {
                // If a window has only moved, its picture is the old one at another place.
                let is_again = self.corner.is_some();
                if is_again && !quick.is_sure(stirred) {
                    self.corner = Some(corner);
                } else if let Some(drawn) = quick.draw(&self.target).map_err(words)? {
                    self.failures = 0;
                    self.give(drawn, is_again);
                }
            }
            Next::Again => {
                if quick.is_sure(stirred)
                    && let Some(drawn) = quick.draw(&self.target).map_err(words)?
                {
                    self.give(drawn, true);
                }
            }
            Next::Wait(time) => {
                let is_window = self.target.window().is_some();
                let most = if is_window { MOVES } else { CHECKS };
                self.bell.wait(time.min(most));
            }
        }
        Ok(())
    }

    fn look_where_it_is(&mut self) -> Corner {
        let corner = self.target.corner();
        self.corners.read(stamp(), corner);
        corner
    }

    fn slow_step(&mut self) -> Result<(), String> {
        self.look_where_it_is();
        match self.pace.next(stamp(), true) {
            Next::Wait(time) => self.bell.wait(time),
            Next::Picture | Next::Again => match slow::draw(&self.target) {
                Some(drawn) => {
                    self.misses = 0;
                    self.give(drawn, false);
                }
                // A minimized window gives none, and it may come back.
                None if self.target.window().is_some_and(system::is_minimized) => {}
                None => {
                    self.misses += 1;
                    if self.misses >= MISSES {
                        return Err("the screen cannot be copied".into());
                    }
                }
            },
        }
        Ok(())
    }

    /// `is_again` if nothing has changed since the last one.
    fn give(&mut self, drawn: Drawn, is_again: bool) {
        let now = stamp();
        let time = match is_again {
            true => self.pace.time_again(now),
            false => self.pace.time(drawn.stamp, now),
        };
        // It can be from before a movement, and what has to be covered in it is found by its place.
        let moment = if is_again { time } else { drawn.stamp };
        let corner = self.corners.at(moment);
        let corner = corner.unwrap_or_else(|| self.target.corner());
        self.corner = Some(corner);
        let place = self.target.place(&drawn, corner);
        let (width, height) = self.target.size();
        self.has_picture = true;
        // What is from before the recording is wanted by nobody.
        if let Some(time) = self.pieces.clock().of_system(time) {
            self.pieces.give(Piece::Screen(Frame {
                picture: Picture {
                    time,
                    width,
                    height,
                    pixels: drawn.pixels,
                },
                // After every change of something hidden Windows draws a new one, see `Between::stirred`.
                drawn: time,
                place,
                // Only the windows of openctrl are left out, and nobody asks for those.
                without: Vec::new(),
            }));
        }
    }
}
