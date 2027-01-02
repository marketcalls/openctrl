//! A video without files, and an app that only remembers.

use crate::film::host::{Answer, LastPicture};
use crate::film::{Files, Frame, Host, HowLarge, Player, Read, Strip, StripNow, ToCut};
use image::RgbaImage;
use image::imageops::{FilterType, resize};
use openctrl_core::editor::Area;
use openctrl_core::film::{
    Changes, Format, Kind, Millis, Part, Recorded, Size, Steps, Tracks, Use,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Thirty pictures a second.
const ONE_PICTURE: u64 = 33;

/// What the made-up player was told, for the test that gave it away.
#[derive(Clone, Default)]
pub struct Played(Arc<Mutex<Plays>>);

#[derive(Default)]
pub struct Plays {
    pub time: Millis,
    pub plays: bool,
    pub speed: f32,
    pub changes: Option<Changes>,
    /// How often it was told of a change.
    pub changed: usize,
    /// How many of the player and its strip were closed.
    pub closed: usize,
    /// How one picture looks, with blue in the place of red. Nothing if the test does not need any.
    pub ground: Option<Arc<RgbaImage>>,
    /// The ground in the sizes that were asked for, because making it smaller takes longer than everything else.
    sizes: HashMap<(u32, u32), Arc<RgbaImage>>,
    pub fits: Option<(u32, u32)>,
    /// How many pictures were asked for, also if there was no new one.
    pub asked: usize,
    /// Something is new since the last picture.
    is_new: bool,
    pub listens: Option<Part>,
    pub trouble: Option<String>,
    pub strip: Arc<StripNow>,
    /// So many small pictures there are, and which were asked for.
    pub small: usize,
    pub small_asked: Vec<usize>,
}

impl Played {
    pub fn lock(&self) -> MutexGuard<'_, Plays> {
        self.0.lock().unwrap()
    }
}

impl Plays {
    /// As large as it fits.
    fn ground_in(&mut self, fits: (u32, u32)) -> Option<Arc<RgbaImage>> {
        let ground = self.ground.clone()?;
        let made = self.sizes.entry(fits).or_insert_with(|| {
            let own = (ground.width() as f32, ground.height() as f32);
            let zoom = (fits.0 as f32 / own.0).min(fits.1 as f32 / own.1);
            let side = |it: f32| ((it * zoom).round() as u32).max(1);
            match zoom == 1.0 {
                true => ground.clone(),
                false => {
                    let smaller = resize(&*ground, side(own.0), side(own.1), FilterType::Triangle);
                    Arc::new(smaller)
                }
            }
        });
        Some(made.clone())
    }
}

/// With black over everything that is hidden then.
fn frame(ground: &RgbaImage, hidden: Vec<Area>, of: u32) -> Frame {
    let mut picture = ground.clone();
    let zoom = picture.width() as f32 / of as f32;
    let (width, height) = picture.dimensions();
    for area in hidden {
        let to = |it: f32, most: u32| ((it * zoom).round() as u32).min(most);
        for y in to(area.y, height)..to(area.bottom(), height) {
            for x in to(area.x, width)..to(area.right(), width) {
                picture.put_pixel(x, y, image::Rgba([0, 0, 0, 255]));
            }
        }
    }
    Frame {
        width,
        height,
        pixels: picture.into_raw(),
    }
}

/// 48 seconds of a window, with my voice and the sound of the computer.
pub fn recorded() -> Recorded {
    Recorded {
        kind: Kind::Window,
        app: "Browser".into(),
        title: "Our cabin".into(),
        began: [2027, 1, 1, 10, 42, 0],
        width: 1560,
        height: 956,
        scale: 2.0,
        tracks: Tracks {
            voice: true,
            computer: true,
            pointer: true,
            camera: true,
        },
        length: Millis(48_000),
        ..Recorded::default()
    }
}

pub fn to_cut(name: &str, played: &Played) -> ToCut {
    let recorded = recorded();
    let changes = Changes::first(&recorded);
    cut_before(name, recorded, changes, played)
}

/// One that somebody has changed already.
pub fn cut_before(name: &str, recorded: Recorded, changes: Changes, played: &Played) -> ToCut {
    let recorded = Arc::new(recorded);
    played.lock().changes = Some(changes.clone());
    ToCut {
        name: name.into(),
        taken: recorded.began,
        changes,
        steps: Steps::default(),
        player: Box::new(FakePlayer(played.clone(), recorded.clone())),
        strip: Box::new(FakeStrip(played.clone(), recorded.clone())),
        recorded,
    }
}

struct FakePlayer(Played, Arc<Recorded>);

impl FakePlayer {
    /// In something that is cut out, it is the place where the cut is.
    fn jump(&self, to: Millis) {
        let mut plays = self.0.lock();
        let changes = plays.changes.clone().unwrap_or_default();
        let cuts = changes.cuts(&self.1);
        plays.time = cuts.in_file(cuts.seen_at(to.into())).into();
        plays.is_new = true;
    }
}

impl Player for FakePlayer {
    fn change(&mut self, changes: &Changes) {
        let mut plays = self.0.lock();
        plays.changes = Some(changes.clone());
        plays.changed += 1;
        plays.is_new = true;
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
        self.jump(time);
    }

    fn step_on(&mut self) {
        self.pause();
        self.jump(Millis(self.time().0 + ONE_PICTURE));
    }

    fn step_back(&mut self) {
        self.pause();
        self.jump(Millis(self.time().0.saturating_sub(ONE_PICTURE)));
    }

    fn listen(&mut self, part: Part) {
        let mut plays = self.0.lock();
        (plays.time, plays.plays, plays.listens) = (part.from, true, Some(part));
    }

    fn set_speed(&mut self, speed: f32) -> Result<(), String> {
        self.0.lock().speed = speed;
        Ok(())
    }

    fn time(&self) -> Millis {
        self.0.lock().time
    }

    fn finished(&self) -> (Millis, Millis) {
        let plays = self.0.lock();
        let cuts = plays.changes.clone().unwrap_or_default().cuts(&self.1);
        (cuts.seen_at(plays.time.into()).into(), cuts.length().into())
    }

    fn fit_into(&mut self, width: u32, height: u32) {
        let mut plays = self.0.lock();
        plays.fits = Some((width, height));
        plays.is_new = true;
    }

    fn picture(&mut self) -> Option<Frame> {
        let mut plays = self.0.lock();
        plays.asked += 1;
        let is_new = std::mem::take(&mut plays.is_new) || plays.plays;
        let fits = plays.fits?;
        let ground = plays.ground_in(fits)?;
        let changes = plays.changes.clone().unwrap_or_default();
        let hidden = changes.hidden.iter();
        let hidden = hidden.filter_map(|it| it.area_at(plays.time)).collect();
        is_new.then(|| frame(&ground, hidden, self.1.width))
    }

    fn is_rough(&self) -> bool {
        false
    }

    fn until_next(&self) -> Option<Duration> {
        self.plays().then_some(Duration::from_millis(ONE_PICTURE))
    }

    fn trouble(&self) -> Option<String> {
        self.0.lock().trouble.clone()
    }

    fn close(self: Box<Self>) {
        self.0.lock().closed += 1;
    }
}

struct FakeStrip(Played, Arc<Recorded>);

impl Strip for FakeStrip {
    fn now(&self) -> Arc<StripNow> {
        self.0.lock().strip.clone()
    }

    fn pictures(&self) -> usize {
        self.0.lock().small
    }

    fn picture(&self, index: usize, changes: &Changes) -> Option<Frame> {
        let mut plays = self.0.lock();
        plays.small_asked.push(index);
        let ground = plays.ground_in((160, 100))?;
        let each = self.1.length.0 / plays.small as u64;
        let during = Part::between(
            Millis(index as u64 * each),
            Millis((index as u64 + 1) * each),
        );
        let hidden = changes
            .hidden
            .iter()
            .filter(|it| it.during.from < during.to && during.from < it.during.to);
        let hidden = hidden.filter_map(|it| it.area_at(it.during.from)).collect();
        Some(frame(&ground, hidden, self.1.width))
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
    /// For what somebody wanted to know how large it will be.
    pub sizes: RefCell<Vec<(Format, Size)>>,
    /// Which moments were read, to find what the person calls by its name.
    pub reads: RefCell<Vec<Millis>>,
    pub last: RefCell<Vec<LastPicture>>,
    /// Such as "library" and "open 3".
    pub went: RefCell<Vec<String>>,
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

    fn read(&self, at: Millis, _: Changes, answer: Read) {
        self.reads.borrow_mut().push(at);
        let _ = answer.send(Vec::new());
    }

    fn how_large(&self, format: Format, size: Size, answer: HowLarge) {
        self.sizes.borrow_mut().push((format, size));
        let _ = answer.send("about 14 MB".into());
    }

    fn last_pictures(&self) -> Vec<LastPicture> {
        self.last.borrow().clone()
    }

    fn open_picture(&self, number: u64) {
        self.went.borrow_mut().push(format!("open {number}"));
    }

    fn show_library(&self) {
        self.went.borrow_mut().push("library".into());
    }

    fn take_another(&self) {
        self.went.borrow_mut().push("take".into());
    }

    fn now(&self) -> [i32; 6] {
        [2027, 1, 2, 11, 0, 0]
    }

    fn tell(&self, words: &str) {
        self.told.borrow_mut().push(words.into());
    }

    fn closed(&self, files: Files) {
        self.closed.set(self.closed.get() + 1);
        files.close();
    }
}
