//! Recordings and videos that are only numbers, for everybody who tests something around the studio. It writes down what it was asked
//! for.

use crate::film::ToCut;
use crate::film::tests::{Played, to_cut};
use crate::studio::{Became, Films, Made, May, RunningFilm, SaveFilm, Saving, There, Unfinished};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use openctrl_core::album::Id;
use openctrl_core::film::{
    Asker, Changes, During, Kind, Millis, Phase, Record, Source, State, Steps, What,
};
use openctrl_core::safety::Rules;
use openctrl_picture::Thing;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Default)]
pub struct FakeFilms {
    sign: Mutex<Option<UnboundedSender<Arc<dyn RunningFilm>>>>,
    running: Mutex<Option<Arc<FakeFilm>>>,
    /// Such as "save" and "keep", in the order in which it was asked.
    pub did: Mutex<Vec<String>>,
    /// What the window for cutting does with the player that it got.
    pub played: Played,
    /// What is being made now. It goes on until the test ends it.
    pub saving: Mutex<Option<Arc<FakeSaving>>>,
    /// Which video it is, and how.
    pub saved: Mutex<Vec<(Id, SaveFilm)>>,
    /// What can go wrong goes wrong, and this is why.
    pub fails: Mutex<Option<String>>,
    /// What stands in each picture of every video, and of which moments somebody wanted to know it.
    pub things: Mutex<Vec<Thing>>,
    /// The one that is made before it gets onto the clipboard.
    file: Mutex<Option<Arc<FakeSaving>>>,
    pub file_waits: AtomicBool,
    /// Everything can be read, but nothing more can be written down.
    pub is_full: AtomicBool,
    pub read: Mutex<Vec<Millis>>,
    pub unfinished: Mutex<Vec<Unfinished>>,
    /// What can be recorded. Without this it is everything but the camera.
    pub there: Mutex<Option<There>>,
    /// What the system asks the person for now. It waits until the test [`answers`](FakeFilms::answers).
    asked: Mutex<Vec<(Source, Answered)>>,
}

type Answered = Box<dyn Fn() + Send>;

/// Without a camera.
pub fn there() -> There {
    There {
        screen: May::Yes,
        voice: May::Yes,
        computer: May::Yes,
        camera: May::No("No camera is connected".into()),
    }
}

impl FakeFilms {
    pub fn file_is_there(&self) {
        let file = self.file.lock().unwrap();
        *file.as_ref().unwrap().0.lock().unwrap() = Some(Made::Done(Ok(String::new())));
    }

    /// As if the engine had begun one for the person.
    pub fn records(&self, record: Record) -> Arc<FakeFilm> {
        let rules = Rules::default();
        self.begin(Asker::Person, &record, &rules).unwrap();
        self.running.lock().unwrap().clone().unwrap()
    }

    /// As if the person had answered what the system asked them for. Returns what that was.
    pub fn answers(&self, there: There) -> Vec<Source> {
        *self.there.lock().unwrap() = Some(there);
        let asked = std::mem::take(&mut *self.asked.lock().unwrap());
        let answered = asked.into_iter().map(|(source, answered)| {
            answered();
            source
        });
        answered.collect()
    }

    fn does(&self, what: &str) -> Result<(), String> {
        self.did.lock().unwrap().push(what.into());
        match &*self.fails.lock().unwrap() {
            Some(why) => Err(why.clone()),
            None => Ok(()),
        }
    }

    fn makes(&self, what: &str) -> Result<Arc<dyn Saving>, String> {
        self.does(what)?;
        let saving = Arc::new(FakeSaving::default());
        *self.saving.lock().unwrap() = Some(saving.clone());
        Ok(saving)
    }
}

impl Films for FakeFilms {
    fn begin(
        &self,
        asker: Asker,
        record: &Record,
        _: &Rules,
    ) -> Result<Arc<dyn RunningFilm>, String> {
        assert_eq!(asker, Asker::Person);
        self.does("begin")?;
        let film = Arc::new(FakeFilm {
            record: record.clone(),
            state: Mutex::new(State {
                phase: Phase::Records,
                ..State::new(Kind::Window, record.with, 0)
            }),
            told: Mutex::default(),
            became: Mutex::default(),
            unnoticed: Mutex::default(),
            has_no_keys: AtomicBool::default(),
        });
        let sign = self.sign.lock().unwrap();
        let sign = sign.as_ref().ok_or("nobody shows the sign")?;
        sign.unbounded_send(film.clone())
            .map_err(|_| "nobody shows the sign")?;
        *self.running.lock().unwrap() = Some(film.clone());
        Ok(film)
    }

    fn begun(&self) -> Option<UnboundedReceiver<Arc<dyn RunningFilm>>> {
        let (sign, begun) = unbounded();
        let before = self.sign.lock().unwrap().replace(sign);
        before.is_none().then_some(begun)
    }

    fn running(&self) -> Option<Arc<dyn RunningFilm>> {
        let running = self.running.lock().unwrap().clone();
        running.map(|film| film as Arc<dyn RunningFilm>)
    }

    fn there(&self) -> There {
        self.there.lock().unwrap().clone().unwrap_or_else(there)
    }

    fn ask_for(&self, source: Source, answered: Answered) {
        self.asked.lock().unwrap().push((source, answered));
    }

    fn open(&self, id: &Id) -> Result<ToCut, String> {
        self.does(&format!("open {}", id))?;
        Ok(to_cut("Our cabin", &self.played))
    }

    /// The window asks for that whenever it stands still, so it is not in `did`.
    fn read(&self, _: &Id, _: &Changes, at: Millis) -> Result<Vec<Thing>, String> {
        self.read.lock().unwrap().push(at);
        match &*self.fails.lock().unwrap() {
            Some(why) => Err(why.clone()),
            None => Ok(self.things.lock().unwrap().clone()),
        }
    }

    fn keep_changes(&self, _: &Id, changes: &Changes, _: &Steps) -> Result<(), String> {
        self.does(&format!("keep {} cuts", changes.cuts.len()))?;
        match self.is_full.load(Ordering::Relaxed) {
            true => Err("The disk is full.".into()),
            false => Ok(()),
        }
    }

    fn save(&self, id: &Id, how: &SaveFilm) -> Result<Arc<dyn Saving>, String> {
        let saving = self.makes("save")?;
        self.saved.lock().unwrap().push((id.clone(), how.clone()));
        Ok(saving)
    }

    fn copy(&self, _: &Id) -> Result<Arc<dyn Saving>, String> {
        self.makes("copy")
    }

    /// It is there at once, unless a test wants to see what happens meanwhile.
    fn for_an_app(&self, _: &Id) -> Result<Arc<dyn Saving>, String> {
        if let Some(why) = &*self.fails.lock().unwrap() {
            return Err(why.clone());
        }
        let saving = Arc::new(FakeSaving::default());
        *self.file.lock().unwrap() = Some(saving.clone());
        if !self.file_waits.load(Ordering::Relaxed) {
            self.file_is_there();
        }
        Ok(saving)
    }

    fn how_large(&self, _: &Id, _: &SaveFilm) -> Result<String, String> {
        Ok("about 14 MB".into())
    }

    fn as_picture(&self, id: &Id, _: Millis) -> Result<Id, String> {
        self.does("picture").map(|()| id.clone())
    }

    fn unfinished(&self) -> Vec<Unfinished> {
        std::mem::take(&mut *self.unfinished.lock().unwrap())
    }

    fn ends(&self) {
        let _ = self.does("end");
    }
}

pub struct FakeFilm {
    record: Record,
    pub state: Mutex<State>,
    pub told: Mutex<Vec<During>>,
    pub became: Mutex<Option<Became>>,
    /// As it was set last.
    pub unnoticed: Mutex<Option<Instant>>,
    /// The system does not let openctrl see the keys.
    pub has_no_keys: AtomicBool,
}

impl FakeFilm {
    fn tell(&self, what: During) {
        self.told.lock().unwrap().push(what);
    }
}

impl RunningFilm for FakeFilm {
    fn record(&self) -> &Record {
        &self.record
    }

    fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    fn said(&self, what: During, _: Instant, _: Instant) -> bool {
        self.tell(what);
        true
    }

    fn own_command(&self, _: Instant, _: Instant) {}

    fn pause(&self) {
        self.tell(During::Pause);
    }

    fn go_on(&self) {
        self.tell(During::GoOn);
    }

    fn stop(&self) {
        self.tell(During::Stop);
    }

    fn stops_with_escape(&self) -> bool {
        !self.has_no_keys.load(Ordering::SeqCst)
    }

    fn throw_away(&self) {
        self.tell(During::ThrowAway);
    }

    fn mark(&self) {
        self.tell(During::Mark);
    }

    fn set_rules(&self, _: &Rules) {}

    fn became(&self) -> Option<Became> {
        self.became.lock().unwrap().clone()
    }

    fn unnoticed(&self) -> Option<Instant> {
        *self.unnoticed.lock().unwrap()
    }

    fn set_unnoticed(&self, since: Option<Instant>) {
        *self.unnoticed.lock().unwrap() = since;
    }
}

/// What came of it, and how far it is.
#[derive(Default)]
pub struct FakeSaving(pub Mutex<Option<Made>>, pub Mutex<f32>);

impl Saving for FakeSaving {
    fn progress(&self) -> f32 {
        *self.1.lock().unwrap()
    }

    fn stop(&self) {
        *self.0.lock().unwrap() = Some(Made::Stopped);
    }

    fn result(&self) -> Option<Made> {
        self.0.lock().unwrap().clone()
    }
}

/// The window in front, as most people record it.
pub fn usual() -> Record {
    Record::of(What::Front)
}
