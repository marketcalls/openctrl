//! A computer for recordings that is made up as a whole: what is on the screen, the sounds, the keys, the clipboard and the folders. The
//! videos in it are real files, as the recorder of the system writes them.

use super::super::desk::Desk;
use super::*;
use crate::pictures::tests::desk::Room;
use openctrl_core::film::{Recording, With};
use openctrl_core::screen::{self, Signal};
use openctrl_desktop::film::{Devices, MadeUp, May, Preview, Recorder, There, Trouble};
use openctrl_desktop::keep::Where;
use openctrl_desktop::video::{self, Reader};
use openctrl_picture::Pixmap;
use std::any::Any;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub struct TestDesk {
    pub made_up: MadeUp,
    /// Of the last recording. It stops when somebody presses Esc twice.
    pub keys: Mutex<Option<Signal>>,
    /// The system does not let openctrl see them.
    pub has_no_keys: AtomicBool,
    /// What was put onto the clipboard, the last one at the end.
    pub copied: Mutex<Vec<PathBuf>>,
    pub places: Vec<PathBuf>,
    /// What the system was asked to allow.
    pub asked: Mutex<Vec<Source>>,
}

impl TestDesk {
    /// The first place is for videos.
    pub fn of(room: &Room) -> Arc<TestDesk> {
        let videos = room.desk.place("Videos");
        fs::create_dir_all(&videos).unwrap();
        TestDesk::with_places(vec![videos, room.desk.place("Screenshots")])
    }

    fn with_places(places: Vec<PathBuf>) -> Arc<TestDesk> {
        Arc::new(TestDesk {
            made_up: MadeUp::default(),
            keys: Mutex::default(),
            has_no_keys: AtomicBool::default(),
            copied: Mutex::default(),
            places,
            asked: Mutex::default(),
        })
    }

    /// As one start of openctrl has them.
    pub fn films(self: &Arc<Self>, store: &Arc<Store>) -> Films {
        Films::with(store.clone(), self.clone())
    }
}

impl Desk for TestDesk {
    fn record(
        &self,
        asker: Asker,
        record: &Record,
        rules: &Rules,
        among: &Path,
        signal: &Signal,
    ) -> Result<Recorder, Trouble> {
        let devices = Devices {
            microphone: None,
            camera: None,
        };
        self.made_up
            .record(asker, record, &devices, rules, among, signal)
    }

    fn stop_keys(&self, signal: &Signal) -> Option<Box<dyn Any>> {
        if self.has_no_keys.load(Ordering::Relaxed) {
            return None;
        }
        *self.keys.lock().unwrap() = Some(signal.clone());
        Some(Box::new(()))
    }

    fn there(&self) -> There {
        There {
            screen: May::Yes,
            voice: May::Yes,
            computer: May::Yes,
            camera: May::Yes,
            microphones: Vec::new(),
            cameras: Vec::new(),
        }
    }

    fn ask_for(&self, source: Source, answered: Box<dyn Fn() + Send>) {
        self.asked.lock().unwrap().push(source);
        answered();
    }

    /// Nobody hears it.
    fn player(&self, recording: &Recording, changes: &Changes) -> Result<Preview, Trouble> {
        Preview::open_silently(recording, changes)
    }

    fn places(&self) -> Vec<Where> {
        self.places.iter().cloned().map(Where::Path).collect()
    }

    fn copy_file(&self, file: &Path) -> Result<(), screen::Trouble> {
        assert!(file.is_file());
        self.copied.lock().unwrap().push(file.into());
        Ok(())
    }
}

/// A computer with openctrl on it. Everything of it is gone afterwards.
pub struct Studio {
    pub room: Room,
    pub desk: Arc<TestDesk>,
    pub store: Arc<Store>,
    pub films: Films,
    /// Where the sign would hear of each recording.
    pub sign: UnboundedReceiver<Arc<dyn RunningFilm>>,
}

impl Studio {
    pub fn new(name: &str) -> Studio {
        let room = Room::new(&format!("films-{name}"));
        let desk = TestDesk::of(&room);
        Studio::at(room, desk)
    }

    pub fn in_places(room: Room, places: Vec<PathBuf>) -> Studio {
        Studio::at(room, TestDesk::with_places(places))
    }

    fn at(room: Room, desk: Arc<TestDesk>) -> Studio {
        let store = Arc::new(room.store());
        let films = desk.films(&store);
        let sign = films.begun().unwrap();
        Studio {
            room,
            desk,
            store,
            films,
            sign,
        }
    }

    /// The same computer after openctrl was started again.
    pub fn again(self) -> Studio {
        let Studio { room, desk, .. } = self;
        Studio::in_places(room, desk.places.clone())
    }

    pub fn begin(&self, record: &Record) -> Arc<dyn RunningFilm> {
        let film = self.films.begin(Asker::Person, record, &Rules::default());
        film.unwrap_or_else(|why| panic!("{why}"))
    }

    /// A short video of the made-up window, which is in the library then.
    pub fn video(&self) -> Id {
        let film = self.begin(&notes());
        until("something is recorded", || {
            (film.state().length >= Millis(600)).then_some(())
        });
        film.stop();
        let Became::Kept { id, .. } = ended(&*film) else {
            panic!("{:?}", film.became());
        };
        id
    }

    pub fn entry_of(&self, id: &Id) -> openctrl_ui::Card {
        let cards = self.cards();
        cards.into_iter().find(|it| it.id == *id).unwrap()
    }

    pub fn cards(&self) -> Vec<openctrl_ui::Card> {
        use openctrl_ui::Pictures;
        self.store.search(&Default::default()).unwrap()
    }

    /// The names of the files there, sorted.
    pub fn files(&self, place: usize) -> Vec<String> {
        crate::pictures::tests::desk::names(&self.desk.places[place])
    }
}

/// The window of an app, without a countdown, and without the person.
pub fn notes() -> Record {
    Record {
        wait: Duration::ZERO,
        ..Record::of(What::App("Notes".into()))
    }
}

pub fn with_my_voice() -> Record {
    Record {
        with: With {
            my_voice: true,
            ..With::default()
        },
        ..notes()
    }
}

/// Some editions of Windows have no part for videos. Then this says so, and the test ends. Where the checks run it is an error, or all
/// of them would be green without a single video.
pub fn has_videos() -> bool {
    let no_video = std::env::current_exe().unwrap();
    let why = Reader::open(&no_video).err();
    let is_there = why != Some(video::Trouble::Missing);
    if !is_there {
        let is_needed = std::env::var_os("OPENCTRL_TESTS_NEED_VIDEO").is_some();
        assert!(!is_needed, "no video was tried");
        println!("NOT TRIED: {}", video::Trouble::Missing);
    }
    is_there
}

/// Waits for it. A computer that does the checks can be slow, so the limit only says that it never happens.
pub fn until<T>(what: &str, mut is_so: impl FnMut() -> Option<T>) -> T {
    const AT_MOST: Duration = Duration::from_secs(120);
    let began = Instant::now();
    loop {
        if let Some(it) = is_so() {
            return it;
        }
        assert!(began.elapsed() < AT_MOST, "not yet: {what}");
        thread::sleep(Duration::from_millis(5));
    }
}

pub fn ended(film: &dyn RunningFilm) -> Became {
    until("what came of the recording", || film.became())
}

pub fn made(saving: &dyn Saving) -> openctrl_ui::Made {
    until("what came of the file", || saving.result())
}

/// What one sees a moment after the beginning of a finished video.
pub fn picture_of(file: &Path) -> Pixmap {
    let reader = Reader::open(file).unwrap();
    let picture = reader.picture_at(Duration::from_millis(200));
    crate::pictures::videos::pixmap(&picture.unwrap()).unwrap()
}
