//! A video without files, and an app that only remembers.

use crate::film::host::{Answer, LastPicture};
use crate::film::{Files, Frame, Host, HowLarge, Player, Read, Strip, StripNow, ToCut};
use openctrl_core::film::{
    Changes, Format, Kind, Millis, Part, Recorded, Size, Steps, Tracks, Use,
};
use std::cell::{Cell, RefCell};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// What the made-up player was told, for the test that gave it away.
#[derive(Clone, Default)]
pub struct Played(Arc<Mutex<Plays>>);

#[derive(Default)]
pub struct Plays {
    pub time: Millis,
    pub plays: bool,
    pub speed: f32,
    pub changes: Option<Changes>,
    /// How many of the player and its strip were closed.
    pub closed: usize,
}

impl Played {
    pub fn lock(&self) -> MutexGuard<'_, Plays> {
        self.0.lock().unwrap()
    }
}

/// 48 seconds of a window, with my voice and the sound of the computer.
fn recorded() -> Recorded {
    Recorded {
        kind: Kind::Window,
        app: "Browser".into(),
        title: "Our cabin".into(),
        began: [2027, 1, 1, 10, 42, 0],
        width: 1560,
        height: 1040,
        scale: 2.0,
        tracks: Tracks {
            voice: true,
            computer: true,
            ..Tracks::default()
        },
        length: Millis(48_000),
        ..Recorded::default()
    }
}

pub fn to_cut(name: &str, played: &Played) -> ToCut {
    let recorded = Arc::new(recorded());
    ToCut {
        name: name.into(),
        taken: recorded.began,
        changes: Changes::first(&recorded),
        steps: Steps::default(),
        player: Box::new(FakePlayer(played.clone(), recorded.length)),
        strip: Box::new(FakeStrip(played.clone())),
        recorded,
    }
}

struct FakePlayer(Played, Millis);

impl Player for FakePlayer {
    fn change(&mut self, changes: &Changes) {
        self.0.lock().changes = Some(changes.clone());
    }

    fn play(&mut self) {
        self.0.lock().plays = true;
    }

    fn pause(&mut self) {
        self.0.lock().plays = false;
    }

    fn plays(&self) -> bool {
        self.0.lock().plays
    }

    fn go_to(&mut self, time: Millis) {
        self.0.lock().time = time;
    }

    fn step_on(&mut self) {
        self.0.lock().time.0 += 40;
    }

    fn step_back(&mut self) {
        let mut plays = self.0.lock();
        plays.time.0 = plays.time.0.saturating_sub(40);
    }

    fn listen(&mut self, part: Part) {
        let mut plays = self.0.lock();
        (plays.time, plays.plays) = (part.from, true);
    }

    fn set_speed(&mut self, speed: f32) -> Result<(), String> {
        self.0.lock().speed = speed;
        Ok(())
    }

    fn time(&self) -> Millis {
        self.0.lock().time
    }

    /// As if nothing was cut out.
    fn finished(&self) -> (Millis, Millis) {
        (self.time(), self.1)
    }

    fn fit_into(&mut self, _: u32, _: u32) {}

    fn picture(&mut self) -> Option<Frame> {
        None
    }

    fn is_rough(&self) -> bool {
        false
    }

    fn until_next(&self) -> Option<Duration> {
        None
    }

    fn trouble(&self) -> Option<String> {
        None
    }

    fn close(self: Box<Self>) {
        self.0.lock().closed += 1;
    }
}

struct FakeStrip(Played);

impl Strip for FakeStrip {
    fn now(&self) -> Arc<StripNow> {
        Arc::default()
    }

    fn pictures(&self) -> usize {
        0
    }

    fn picture(&self, _: usize, _: &Changes) -> Option<Frame> {
        None
    }

    fn close(self: Box<Self>) {
        self.0.lock().closed += 1;
    }
}

#[derive(Default)]
pub struct FakeHost {
    pub kept: RefCell<Vec<(Changes, Steps)>>,
    pub used: RefCell<Vec<Use>>,
    pub pictures: RefCell<Vec<Millis>>,
    pub told: RefCell<Vec<String>>,
    pub closed: Cell<usize>,
}

impl Host for FakeHost {
    fn keep(&self, changes: Changes, steps: Steps) {
        self.kept.borrow_mut().push((changes, steps));
    }

    fn use_it(&self, what: Use, answer: Answer) {
        self.used.borrow_mut().push(what);
        let _ = answer.send(Ok(()));
    }

    fn as_picture(&self, at: Millis, answer: Answer) {
        self.pictures.borrow_mut().push(at);
        let _ = answer.send(Ok(()));
    }

    fn read(&self, _: Millis, _: Changes, answer: Read) {
        let _ = answer.send(Vec::new());
    }

    fn how_large(&self, _: Format, _: Size, answer: HowLarge) {
        let _ = answer.send("about 14 MB".into());
    }

    fn last_pictures(&self) -> Vec<LastPicture> {
        Vec::new()
    }

    fn open_picture(&self, _: u64) {}

    fn show_library(&self) {}

    fn take_another(&self) {}

    fn now(&self) -> [i32; 6] {
        [2027, 1, 1, 11, 0, 0]
    }

    fn tell(&self, words: &str) {
        self.told.borrow_mut().push(words.into());
    }

    fn closed(&self, files: Files) {
        self.closed.set(self.closed.get() + 1);
        files.close();
    }
}
