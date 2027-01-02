//! The same for videos of the screen: with the real recorder, the real files, the ears and every window. Only what is recorded is made up,
//! and nobody hears the player. A recorder needs as long as it records, so each of these takes some seconds.

mod slides;

use super::*;
use crate::films::tests::desk::{TestDesk, has_videos, picture_of};
use crate::voice::tests::{Next, World};
use crate::voice::wake::Waited;
use crate::voice::wake::tests::wait_in;
use openctrl_core::editor::Area;
use openctrl_core::film::{Millis, Phase, Source, What};
use openctrl_core::hold::{Cancel, Change};
use openctrl_core::screen::Signal;
use openctrl_desktop::video::Reader;
use openctrl_ui::{Films, RunningFilm};
use std::time::Instant;

/// What is recorded has this color everywhere.
const GREEN: [u8; 3] = [0, 200, 0];
/// Where the mail address stands, in pixels of the recording.
const ADDRESS: Place = Place {
    x: 40.0,
    y: 40.0,
    width: 200.0,
    height: 40.0,
};

/// In points, as the system finds it.
fn on_screen(place: Place) -> Place {
    Place {
        x: place.x / SCALE,
        y: place.y / SCALE,
        width: place.width / SCALE,
        height: place.height / SCALE,
    }
}

struct Recording {
    room: Room,
    desk: Arc<TestDesk>,
    tools: FakeTools,
    films: Arc<dyn Films>,
    stage: Stage,
}

impl Recording {
    fn new(name: &str) -> Recording {
        let room = Room::new(&format!("video-story-{name}"));
        *room.desk.on_a_ground.lock().unwrap() = vec![(MAIL, on_screen(ADDRESS), GREEN)];
        let desk = TestDesk::of(&room);
        Recording::starts(room, desk, FakeTools::default())
    }

    fn starts(room: Room, desk: Arc<TestDesk>, tools: FakeTools) -> Recording {
        Recording::made(room, desk, tools, |_| {})
    }

    /// Somebody else can work with the engine, too, before the windows have it.
    fn made(
        room: Room,
        desk: Arc<TestDesk>,
        tools: FakeTools,
        shares: impl FnOnce(&LocalEngine<FakeSystem>),
    ) -> Recording {
        let store = Arc::new(room.store());
        let films: Arc<dyn Films> = Arc::new(desk.films(&store));
        *tools.0.store.lock().unwrap() = Some(store.clone());
        *tools.0.real_films.lock().unwrap() = Some(films.clone());
        let mut system = FakeSystem::default();
        system.opens = true;
        let engine = LocalEngine::new(system, tools.clone());
        shares(&engine);
        Recording {
            stage: Stage::new(store, films.clone(), engine),
            room,
            desk,
            tools,
            films,
        }
    }

    fn film(&self) -> Arc<dyn RunningFilm> {
        self.films.running().expect("something is recorded")
    }

    /// Until so much is recorded.
    fn records_until(&mut self, length: Millis) {
        let film = self.film();
        self.stage.until("it is recorded", |_| {
            film.state().length >= length || film.became().is_some()
        });
        assert_eq!(film.became(), None);
    }

    fn is(&mut self, phase: Phase) {
        let film = self.film();
        self.stage
            .until(&format!("it is {phase:?}"), |_| film.state().phase == phase);
    }

    fn says(&mut self, words: &'static str) {
        self.says_while(words, false);
    }

    /// Said without a key while the bar is open, and while openctrl's own player plays or not. The ears decide for whom it is.
    fn says_while(&mut self, words: &'static str, plays: bool) {
        let stop = Next::Key(Change::Cancel(Cancel::OtherKey));
        let world = self.world(words, [Next::OwnPlays(plays)], [stop]);
        let moments = world.run_hands_free().0;
        self.stage.gets(moments);
    }

    /// The same while the bar is closed. Returns whether it opens.
    fn says_from_afar(&mut self, words: &'static str) -> bool {
        let (waited, _) = wait_in(self.world(words, [], []));
        matches!(waited, Waited::Called(..))
    }

    /// Somebody has just said these words.
    fn world<const B: usize, const A: usize>(
        &self,
        words: &'static str,
        before: [Next; B],
        after: [Next; A],
    ) -> World {
        /// In tenths of a second: the room, the voice, and the pause behind it.
        const PARTS: [usize; 3] = [5, 5, 12];
        let [room, voice, pause] = PARTS;
        let sound = before.into_iter();
        let sound = sound.chain((0..room).map(|_| Next::Room));
        let sound = sound.chain((0..voice).map(|_| Next::Sound));
        let sound = sound.chain((0..pause).map(|_| Next::Room));
        let mut world = World::new(sound.chain(after));
        world.piece = 1600;
        world.final_words = words;
        world.recording = crate::voice::filming::last_with_my_voice(&*self.films);
        // The recorder has heard it, too.
        let length = Duration::from_millis(100 * PARTS.iter().sum::<usize>() as u64);
        std::thread::sleep(length);
        world.goes_on = Instant::now() - length;
        world
    }

    /// Records something with these words, for so long, and says "stop".
    fn records(&mut self, words: &str, length: Millis) {
        self.stage.hears(words);
        self.stage.until("the sign is there", Stage::has_sign);
        self.records_until(length);
    }

    fn is_kept(&mut self) {
        self.stage.until("it is kept", |stage| {
            stage.line().starts_with("Video kept, 0:0")
        });
        assert!(!self.stage.has_sign());
    }

    fn opens(&mut self) {
        self.stage.hears("open it");
        self.stage.until("it opens", Stage::has_cutter);
    }

    /// The only file for the person.
    fn saved(&mut self) -> PathBuf {
        self.stage
            .until("it is saved", |stage| stage.line().starts_with("Saved as"));
        let place = &self.desk.places[0];
        let [file] = &names(place)[..] else {
            panic!("{:?}", names(place));
        };
        place.join(file)
    }

    fn shows_library(&mut self, videos: usize) {
        self.stage.hears("show my videos");
        self.stage.until("the library shows them", |stage| {
            stage.library_is_in_front() && stage.library().len() == videos
        });
    }

    /// What the AI answers.
    fn says_soon(&mut self, replies: impl IntoIterator<Item = Vec<Step>>) {
        let replies = replies.into_iter().map(Ok);
        self.tools.0.replies.lock().unwrap().extend(replies);
    }

    /// Another computer with the same files, as they are at this moment.
    fn as_it_is_now(&self, name: &str) -> Recording {
        let room = Room::new(&format!("video-story-{name}"));
        for (file, bytes) in self.room.kept() {
            let file = room.folder.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, bytes).unwrap();
        }
        let desk = TestDesk::of(&room);
        Recording::starts(room, desk, FakeTools::default())
    }

    fn starts_again(self) -> Recording {
        self.stage.quits_and_keeps();
        Recording::starts(self.room, self.desk, self.tools)
    }
}

/// Whether the address is black there, and what stands beside it as it was. Below it, the pointer goes to and fro.
fn hides_the_address(picture: &Pixmap) -> bool {
    let color = |x: f32, y: f32| {
        let pixel = picture.pixel(x as u32, y as u32).unwrap();
        [pixel.red(), pixel.green(), pixel.blue()]
    };
    let Place {
        x,
        y,
        width,
        height,
    } = ADDRESS;
    let (middle, beside) = (y + height / 2.0, x + width + 20.0);
    assert!(is_near(color(beside, middle), GREEN));
    is_near(color(x + width / 2.0, middle), [0, 0, 0])
}

#[test]
fn a_video_by_voice_alone() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("by-voice");
    story.stage.hears("record this window with my voice");
    story.stage.until("the sign is there", Stage::has_sign);
    assert!(matches!(story.film().state().phase, Phase::GetsReady(_)));
    story.is(Phase::Records);
    story.records_until(Millis(1_500));
    story.says("and here you see the cabin");
    story.says("remember this place");
    story.says("pause");
    story.is(Phase::Paused);
    story.says("go on");
    story.is(Phase::Records);
    story.says("stop");
    story.is_kept();
    assert!(!story.stage.has_cutter(), "only if they want it");

    story.opens();
    // "Go on" was said while nothing was recorded.
    let own = story.stage.changes().cuts.to_vec();
    assert_eq!(own.len(), 3, "what was said to openctrl is cut out");
    assert!(own.iter().all(|cut| cut.is_own_command() && cut.is_out()));
    assert_eq!(story.stage.video_seen().marks, 1);

    story.stage.hears("go to 1 second");
    story.stage.hears("cut off everything before here");
    assert_eq!(story.stage.changes().start, Millis(1_000));
    story.stage.hears("hide the mail address");
    story
        .stage
        .until("it is hidden", |stage| stage.changes().hidden.len() == 1);
    story.stage.hears("save it");
    let file = story.saved();
    assert!(hides_the_address(&picture_of(&file)));

    story.stage.hears("close it");
    story
        .stage
        .until("it says so", |stage| stage.line().starts_with("Closed"));
    assert!(!story.stage.has_cutter());
    story.stage.hears("undo");
    story.stage.until("it opens again", Stage::has_cutter);
    assert_eq!(story.stage.changes().hidden.len(), 1);
    story.stage.hears("undo");
    assert!(story.stage.changes().hidden.is_empty());
    assert_eq!(story.stage.changes().start, Millis(1_000));
}

/// Somebody explains something, and the bar is not in the picture.
#[test]
fn a_video_while_the_bar_is_closed() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("bar-closed");
    story.stage.hears("record this window with my voice");
    story.stage.until("the sign is there", Stage::has_sign);
    story.records_until(Millis(1_000));
    for words in ["and here you see the cabin", "remember this place", "pause"] {
        assert!(!story.says_from_afar(words), "{words}");
    }
    story.is(Phase::Paused);
    assert!(!story.says_from_afar("go on"));
    story.is(Phase::Records);
    assert!(story.says_from_afar("hey openctrl"));
    assert!(!story.says_from_afar("stop"));
    story.is_kept();
    story.opens();
    assert_eq!(story.stage.video_seen().marks, 1);
    let cuts = story.stage.changes().cuts.to_vec();
    assert!(cuts.iter().all(|cut| cut.is_own_command() && cut.is_out()));
    assert_eq!(cuts.len(), 3, "not what was said for the video: {cuts:?}");
}

/// Nobody says a word, and nobody has to.
#[test]
fn a_video_with_the_mouse_alone() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("by-mouse");
    story.stage.chooses_video_in_menu();
    story.stage.until("they choose", Stage::has_area);
    story.stage.clicks_in_area("Whole screen");
    story.stage.clicks_in_area("Start");
    story.stage.until("the sign is there", Stage::has_sign);
    assert!(!story.stage.has_area());
    story.is(Phase::Records);
    story.records_until(Millis(1_500));
    let film = story.film();
    story.stage.until("the sign knows it", |stage| {
        let shows = stage.sign_has("Pause");
        shows || film.became().is_some()
    });
    story.stage.clicks_on_sign("Pause");
    story.is(Phase::Paused);
    story
        .stage
        .until("it can go on", |stage| stage.sign_has("Go on"));
    story.stage.clicks_on_sign("Go on");
    story.is(Phase::Records);
    story.records_until(Millis(2_500));
    story
        .stage
        .until("it can stop", |stage| stage.sign_has("Stop"));
    story.stage.clicks_on_sign("Stop");
    story.is_kept();
    story.stage.clicks_in_bar("Open it");
    story.stage.until("it opens", Stage::has_cutter);

    story.stage.chooses_part(Millis(500), Millis(1_000));
    story.stage.clicks_in_cutter("Cut it out");
    let cuts = story.stage.changes().cuts.to_vec();
    assert_eq!(cuts.len(), 1);
    assert!(cuts[0].part.from.0.abs_diff(500) < 60, "{cuts:?}");
    story.stage.clicks_in_cutter("Hide");
    let Place {
        x,
        y,
        width,
        height,
    } = ADDRESS;
    story.stage.draws_on_video(Area {
        x,
        y,
        width,
        height,
    });
    assert_eq!(story.stage.changes().hidden.len(), 1);
    story.stage.clicks_in_cutter("Save");
    let file = story.saved();
    assert!(hides_the_address(&picture_of(&file)));
    story.stage.closes_cutter();

    story.stage.shows_library_with_menu();
    story
        .stage
        .until("it is there", |stage| stage.library().len() == 1);
    story.stage.double_clicks("card 0");
    story.stage.until("it opens again", Stage::has_cutter);
    story.stage.clicks_in_cutter("Undo");
    assert!(story.stage.changes().hidden.is_empty());
    assert_eq!(story.stage.changes().cuts.len(), 1);
}

/// An AI works on something else, and the recording goes on.
#[test]
fn a_recording_during_a_task() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("beside-a-task");
    story.says_soon([vec![press(), Step::Done("A new note is open.".into())]]);
    story.records("record the screen", Millis(300));
    story.stage.hears("make a new note");
    story.stage.until("the task is over", |stage| {
        stage.line() == "A new note is open"
    });
    assert!(story.film().became().is_none() && story.stage.has_sign());
    story.stage.hears("stop recording");
    story.is_kept();
}

/// What is said about the recording or about the mode leaves the question of safe mode open, and only an answer ends it.
#[test]
fn a_recording_beside_a_question() {
    if !has_videos() {
        return;
    }
    for (answer, pressed) in [("yes", 1), ("no", 0)] {
        let mut story = Recording::new(&format!("beside-a-question-{answer}"));
        let deletes = Step::Do(Action::Press(ControlId(4)));
        story.says_soon([vec![deletes, Step::Done("It is gone.".into())]]);
        story.records("record the screen", Millis(300));
        story.stage.hears("delete the plans");
        let asks = |stage: &mut Stage| stage.question().is_some();
        story.stage.until("it asks", asks);

        story.stage.hears("pause the recording");
        story.is(Phase::Paused);
        assert!(story.stage.question().is_some(), "{answer}: paused");
        story.stage.hears("continue recording");
        story.is(Phase::Records);
        assert!(story.stage.question().is_some(), "{answer}: goes on");
        let film = story.film();
        story.stage.hears("stop recording and safe mode");
        story.stage.until("it ends", |_| film.became().is_some());
        assert!(story.stage.question().is_some(), "{answer}: stopped");
        assert_eq!(*story.tools.0.pressed.lock().unwrap(), 0, "{answer}");

        story.stage.hears(Wish::spoken(answer, None));
        story.stage.until("it is over", |stage| !stage.works());
        let pressed_now = *story.tools.0.pressed.lock().unwrap();
        assert_eq!(pressed_now, pressed, "{answer}");
    }
}

#[test]
fn an_area_by_voice() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("area");
    story.stage.hears("record an area");
    story.stage.until("they choose", Stage::has_area);
    assert!(!story.stage.has_sign(), "nothing begins by itself");
    story.stage.hears("the left half");
    story.stage.hears("start");
    story.stage.until("the sign is there", Stage::has_sign);
    let film = story.film();
    let What::Area(place) = film.record().what else {
        panic!("{:?}", film.record().what);
    };
    assert_eq!((place.x, place.width), (0.0, 720.0));
    story.records_until(Millis(300));
    story.stage.hears("stop");
    story.is_kept();
}

/// Without a picture, from the first word to the file.
#[test]
fn only_the_voice() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("only-sound");
    story.records("record only my voice", Millis(2_200));
    let film = story.film();
    assert!(film.record().what == What::OnlySound && film.record().with.my_voice);
    story.says("stop");
    story.is_kept();
    story.opens();
    story.stage.hears("cut the first second");
    assert_eq!(story.stage.changes().start, Millis(1_000));
    story.stage.hears("save it");
    let file = story.saved();
    assert!(Reader::open(&file).is_ok(), "{file:?}");
}

#[test]
fn a_camera_that_openctrl_may_not_use() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("no-camera");
    story.desk.made_up.refuse(Source::Camera);
    story.stage.hears("record the screen with my camera");
    story.stage.until("the sign is there", Stage::has_sign);
    // It goes on without the camera, and the sign says why.
    let state = story.film().state();
    assert!(!state.with.camera && story.stage.has_sign());
    let note = state.notes.iter().find(|it| it.about == Source::Camera);
    let words = &note.unwrap().words;
    // A Mac has one switch for each app. Windows has none for openctrl, but three that count for all apps like it.
    let to_do = if cfg!(target_os = "windows") {
        "switch on the camera for this device, then for apps, and then for desktop apps"
    } else {
        "Allow it in the settings"
    };
    assert!(words.contains(to_do), "{words}");
}

#[test]
fn a_window_that_closes() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("window-closes");
    story.records("record this window", Millis(600));
    story.desk.made_up.close_what_is_recorded();
    story.stage.until("it is kept", |stage| {
        stage.line().starts_with("Video kept, 0:0")
    });
    let line = story.stage.line();
    assert!(line.contains("what it recorded was closed"), "{line}");
    assert!(!story.stage.has_sign());
    story.opens();
}

/// They look at what they explain, and go on with it. That is no command, and the offer waits for them.
#[test]
fn a_window_that_closes_while_somebody_explains_it() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("closes-while-explained");
    story.records("record this window with my voice", Millis(600));
    story.desk.made_up.close_what_is_recorded();
    let is_kept = |stage: &mut Stage| stage.line().starts_with("Video kept, 0:0");
    story.stage.until("it is kept", is_kept);
    story.says("now we delete all of them");
    assert!(is_kept(&mut story.stage), "{}", story.stage.line());
    story.says("open it");
    story.stage.until("it opens", Stage::has_cutter);
}

/// With the keys, while an app is in front that openctrl does not hear.
#[test]
fn esc_twice_ends_it() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("esc");
    story.records("record this window", Millis(300));
    story.desk.keys.lock().unwrap().as_ref().unwrap().stop();
    story.is_kept();
}

impl Recording {
    /// The task and the recording each have a watcher, and the system tells both of them what happens to the keys.
    fn for_both_watchers(&self, tells: impl Fn(&Signal)) {
        tells(self.desk.keys.lock().unwrap().as_ref().unwrap());
        tells(self.tools.0.watched.lock().unwrap().as_ref().unwrap());
    }
}

/// Nobody finds out first what it is for. The same as "stop".
#[test]
fn esc_twice_ends_a_task_and_the_recording_beside_it() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("esc-beside-a-task");
    story.says_soon([vec![press(), Step::Done("A new note is open.".into())]]);
    story.records("record the screen", Millis(300));
    let tools = story.tools.clone();
    let thinks = tools.0.thinking.lock().unwrap();
    story.stage.hears("make a new note");
    story
        .stage
        .until("the AI is asked", |_| *tools.0.asked.lock().unwrap() > 0);
    story.for_both_watchers(Signal::stop);
    drop(thinks);
    story.is_kept();
    assert_eq!(*tools.0.pressed.lock().unwrap(), 0);
}

/// The task waits, because nobody could stop it with Esc then, and the bar says so. The recording does nothing that somebody had to stop
/// at once, so it goes on, and its sign does not speak of Esc meanwhile.
#[test]
fn a_password_field_holds_the_task_and_not_the_recording() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("password-beside-a-task");
    story.says_soon([vec![press(), Step::Done("A new note is open.".into())]]);
    story.records("record the screen", Millis(300));
    let film = story.film();
    story
        .stage
        .until("it sees the keys", |_| film.stops_with_escape());
    let tools = story.tools.clone();
    let thinks = tools.0.thinking.lock().unwrap();
    story.stage.hears("make a new note");
    story
        .stage
        .until("the AI is asked", |_| *tools.0.asked.lock().unwrap() > 0);
    story.for_both_watchers(Signal::keys_are_hidden);
    drop(thinks);
    story.stage.until("the bar says why it waits", |stage| {
        stage.waits_for().is_some()
    });
    assert!(!film.stops_with_escape());
    let length = film.state().length;
    story.records_until(Millis(length.0 + 300));
    assert_eq!(film.state().phase, Phase::Records);
    assert_eq!(*tools.0.pressed.lock().unwrap(), 0);
    // Nobody has to say "go on".
    story.for_both_watchers(Signal::keys_are_back);
    story.stage.until("the task is over", |stage| {
        stage.line() == "A new note is open"
    });
    assert!(film.stops_with_escape());
    story.stage.hears("stop recording");
    story.is_kept();
}

/// What was recorded is there afterwards, and what was half done leaves nothing behind.
#[test]
fn openctrl_ends_while_it_records_and_while_it_saves() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("quits");
    story.records("record this window", Millis(600));
    let mut story = story.starts_again();
    assert_eq!(
        story.films.running().map(|it| it.record().what.clone()),
        None
    );
    story.shows_library(1);
    story.stage.hears("open number 1");
    story.stage.until("it opens", Stage::has_cutter);
    story.stage.hears("hide the mail address");
    story
        .stage
        .until("it is hidden", |stage| stage.changes().hidden.len() == 1);
    story.stage.hears("save it");
    let mut story = story.starts_again();
    // Either it was done, or nothing of it is there.
    for file in names(&story.desk.places[0]) {
        assert!(hides_the_address(&picture_of(
            &story.desk.places[0].join(file)
        )));
    }
    story.shows_library(1);
    story.stage.hears("open number 1");
    story.stage.until("it opens", Stage::has_cutter);
    assert_eq!(story.stage.changes().hidden.len(), 1, "the change is kept");
}

/// The power went out in the middle. All files are as they were at that moment.
#[test]
fn a_crash_and_the_next_start() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("crash");
    story.records("record this window", Millis(2_500));
    let mut next = story.as_it_is_now("after-a-crash");
    story.stage.hears("stop");
    story.is_kept();
    next.stage.until("they hear of it", |stage| {
        stage.line().starts_with("Your last recording was kept")
    });
    assert!(!next.stage.has_sign());
    next.opens();
    let length = next.stage.video_seen().length;
    assert!(length >= Millis(1_000), "{length:?}");
    next.stage.hears("save it");
    next.saved();
    // Once is enough.
    let mut next = next.starts_again();
    next.shows_library(1);
    assert!(!next.stage.line().starts_with("Your last"));
}

#[test]
fn a_video_into_the_trash_and_back() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("trash");
    story.records("record this window", Millis(600));
    story.stage.hears("stop");
    story.is_kept();
    story.opens();
    story.stage.hears("hide the mail address");
    story
        .stage
        .until("it is hidden", |stage| stage.changes().hidden.len() == 1);
    story.stage.hears("delete this video");
    story.stage.until("it is deleted", |stage| {
        stage.line() == "The video is deleted"
    });
    assert!(!story.stage.has_cutter());
    story.stage.hears("undo that");
    assert_eq!(story.stage.line(), "The video is back");
    story.shows_library(1);
    story.stage.hears("open number 1");
    story.stage.until("it opens", Stage::has_cutter);
    assert_eq!(story.stage.changes().hidden.len(), 1);

    // Thrown away while it records.
    story.stage.closes_cutter();
    story.records("record this window", Millis(600));
    story.stage.hears("throw it away");
    story.stage.until("it is away", |stage| !stage.has_sign());
    story.shows_library(1);
    story.stage.hears("bring it back");
    story.shows_library(2);
}

/// It plays, and somebody says what they see.
#[test]
fn cut_here_while_it_plays() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("cut-here");
    story.records("record this window", Millis(6_000));
    story.stage.hears("stop");
    story.is_kept();
    story.opens();
    story.stage.hears("play it");
    story
        .stage
        .until("it plays", |stage| stage.video_seen().here >= Millis(2_500));
    let began = story.stage.video_seen().here;
    story.says_while("cut off everything before here", true);
    let start = story.stage.changes().start;
    assert!(
        start >= began && start < Millis(6_000),
        "{start:?} {began:?}"
    );
    assert!(!story.stage.video_seen().plays);
    // While they record something else, and explain it, too.
    story.records("record the screen with my voice", Millis(2_500));
    story.stage.hears("stop recording");
}

/// Some computers have nothing that reads pictures. Then the person says where it is.
#[test]
fn hiding_where_nobody_can_read() {
    if !has_videos() {
        return;
    }
    let mut story = Recording::new("no-words");
    *story.room.desk.cannot_read.lock().unwrap() = true;
    story.records("record this window", Millis(600));
    story.stage.hears("stop");
    story.is_kept();
    story.opens();
    story.stage.hears("hide the mail address");
    story.stage.until("they hear why", |stage| {
        stage.line().contains("Nobody can read here")
    });
    assert!(story.stage.changes().hidden.is_empty());
    story.stage.hears("hide the top left corner");
    story
        .stage
        .until("it is hidden", |stage| stage.changes().hidden.len() == 1);
}

#[test]
fn a_video_in_hindi() {
    a_video_in(
        "hindi",
        [
            "इस विंडो को मेरी आवाज़ के साथ रिकॉर्ड करो",
            "यहाँ निशान लगाओ",
            "पॉज़ करो",
            "जारी रखो",
            "रिकॉर्डिंग बंद करो",
            "इसे खोलो",
            "पहले 1 सेकंड काट दो",
            "मेल का पता छुपाओ",
            "सेव करो",
            "बंद करो",
            "वापस लाओ",
        ],
    );
}

#[test]
fn a_video_in_tamil() {
    a_video_in(
        "tamil",
        [
            "இந்த விண்டோவை என் குரலோடு ரெக்கார்ட் பண்ணு",
            "இங்க குறி",
            "பாஸ் பண்ணு",
            "தொடரு",
            "பதிவை நிறுத்து",
            "இதை திற",
            "முதல் 1 நொடியை வெட்டு",
            "மெயில் முகவரியை மறை",
            "சேமி",
            "மூடு",
            "திரும்ப கொண்டு வா",
        ],
    );
}

/// From the first word to the last one in the language of the person, without a translation. Nobody has to fall back on English.
fn a_video_in(name: &str, said: [&'static str; 11]) {
    if !has_videos() {
        return;
    }
    let [
        record,
        mark,
        pause,
        go_on,
        stop,
        open,
        cut,
        hide,
        save,
        close,
        undo,
    ] = said;
    let mut story = Recording::new(name);
    story.stage.hears(record);
    story.stage.until("the sign is there", Stage::has_sign);
    assert!(story.film().record().with.my_voice);
    story.records_until(Millis(1_500));
    story.says(mark);
    story.says(pause);
    story.is(Phase::Paused);
    story.says(go_on);
    story.is(Phase::Records);
    story.says(stop);
    story.is_kept();
    story.stage.hears(open);
    story.stage.until("it opens", Stage::has_cutter);
    assert_eq!(story.stage.video_seen().marks, 1);
    story.stage.hears(cut);
    assert_eq!(story.stage.changes().start, Millis(1_000));
    story.stage.hears(hide);
    story
        .stage
        .until("it is hidden", |stage| stage.changes().hidden.len() == 1);
    story.stage.hears(save);
    assert!(hides_the_address(&picture_of(&story.saved())));
    story.stage.hears(close);
    story.stage.until("it closes", |stage| !stage.has_cutter());
    story.stage.hears(undo);
    story.stage.until("it opens again", Stage::has_cutter);
}
