//! Who may begin a recording, and one that is only numbers for everybody who tests something around it.

pub mod desk;
pub mod file;
mod making;
mod recording;

use super::*;
use desk::{Studio, ended, has_videos, notes};
use file::Making;
use openctrl_core::film::{During, End, Kind, Phase, State, What};
use openctrl_core::safety::ForAgent;
use openctrl_ui::{Became, Films as _};
use std::time::Instant;

/// One that runs until the test ends it.
pub struct Running {
    record: Record,
    /// Such as "stop" and "openctrl was meant".
    pub told: Mutex<Vec<String>>,
    /// From when to when they said each sentence that was told.
    pub times: Mutex<Vec<(Instant, Instant)>>,
    /// What the recorder says to the next word, see [`RunningFilm::said`].
    pub changes_something: bool,
    pub became: Mutex<Option<Became>>,
    unnoticed: Mutex<Option<Instant>>,
}

impl Running {
    pub fn new(record: Record) -> Running {
        Running {
            record,
            told: Mutex::default(),
            times: Mutex::default(),
            changes_something: true,
            became: Mutex::default(),
            unnoticed: Mutex::default(),
        }
    }

    pub fn with_my_voice() -> Running {
        Running::new(Record {
            with: desk::with_my_voice().with,
            ..Record::of(What::Screen)
        })
    }

    /// What it recorded was closed then, and nobody told the person.
    pub fn ends_by_itself(&self, at: Instant) {
        let length = Millis(48_000);
        let (id, end) = (Id::read("20270101-104200").unwrap(), End::Gone);
        *self.became.lock().unwrap() = Some(Became::Kept { id, length, end });
        self.set_unnoticed(Some(at));
    }

    fn tell(&self, what: impl Into<String>) {
        self.told.lock().unwrap().push(what.into());
    }

    fn was_said(&self, from: Instant, to: Instant) {
        assert!(from <= to);
        self.times.lock().unwrap().push((from, to));
    }

    /// All since the last time.
    pub fn told(&self) -> Vec<String> {
        std::mem::take(&mut *self.told.lock().unwrap())
    }
}

impl RunningFilm for Running {
    fn record(&self) -> &Record {
        &self.record
    }

    fn state(&self) -> State {
        State {
            phase: Phase::Records,
            ..State::new(Kind::Window, self.record.with, 0)
        }
    }

    fn said(&self, what: During, from: Instant, to: Instant) -> bool {
        self.was_said(from, to);
        self.tell(format!("{what:?}"));
        self.changes_something
    }

    fn own_command(&self, from: Instant, to: Instant) {
        self.was_said(from, to);
        self.tell("openctrl was meant");
    }

    fn pause(&self) {
        self.tell("pause");
    }

    fn go_on(&self) {
        self.tell("go on");
    }

    fn stop(&self) {
        self.tell("stop");
    }

    fn stops_with_escape(&self) -> bool {
        true
    }

    fn throw_away(&self) {
        self.tell("throw away");
    }

    fn mark(&self) {
        self.tell("mark");
    }

    fn set_rules(&self, rules: &Rules) {
        self.tell(format!("hide {}", rules.hidden.join(", ")));
    }

    fn became(&self) -> Option<Became> {
        self.became.lock().unwrap().clone()
    }

    fn unnoticed(&self) -> Option<Instant> {
        self.became()?;
        *self.unnoticed.lock().unwrap()
    }

    fn set_unnoticed(&self, since: Option<Instant>) {
        *self.unnoticed.lock().unwrap() = since;
    }
}

/// Begins everything that it is asked for, and writes it down.
#[derive(Default)]
pub struct Recorder {
    pub asked: Mutex<Vec<Record>>,
    /// From now on nothing begins, and this is why.
    pub fails: Mutex<Option<String>>,
    /// The one that began last, or that a test has put there.
    pub running: Mutex<Option<Arc<Running>>>,
    /// The file for another app.
    pub making: Mutex<Option<Arc<Making>>>,
}

/// Nobody waits for the sign here. The rest is for the windows.
impl openctrl_ui::Films for Recorder {
    fn begin(
        &self,
        asker: Asker,
        record: &Record,
        rules: &Rules,
    ) -> Result<Arc<dyn RunningFilm>, String> {
        assert!(asker == Asker::Person && rules.agent.is_none());
        if let Some(why) = &*self.fails.lock().unwrap() {
            return Err(why.clone());
        }
        self.asked.lock().unwrap().push(record.clone());
        let film = Arc::new(Running::new(record.clone()));
        *self.running.lock().unwrap() = Some(film.clone());
        Ok(film)
    }

    fn begun(&self) -> Option<UnboundedReceiver<Arc<dyn RunningFilm>>> {
        None
    }

    fn running(&self) -> Option<Arc<dyn RunningFilm>> {
        let running = self.running.lock().unwrap().clone();
        running.map(|film| film as Arc<dyn RunningFilm>)
    }

    fn there(&self) -> There {
        unreachable!()
    }

    fn ask_for(&self, _: Source, _: Box<dyn Fn() + Send>) {
        unreachable!()
    }

    fn open(&self, _: &Id) -> Result<ToCut, String> {
        unreachable!()
    }

    fn read(&self, _: &Id, _: &Changes, _: Millis) -> Result<Vec<Thing>, String> {
        unreachable!()
    }

    fn keep_changes(&self, _: &Id, _: &Changes, _: &Steps) -> Result<(), String> {
        unreachable!()
    }

    fn save(&self, _: &Id, _: &SaveFilm) -> Result<Arc<dyn Saving>, String> {
        unreachable!()
    }

    fn copy(&self, _: &Id) -> Result<Arc<dyn Saving>, String> {
        unreachable!()
    }

    fn for_an_app(&self, id: &Id) -> Result<Arc<dyn Saving>, String> {
        let making = self.making.lock().unwrap().clone().expect("a file");
        if let Some(why) = making.refused {
            return Err(why.into());
        }
        *making.of.lock().unwrap() = Some(id.clone());
        Ok(making)
    }

    fn how_large(&self, _: &Id, _: &SaveFilm) -> Result<String, String> {
        unreachable!()
    }

    fn as_picture(&self, _: &Id, _: Millis) -> Result<Id, String> {
        unreachable!()
    }

    fn unfinished(&self) -> Vec<Unfinished> {
        Vec::new()
    }

    fn ends(&self) {}
}

/// Why it does not.
fn refuses(films: &Films, asker: Asker, rules: &Rules) -> String {
    let begun = films.begin(asker, &notes(), rules);
    begun.err().expect("it must not begin")
}

#[test]
fn only_the_person_begins_a_recording() {
    let studio = Studio::new("who");
    let agent = Rules {
        agent: Some(ForAgent::default()),
        ..Rules::default()
    };
    for asker in [Asker::SavedTask, Asker::Ai, Asker::CodingAgent] {
        assert_eq!(refuses(&studio.films, asker, &Rules::default()), NOT_YOU);
    }
    assert_eq!(refuses(&studio.films, Asker::Person, &agent), NOT_YOU);
    assert!(!studio.desk.made_up.is_opened());
}

#[test]
fn nothing_records_without_a_sign() {
    let Studio {
        films, sign, desk, ..
    } = Studio::new("sign");
    assert!(films.begun().is_none(), "there is only one");
    drop(sign);
    assert_eq!(refuses(&films, Asker::Person, &Rules::default()), NO_SIGN);
    assert!(!desk.made_up.is_opened());
}

#[test]
fn only_one_records_at_a_time() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("only-one");
    let film = studio.begin(&notes());
    let person = || refuses(&studio.films, Asker::Person, &Rules::default());
    assert_eq!(person(), RECORDS_ALREADY);
    film.stop();
    ended(&*film);
    studio.begin(&notes()).stop();
}

/// Otherwise nobody would listen for "stop" while the bar is closed.
#[test]
fn the_ears_learn_that_one_has_begun() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("ears");
    let (tell, heard) = std::sync::mpsc::channel();
    let hears = move || tell.send(()).unwrap();
    studio.films.when_one_begins(hears);
    refuses(&studio.films, Asker::Ai, &Rules::default());
    assert!(heard.try_recv().is_err());
    let film = studio.begin(&notes());
    assert!(heard.try_recv().is_ok());
    assert!(studio.films.running().is_some(), "they ask for it at once");
    film.stop();
}

/// The window for cutting gets them from a thread in the background.
#[test]
fn what_the_window_gets_may_come_from_another_thread() {
    fn may<T: Send>() {}
    may::<film::Preview>();
    may::<film::Strip>();
    may::<film::Saving>();
    may::<film::Recorder>();
}
