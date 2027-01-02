//! The window of the test app that writes into each of its pictures when it was drawn (`openctrl-test-app --stage`), and how a test
//! reads that in a video. So nobody has to look whether a video is in step, and a test knows of each picture from when it is.

use super::PATIENCE;
use crate::film::mac::stamp;
use crate::mac::on_screen::program;
use crate::mac::system::{self, Listed};
use crate::video::{Picture, Reader};
use objc2_core_foundation::CGPoint;
use objc2_core_graphics::{CGEvent, CGWarpMouseCursorPosition};
use openctrl_core::film::Millis;
use openctrl_core::screen::Place;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// As in the test app: so many squares are in a row, and one of them has so many points.
const BITS: u32 = 24;
const SQUARE: f32 = 20.0;
/// From the lower right corner of the window to the middle of the other square, to the left and up.
const FROM_THE_CORNER: f32 = 70.0;
/// No title of a window is higher.
const HIGHEST_TITLE: u32 = 48;

pub const PLACE: Place = Place {
    x: 160.0,
    y: 90.0,
    width: 820.0,
    height: 560.0,
};

/// It ends with the test, also if that is ended from outside, because nobody can write to it then.
pub struct Stage {
    app: Child,
    lines: ChildStdin,
}

impl Stage {
    /// At its [`PLACE`], and in front.
    pub fn open(with: &[&str]) -> Stage {
        let mut stage = Stage::from(&program(), with);
        stage.goes_to(PLACE);
        stage
    }

    /// Over the whole first display, so that a video of it shows nothing that belongs to the person.
    pub fn everywhere(with: &[&str]) -> Stage {
        let stage = Stage::from(&program(), &[&["--everywhere"], with].concat());
        stage.window();
        thread::sleep(Duration::from_millis(700)); // the bar and the Dock take a moment to go
        stage
    }

    /// In one color, and another app for the rules, because a program without an app around it is known by its place.
    pub fn other_app(folder: &Path) -> Stage {
        let copy = folder.join("openctrl other app");
        if !copy.exists() {
            fs::copy(program(), &copy).unwrap();
        }
        Stage::from(&copy, &["--plain"])
    }

    fn from(program: &Path, with: &[&str]) -> Stage {
        let mut app = Command::new(program);
        app.arg("--stage").args(with);
        let mut app = app
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let lines = app.stdin.take().unwrap();
        Stage { app, lines }
    }

    pub fn pid(&self) -> u32 {
        self.app.id()
    }

    /// As soon as one sees it.
    pub fn window(&self) -> Listed {
        self.wait_for(|_| true)
    }

    fn wait_for(&self, is_it: impl Fn(&Listed) -> bool) -> Listed {
        let since = Instant::now();
        loop {
            let mut all = system::windows().into_iter();
            let window = all.find(|it| it.pid == self.pid() && it.layer == 0 && is_it(it));
            if let Some(window) = window {
                return window;
            }
            assert!(since.elapsed() < PATIENCE, "the stage is not there");
            thread::sleep(Duration::from_millis(20));
        }
    }

    /// See `stage.rs` of the test app.
    pub fn does(&mut self, line: &str) {
        writeln!(self.lines, "{line}").unwrap();
    }

    /// Waits until it is there.
    pub fn goes_to(&mut self, place: Place) {
        self.window();
        let Place {
            x,
            y,
            width,
            height,
        } = place;
        self.does(&format!("place {x} {y} {width} {height}"));
        self.wait_for(|it| it.place == place);
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = self.app.kill();
        let _ = self.app.wait();
    }
}

/// The time that the squares show, in thousandths of a second by the clock of the system. Nothing if there are none, or if they are out
/// of two pictures. `scale` is how many pixels a point of the window has, and the window begins in the corner of the picture.
pub fn drawn_at(picture: &Picture, scale: f32) -> Option<u64> {
    // Only the title is over them, and its height changes from one system to the next.
    (0..=HIGHEST_TITLE).find_map(|title| squares(picture, title as f32, scale))
}

fn squares(picture: &Picture, title: f32, scale: f32) -> Option<u64> {
    let mut time = 0;
    for bit in 0..BITS {
        let x = SQUARE * (bit as f32 + 1.5);
        let row = |row: f32| is_white(picture, x * scale, (title + SQUARE * row) * scale);
        let (one, other) = (row(1.5)?, row(2.5)?);
        if one == other {
            return None;
        }
        time |= u64::from(one) << bit;
    }
    Some(time)
}

/// Nothing if it is neither white nor black.
fn is_white(picture: &Picture, x: f32, y: f32) -> Option<bool> {
    match color(picture, x as u32, y as u32)? {
        it if it.iter().all(|it| *it > 200) => Some(true),
        it if it.iter().all(|it| *it < 55) => Some(false),
        _ => None,
    }
}

/// Blue, green and red of this pixel. Nothing if it is not in the picture.
pub fn color(picture: &Picture, x: u32, y: u32) -> Option<[u8; 3]> {
    let is_inside = x < picture.width && y < picture.height;
    let at = is_inside.then_some((y as usize * picture.width as usize + x as usize) * 4)?;
    Some([0, 1, 2].map(|it| picture.pixels[at + it]))
}

/// How many of a hundred pixels have the color of the other app. In the edge of a letter there may be a few of each.
pub fn of_the_other_app(picture: &Picture) -> f32 {
    let all = picture.pixels.as_chunks::<4>().0.iter();
    let is_it = |it: &&[u8; 4]| it[0] > 180 && it[1] < 90 && it[2] > 180;
    let count = all.step_by(7).filter(is_it).count();
    count as f32 * 700.0 / picture.pixels.len() as f32 * 4.0
}

/// What a test wants to know of each picture of a video, without having all of them in the memory.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub at: Duration,
    pub drawn: Option<u64>,
    pub other_app: f32,
    /// The square in the lower right corner is white, as long as it beeps.
    pub flashes: bool,
}

impl Seen {
    /// One of these scales has to fit.
    pub fn of(picture: &Picture, scales: &[f32]) -> Seen {
        let found = scales
            .iter()
            .find_map(|it| Some((drawn_at(picture, *it)?, *it)));
        let corner = (FROM_THE_CORNER * found.map_or(scales[0], |it| it.1)) as u32;
        let x = picture.width.saturating_sub(corner);
        let y = picture.height.saturating_sub(corner);
        Seen {
            at: picture.time,
            drawn: found.map(|it| it.0),
            other_app: of_the_other_app(picture),
            flashes: is_white(picture, x as f32, y as f32) == Some(true),
        }
    }
}

/// All pictures of this file. One of these scales has to fit.
pub fn seen(file: &Path, scales: &[f32]) -> Vec<Seen> {
    let reader = Reader::open(file).unwrap();
    let all = reader.pictures_from(Duration::ZERO, None).unwrap();
    all.map(|picture| Seen::of(&picture.unwrap(), scales))
        .collect()
}

/// How far the clock in the picture is before the time of the picture, for each that shows one.
pub fn apart(seen: &[Seen]) -> Vec<i64> {
    let all = seen.iter().filter_map(|it| Some((it.drawn?, it.at)));
    all.map(|(drawn, at)| drawn as i64 - at.as_millis() as i64)
        .collect()
}

/// The longest time in which one picture stood still.
pub fn longest(seen: &[Seen]) -> Duration {
    let pairs = seen.iter().zip(&seen[1..]);
    pairs.map(|(one, next)| next.at - one.at).max().unwrap()
}

/// What the squares show now.
pub fn now() -> u64 {
    stamp().as_millis() as u64 % (1 << BITS)
}

/// Puts the pointer somewhere, and back where the person had it when it is dropped.
pub struct Pointer(CGPoint);

impl Pointer {
    pub fn hold() -> Pointer {
        let event = CGEvent::new(None).unwrap();
        Pointer(CGEvent::location(Some(&event)))
    }

    /// In points of the screen. The recording hears of it some hundredths of a second later.
    pub fn goes_to(&self, x: f32, y: f32) {
        CGWarpMouseCursorPosition(CGPoint::new(x.into(), y.into()));
    }
}

impl Drop for Pointer {
    fn drop(&mut self) {
        CGWarpMouseCursorPosition(self.0);
    }
}

/// Thousandths of a second, for the files of a recording.
pub fn millis(time: Duration) -> Millis {
    time.into()
}
