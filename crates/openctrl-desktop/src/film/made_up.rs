//! Sources for tests, also for those of the app. Everything they give is made up, and nothing of the computer gets in.
#![allow(clippy::unwrap_used, clippy::panic, reason = "a test ends with them")]
#![cfg_attr(not(test), allow(dead_code, reason = "the app needs only some of it"))]

use super::pieces::{Frame, Piece, Pieces};
use super::source::{Eye, Lookout, Opened, RulesNow, Screen, Sources, Subject};
use super::{Devices, Recorder, Trouble};
use crate::video::Picture;
use crate::video::tone::tone;
use openctrl_core::film::{Asker, Button, Kept, Kind, Pointed, Record, Shape, Source, What};
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Place, Signal};
use openctrl_core::taking::Of;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

/// In pixels. The screen has half as many points.
pub const SIZE: (u32, u32) = (320, 240);
pub const PLACE: Place = Place {
    x: 100.0,
    y: 50.0,
    width: 160.0,
    height: 120.0,
};
pub const VOICE: f64 = 440.0;
pub const COMPUTER: f64 = 1_000.0;
const EACH: Duration = Duration::from_millis(33);
const STILL: Duration = Duration::from_millis(400);
const SOUND: Duration = Duration::from_millis(20);

/// What there is on the made-up computer.
#[derive(Clone, Default)]
pub struct MadeUp(Arc<World>);

#[derive(Default)]
struct World {
    hidden: Mutex<Hidden>,
    pieces: Mutex<Option<Pieces>>,
    /// The system leaves the hidden window out by itself, as a Mac does.
    leaves_out: AtomicBool,
    /// For so many looks the recorded window itself must not be seen.
    hides_itself: Mutex<u32>,
    /// Nothing changes by itself, so the system gives a picture only now and then.
    stands_still: AtomicBool,
    /// It shows something else, in another color.
    is_blue: AtomicBool,
    /// Nobody can say which windows are open.
    is_blind: AtomicBool,
    /// The browser does not say which page it shows.
    misses_a_page: AtomicBool,
    /// Somebody pulled the camera out.
    has_no_camera: Arc<AtomicBool>,
    /// How many of each are on.
    on: Mutex<Vec<Source>>,
    /// How many want the display to stay on.
    awake: Arc<()>,
    /// Where the pointer stands in the beginning, if nobody moves it.
    rests: Mutex<Option<(f32, f32)>>,
    /// Something happens that nobody thought of.
    breaks: AtomicBool,
    fails: Mutex<Option<(Source, Why)>>,
    /// What the sound of the computer has to go by.
    rules: Mutex<Option<RulesNow>>,
    room: Mutex<Option<u64>>,
}

type Why = fn(Source) -> Trouble;

/// The place of the hidden window now, and all its places since somebody looked the last time.
#[derive(Default)]
struct Hidden {
    place: Option<Place>,
    places: Vec<Place>,
}

pub const HIDDEN: u64 = 7;
/// The window that is recorded, if it is one.
const ITSELF: u64 = 3;
/// Its title while nobody may see it, or nobody knows whether they may.
pub const SECRET: &str = "Letter to the bank";
/// By which the person hides its app.
pub const ID: &str = "com.example.notes";

impl MadeUp {
    /// As [`Recorder::start`], with this instead of the computer.
    pub fn record(
        &self,
        asker: Asker,
        record: &Record,
        devices: &Devices,
        rules: &Rules,
        among: &Path,
        signal: &Signal,
    ) -> Result<Recorder, Trouble> {
        let sources = Arc::new(self.clone());
        Recorder::with(sources, asker, record, devices, rules, among, signal)
    }

    fn hidden(&self) -> MutexGuard<'_, Hidden> {
        self.0.hidden.lock().unwrap()
    }

    /// In points beside the corner of what is recorded. Nothing closes it.
    pub fn show_hidden(&self, at: Option<(f32, f32)>) {
        let place = at.map(|(x, y)| Place {
            x: PLACE.x + x,
            y: PLACE.y + y,
            width: 40.0,
            height: 30.0,
        });
        let mut hidden = self.hidden();
        hidden.places.extend(place);
        hidden.place = place;
    }

    /// As a browser that only says after some looks that its page may be seen, or never.
    pub fn hide_itself(&self, looks: u32) {
        *self.0.hides_itself.lock().unwrap() = looks;
    }

    pub fn pull_out_the_camera(&self) {
        self.0.has_no_camera.store(true, Ordering::Relaxed);
        self.give(Piece::Lost(Source::Camera, "It was unplugged".into()));
    }

    pub fn plug_in_the_camera(&self) {
        self.0.has_no_camera.store(false, Ordering::Relaxed);
    }

    /// Microphone and camera, if they are on.
    pub fn on(&self) -> Vec<Source> {
        let mut on = self.0.on.lock().unwrap().clone();
        on.sort_by_key(|it| *it == Source::Camera);
        on
    }

    /// The person does not let openctrl have it. For the tests of other crates, as the next one.
    #[cfg(feature = "test-support")]
    pub fn refuse(&self, source: Source) {
        *self.0.fails.lock().unwrap() = Some((source, Trouble::NotAllowed));
    }

    /// What is recorded goes away, such as a window that somebody closes.
    #[cfg(feature = "test-support")]
    pub fn close_what_is_recorded(&self) {
        self.give(Piece::Gone);
    }

    pub fn stays_awake(&self) -> bool {
        Arc::strong_count(&self.0.awake) > 1
    }

    fn turn_on(&self, source: Source) -> On {
        self.0.on.lock().unwrap().push(source);
        On(self.clone(), source)
    }

    /// The pointer stands still there, in points beside the corner of what is recorded. So its source speaks only once, and then each
    /// time that this is called.
    pub fn rest_pointer(&self, x: f32, y: f32) {
        let (x, y) = (PLACE.x + x, PLACE.y + y);
        *self.0.rests.lock().unwrap() = Some((x, y));
        let pieces = self.0.pieces.lock().unwrap();
        if let Some(pieces) = &*pieces {
            pieces.give(stands(pieces, (x, y)));
        }
    }

    /// For one picture, what is recorded lies so much further to the right.
    pub fn move_for_a_moment(&self, points: f32) {
        let pieces = self.0.pieces.lock().unwrap();
        let pieces = pieces.as_ref().unwrap();
        let now = pieces.clock().now();
        pieces.give(Piece::Screen(Frame {
            picture: self.draw(now, None),
            drawn: now,
            place: Place {
                x: PLACE.x + points,
                ..PLACE
            },
            without: Vec::new(),
        }));
    }

    /// Whether anything of the computer was opened.
    pub fn is_opened(&self) -> bool {
        self.0.pieces.lock().unwrap().is_some()
    }

    /// From the beginning on.
    pub fn stand_still(&self) {
        self.0.stands_still.store(true, Ordering::Relaxed);
    }

    /// Blue instead of green, or green again.
    pub fn turn_blue(&self, is_blue: bool) {
        self.0.is_blue.store(is_blue, Ordering::Relaxed);
    }

    pub fn leave_out(&self) {
        self.0.leaves_out.store(true, Ordering::Relaxed);
    }

    pub fn be_blind(&self, is_blind: bool) {
        self.0.is_blind.store(is_blind, Ordering::Relaxed);
    }

    pub fn miss_a_page(&self) {
        self.0.misses_a_page.store(true, Ordering::Relaxed);
    }

    pub fn break_down(&self) {
        self.0.breaks.store(true, Ordering::Relaxed);
    }

    /// Cannot be opened.
    pub(super) fn without(self, source: Source, why: Why) -> MadeUp {
        *self.0.fails.lock().unwrap() = Some((source, why));
        self
    }

    /// Nothing if nobody listens to the computer.
    pub fn rules(&self) -> Option<Rules> {
        self.0.rules.lock().unwrap().as_ref().map(|now| now())
    }

    pub fn set_room(&self, bytes: u64) {
        *self.0.room.lock().unwrap() = Some(bytes);
    }

    /// As a source that breaks while it records.
    pub(super) fn give(&self, piece: Piece) {
        let pieces = self.0.pieces.lock().unwrap();
        pieces.as_ref().unwrap().give(piece);
    }

    fn draw(&self, time: Duration, hidden: Option<Place>) -> Picture {
        let (width, height) = SIZE;
        let usual = match self.0.is_blue.load(Ordering::Relaxed) {
            true => [200, 0, 0, 255],
            false => [0, 200, 0, 255],
        };
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let (x, y) = (PLACE.x + x as f32 / 2.0, PLACE.y + y as f32 / 2.0);
                let color = match hidden.is_some_and(|it| it.has(x, y)) {
                    true => [0, 0, 255, 255],
                    false => usual,
                };
                pixels.extend(color);
            }
        }
        Picture {
            time,
            width,
            height,
            pixels,
        }
    }

    fn open(&self, source: Source) -> Result<(), Trouble> {
        match *self.0.fails.lock().unwrap() {
            Some((it, why)) if it == source => Err(why(source)),
            _ => Ok(()),
        }
    }
}

fn stands(pieces: &Pieces, (x, y): (f32, f32)) -> Piece {
    Piece::Pointer {
        at: pieces.clock().now(),
        x,
        y,
        what: Pointed::Moved(Shape::Hand),
    }
}

/// Until it is dropped.
struct On(MadeUp, Source);

impl Drop for On {
    fn drop(&mut self) {
        let mut on = self.0.0.on.lock().unwrap();
        let at = on.iter().position(|it| *it == self.1);
        at.map(|it| on.remove(it));
    }
}

/// Runs until it is dropped.
struct Running(Arc<AtomicBool>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Does this again and again, with the time by the clock at which each round begins. A slow computer has longer rounds.
fn again(
    pieces: &Pieces,
    each: Duration,
    mut work: impl FnMut(&Pieces, Duration, Duration) + Send + 'static,
) -> Running {
    let is_over = Arc::new(AtomicBool::new(false));
    let (ends, pieces) = (is_over.clone(), pieces.clone());
    thread::spawn(move || {
        let mut from = pieces.clock().now();
        while !ends.load(Ordering::Relaxed) {
            thread::sleep(each);
            let to = pieces.clock().now();
            work(&pieces, from, to);
            from = to;
        }
    });
    Running(is_over)
}

impl Sources for MadeUp {
    fn subject(&self, what: &What) -> Result<Subject, Trouble> {
        self.open(Source::Screen)?;
        Ok(Subject {
            of: match what {
                What::Front | What::App(_) | What::Window(_) => Of::Window(ITSELF),
                What::Area(_) => Of::Area(PLACE),
                _ => Of::Screen,
            },
            kind: match what {
                What::Front | What::App(_) | What::Window(_) => Kind::Window,
                What::Area(_) => Kind::Area,
                _ => Kind::Screen,
            },
            app: openctrl_core::screen::Running {
                name: "Notes".into(),
                id: ID.into(),
                pid: 30,
            },
            title: self.title(ITSELF).unwrap(),
            place: PLACE,
            width: SIZE.0,
            height: SIZE.1,
            rate: 30,
        })
    }

    fn title(&self, _: u64) -> Option<String> {
        let is_hidden = *self.0.hides_itself.lock().unwrap() > 0;
        let is_hidden = is_hidden || self.0.is_blind.load(Ordering::Relaxed);
        Some(if is_hidden { SECRET } else { "Plan" }.into())
    }

    /// Green, and the hidden window is red.
    fn screen(&self, _: &Subject, pieces: &Pieces) -> Result<Box<dyn Screen>, Trouble> {
        *self.0.pieces.lock().unwrap() = Some(pieces.clone());
        let without = Arc::new(Mutex::new(Vec::new()));
        let (world, left_out) = (self.clone(), without.clone());
        let each = match self.0.stands_still.load(Ordering::Relaxed) {
            true => STILL,
            false => EACH,
        };
        let running = again(pieces, each, move |pieces, _, _| {
            let without: Vec<u64> = left_out.lock().unwrap().clone();
            let hidden = world.hidden();
            let time = pieces.clock().now();
            let seen = hidden.place.filter(|_| !without.contains(&HIDDEN));
            drop(hidden);
            let picture = world.draw(time, seen);
            pieces.give(Piece::Screen(Frame {
                picture,
                drawn: time,
                place: PLACE,
                without,
            }));
        });
        Ok(Box::new(MadeUpScreen {
            _running: running,
            without,
            can_leave_out: self.0.leaves_out.load(Ordering::Relaxed),
        }))
    }

    fn lookout(&self, _: &Subject) -> Result<Box<dyn Lookout>, Trouble> {
        Ok(Box::new(MadeUpLookout(self.clone())))
    }

    fn voice(&self, _: Option<&str>, pieces: &Pieces) -> Result<Opened, Trouble> {
        self.open(Source::Voice)?;
        *self.0.pieces.lock().unwrap() = Some(pieces.clone());
        let running = again(pieces, SOUND, |pieces, from, to| {
            pieces.give(Piece::Voice(tone(VOICE, 1, from, to - from)));
        });
        Ok(Box::new((running, self.turn_on(Source::Voice))))
    }

    fn computer(&self, pieces: &Pieces, rules: RulesNow) -> Result<Opened, Trouble> {
        self.open(Source::Computer)?;
        *self.0.rules.lock().unwrap() = Some(rules);
        *self.0.pieces.lock().unwrap() = Some(pieces.clone());
        Ok(Box::new(again(pieces, SOUND, |pieces, from, to| {
            pieces.give(Piece::Computer(tone(COMPUTER, 2, from, to - from)));
        })))
    }

    /// All blue.
    fn camera(&self, _: Option<&str>, pieces: &Pieces) -> Result<Eye, Trouble> {
        self.open(Source::Camera)?;
        let (width, height) = (128, 96);
        let is_gone = self.0.has_no_camera.clone();
        if is_gone.load(Ordering::Relaxed) {
            return Err(Trouble::Missing(Source::Camera));
        }
        let running = again(pieces, EACH, move |pieces, _, time| {
            if is_gone.load(Ordering::Relaxed) {
                return;
            }
            pieces.give(Piece::Camera(Picture {
                time,
                width,
                height,
                pixels: [200, 0, 0, 255].repeat((width * height) as usize),
            }));
        });
        Ok(Eye {
            opened: Box::new((running, self.turn_on(Source::Camera))),
            width,
            height,
        })
    }

    /// Goes to and fro through the middle and beyond the left edge, and presses all the time.
    fn pointer(&self, pieces: &Pieces) -> Result<Opened, Trouble> {
        self.open(Source::Pointer)?;
        if let Some(place) = *self.0.rests.lock().unwrap() {
            pieces.give(stands(pieces, place));
            return Ok(Box::new(()));
        }
        let mut count = 0;
        Ok(Box::new(again(pieces, EACH, move |pieces, _, at| {
            count += 1;
            let x = PLACE.x - 20.0 + (count % 10) as f32 * 10.0;
            let what = match count % 10 {
                5 => Pointed::Pressed(Button::Left),
                6 => Pointed::Released(Button::Left),
                _ => Pointed::Moved(Shape::Arrow),
            };
            let y = PLACE.y + 60.0;
            pieces.give(Piece::Pointer { at, x, y, what });
        })))
    }

    fn watch(&self, _: &Pieces) -> Result<Opened, Trouble> {
        Ok(Box::new(()))
    }

    fn stay_awake(&self) -> Opened {
        Box::new(self.0.awake.clone())
    }

    fn room(&self, _: &Path) -> Option<u64> {
        assert!(!self.0.breaks.load(Ordering::Relaxed), "meant to happen");
        let room = *self.0.room.lock().unwrap();
        Some(room.unwrap_or(100 << 30))
    }
}

struct MadeUpScreen {
    _running: Running,
    without: Arc<Mutex<Vec<u64>>>,
    can_leave_out: bool,
}

impl Screen for MadeUpScreen {
    fn leave_out(&mut self, windows: &[u64]) {
        if self.can_leave_out {
            *self.without.lock().unwrap() = windows.to_vec();
        }
    }
}

struct MadeUpLookout(MadeUp);

impl Lookout for MadeUpLookout {
    fn look(&mut self, _: &Rules) -> Result<Vec<Kept>, Trouble> {
        if self.0.0.is_blind.load(Ordering::Relaxed) {
            return Err(Trouble::Failed("nobody answers".into()));
        }
        let mut looks = self.0.0.hides_itself.lock().unwrap();
        if *looks > 0 {
            *looks -= 1;
            return Ok(vec![Kept {
                number: ITSELF,
                seen: vec![PLACE],
                is_doubtful: false,
            }]);
        }
        let mut hidden = self.0.hidden();
        let mut seen = std::mem::take(&mut hidden.places);
        // Where it stands still is known from before.
        hidden.places = hidden.place.into_iter().collect();
        seen.dedup();
        Ok(match seen.is_empty() {
            true => Vec::new(),
            false => vec![Kept {
                number: HIDDEN,
                seen,
                is_doubtful: false,
            }],
        })
    }

    fn misses_a_page(&self) -> bool {
        self.0.0.misses_a_page.load(Ordering::Relaxed)
    }
}
