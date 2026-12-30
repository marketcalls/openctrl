use super::*;
use crate::services::tests::FakeStore;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread;

/// An app that plays something, with a clock that only goes on when somebody waits for sound.
#[derive(Default)]
struct World {
    now: Cell<Duration>,
    /// From when to when, in seconds, and how loud.
    sound: Vec<(f32, f32, f32)>,
    sends_silence: bool,
    /// Everything arrives so long after it was played.
    late: Duration,
    /// From this second on it uses a microphone.
    call: Option<f32>,
    /// From this second on the system gives no more sound.
    breaks: Option<f32>,
    opened: Cell<usize>,
    is_open: Cell<bool>,
    /// What the recognizer got, and what it says to that. After these it says how many there were.
    pieces: RefCell<Vec<Vec<f32>>>,
    says: RefCell<VecDeque<Vec<Said>>>,
    /// It takes so long, on a thread of its own.
    takes: Option<Duration>,
    busy: Arc<Mutex<(usize, usize)>>,
    /// Of a recognizer that says nothing any more, but is still there.
    silent: RefCell<Vec<Tell>>,
}

#[derive(Clone)]
struct App(Rc<World>);

impl Player for App {
    type Playing = App;

    fn open(&self, app: &Running) -> Result<App, Trouble> {
        assert_eq!(app.name, "Player");
        self.0.opened.set(self.0.opened.get() + 1);
        self.0.is_open.set(true);
        Ok(self.clone())
    }

    fn is_in_a_call(&self, _: &Running) -> bool {
        let now = self.0.now.get().as_secs_f32();
        self.0.call.is_some_and(|from| now >= from)
    }
}

impl Playing for App {
    fn next(&self, time: Duration) -> Result<Vec<f32>, Trouble> {
        let world = &self.0;
        let from = world.now.get();
        world.now.set(from + time);
        if world.breaks.is_some_and(|at| from.as_secs_f32() >= at) {
            return Err(Trouble::Gone);
        }
        let count = (time.as_secs_f32() * SAMPLES_A_SECOND as f32) as usize;
        let middle = (from + time / 2).as_secs_f32() - world.late.as_secs_f32();
        let plays = world.sound.iter().find(|it| (it.0..it.1).contains(&middle));
        Ok(match plays {
            Some((_, _, loud)) => vec![*loud; count],
            None if world.sends_silence => vec![0.0; count],
            None => vec![],
        })
    }

    fn time(&self) -> Duration {
        self.0.now.get()
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.0.is_open.set(false);
    }
}

struct Piece(Rc<World>, RefCell<Vec<f32>>, RefCell<Option<Tell>>);

impl Recognizer for Piece {
    fn hear(&self, sound: &[f32]) {
        self.1.borrow_mut().extend(sound);
    }

    fn finish(&self) {
        let world = &self.0;
        world.pieces.borrow_mut().push(self.1.take());
        let number = world.pieces.borrow().len();
        let says = world.says.borrow_mut().pop_front();
        let says = says.unwrap_or_else(|| vec![Said::Final(format!("Part {number}."))]);
        let tell = self.2.take().unwrap();
        let Some(takes) = world.takes else {
            let ends = matches!(says.last(), Some(Said::Final(_) | Said::Lost(_)));
            let mut tell = tell;
            says.into_iter().for_each(&mut tell);
            if !ends {
                world.silent.borrow_mut().push(tell);
            }
            return;
        };
        let busy = world.busy.clone();
        thread::spawn(move || {
            {
                let mut busy = busy.lock().unwrap();
                busy.0 += 1;
                busy.1 = busy.1.max(busy.0);
            }
            thread::sleep(takes);
            busy.lock().unwrap().0 -= 1;
            says.into_iter().for_each(tell);
        });
    }
}

const SOON: Limits = Limits {
    piece: Duration::from_secs(10),
    rest: Duration::from_secs(10),
    hurry: Duration::from_millis(50),
};

fn clips(world: World, limits: Limits) -> (Clips<App>, Rc<World>) {
    let world = Rc::new(world);
    let mine = world.clone();
    let words = move || {
        let world = mine.clone();
        let begin = move |tell| {
            let piece = Piece(world.clone(), RefCell::default(), RefCell::new(Some(tell)));
            Box::new(piece) as Box<dyn Recognizer>
        };
        Ok(Box::new(begin) as Words)
    };
    let clips = Clips {
        player: App(world.clone()),
        words: Box::new(words),
        service: None,
        limits,
    };
    (clips, world)
}

fn player() -> Running {
    Running {
        name: "Player".into(),
        id: "org.example.player".into(),
        pid: 7,
    }
}

const TEN_MINUTES: Duration = Duration::from_secs(600);

fn listen(world: World) -> (Result<Heard, Trouble>, Rc<World>) {
    let (clips, world) = clips(world, SOON);
    let heard = clips.listen(&player(), TEN_MINUTES, &Signal::default(), &mut || true);
    (heard, world)
}

fn said(text: &str) -> Vec<Said> {
    vec![Said::Final(text.into())]
}

fn seconds(piece: &[f32]) -> f32 {
    length(piece).as_secs_f32()
}

/// Two sentences with a pause between them, and then nothing.
fn two() -> World {
    World {
        sound: vec![(2.0, 18.0, 0.1), (19.0, 23.0, 0.1)],
        ..World::default()
    }
}

#[test]
fn everything_that_is_said_comes_in_order_until_the_clip_is_over() {
    for sends_silence in [true, false] {
        let (heard, world) = listen(World {
            sends_silence,
            says: RefCell::new([said("One."), said("Two.")].into()),
            ..two()
        });
        let heard = heard.unwrap();
        assert_eq!(
            (heard.text().as_str(), heard.end),
            ("One.\nTwo.", End::Quiet)
        );
        let pieces = world.pieces.borrow();
        let lengths: Vec<_> = pieces.iter().map(|it| seconds(it)).collect();
        assert!((15.8..17.0).contains(&lengths[0]), "{lengths:?}");
        assert!((3.8..5.0).contains(&lengths[1]), "{lengths:?}");
        let time = heard.time.as_secs_f32();
        assert!((30.5..32.5).contains(&time), "{time}");
        assert!(!world.is_open.get(), "nothing is recorded any more");
    }
}

/// The system hands it over a moment later, and that is no pause in what somebody says.
#[test]
fn a_sound_that_comes_late_has_no_gap() {
    let (heard, world) = listen(World {
        sound: vec![(0.0, 10.0, 0.1)],
        late: Duration::from_millis(300),
        ..World::default()
    });
    assert_eq!(heard.unwrap().end, End::Quiet);
    let piece = world.pieces.borrow().concat();
    let from = piece.iter().position(|it| *it > 0.0).unwrap();
    let to = piece.iter().rposition(|it| *it > 0.0).unwrap();
    assert!(piece[from..to].iter().all(|it| *it > 0.0));
    assert!((9.9..10.1).contains(&seconds(&piece[from..to])));
}

/// The recognizer may be slower than the clip.
#[test]
fn it_goes_on_while_one_piece_after_the_other_is_recognized() {
    let (heard, world) = listen(World {
        sound: vec![(0.0, 100.0, 0.1)],
        takes: Some(Duration::from_millis(20)),
        ..World::default()
    });
    let heard = heard.unwrap();
    let count = world.pieces.borrow().len();
    assert!(count >= 4, "{count}");
    let expected: Vec<_> = (1..=count).map(|it| format!("Part {it}.")).collect();
    assert_eq!(heard.text(), expected.join("\n"));
    assert_eq!(world.busy.lock().unwrap().1, 1, "at the same time");
    let all: f32 = world.pieces.borrow().iter().map(|it| seconds(it)).sum();
    assert!((99.0..101.5).contains(&all), "{all}");
}

#[test]
fn where_nothing_plays_it_ends_soon_and_nobody_recognizes_anything() {
    let (heard, world) = listen(World::default());
    let heard = heard.unwrap();
    assert_eq!((heard.parts, heard.end), (vec![], End::Silence));
    assert!(heard.time < Duration::from_secs(17), "{:?}", heard.time);
    assert!(world.pieces.borrow().is_empty());
}

#[test]
fn music_without_words_is_no_lost_piece() {
    let (heard, _) = listen(World {
        says: RefCell::new([said(""), said(" ")].into()),
        ..two()
    });
    assert_eq!(heard.unwrap().parts, vec![]);
}

#[test]
fn an_app_that_is_in_a_call_is_never_recorded() {
    let (heard, world) = listen(World {
        call: Some(0.0),
        ..two()
    });
    let heard = heard.unwrap();
    assert_eq!((heard.parts, heard.end), (vec![], End::Call));
    assert_eq!(world.opened.get(), 0);
}

/// The voices of the others are louder here.
#[test]
fn nothing_of_a_call_that_begins_meanwhile_is_recognized() {
    let (heard, world) = listen(World {
        sound: vec![(0.0, 20.4, 0.1), (20.4, 90.0, 0.3)],
        call: Some(20.4),
        ..World::default()
    });
    let heard = heard.unwrap();
    assert_eq!(heard.end, End::Call);
    assert!(heard.has_words(), "what came before");
    let pieces = world.pieces.borrow().concat();
    assert!(pieces.iter().all(|it| *it < 0.2));
    assert!(seconds(&pieces) > 19.0);
    assert!(world.now.get() < Duration::from_secs(22));
    assert!(!world.is_open.get());
}

#[test]
fn whoever_wants_something_else_does_not_wait() {
    let (clips, world) = clips(two(), SOON);
    let mut asked = 0;
    let heard = clips.listen(&player(), TEN_MINUTES, &Signal::default(), &mut || {
        asked += 1;
        world.now.get() < Duration::from_millis(21_500)
    });
    let heard = heard.unwrap();
    assert_eq!(
        (heard.text().as_str(), heard.end),
        ("Part 1.\nPart 2.", End::Told)
    );
    assert!(world.now.get() <= Duration::from_millis(21_600));
    assert!(asked > 21 * 5, "only {asked} times in 21 seconds");
    let last = seconds(&world.pieces.borrow()[1]);
    assert!((2.4..3.0).contains(&last), "{last}, up to the last moment");
}

/// They speak when the clip is over and its last words are still on their way.
#[test]
fn nobody_waits_long_for_the_last_words() {
    let slow = |takes| World {
        takes: Some(takes),
        ..two()
    };
    let (clips, world) = clips(slow(Duration::from_secs(5)), SOON);
    let since = Instant::now();
    let over = |world: &World| world.now.get() > Duration::from_secs(30) && !world.is_open.get();
    let heard = clips.listen(&player(), TEN_MINUTES, &Signal::default(), &mut || {
        !over(&world)
    });
    let heard = heard.unwrap();
    assert!(since.elapsed() < Duration::from_secs(4));
    assert_eq!(heard.end, End::Told);
    assert!(
        matches!(heard.parts[..], [Part::Lost(_), Part::Lost(_)]),
        "it is told"
    );
}

#[test]
fn a_stop_ends_it_at_once_and_a_pause_does_not() {
    for stops in [true, false] {
        let (clips, world) = clips(two(), SOON);
        let signal = Signal::default();
        let heard = clips.listen(&player(), TEN_MINUTES, &signal, &mut || {
            if world.now.get() == Duration::from_secs(10) {
                match stops {
                    true => signal.stop(),
                    false => signal.pause(),
                }
            }
            true
        });
        assert_eq!(heard.is_err(), stops);
        if stops {
            assert_eq!(heard, Err(Trouble::Stopped));
            assert!(world.now.get() <= Duration::from_millis(10_200));
            assert!(world.pieces.borrow().is_empty());
        }
        assert!(!world.is_open.get());
    }
}

#[test]
fn a_stop_also_ends_the_wait_for_the_last_words() {
    let (clips, world) = clips(
        World {
            takes: Some(Duration::from_secs(5)),
            ..two()
        },
        SOON,
    );
    let signal = Signal::default();
    let since = Instant::now();
    let heard = clips.listen(&player(), TEN_MINUTES, &signal, &mut || {
        if !world.is_open.get() {
            signal.stop();
        }
        true
    });
    assert_eq!(heard, Err(Trouble::Stopped));
    assert!(since.elapsed() < Duration::from_secs(4));
}

#[test]
fn a_lost_piece_is_a_gap() {
    let (heard, _) = listen(World {
        says: RefCell::new([vec![Said::Lost(Lost::Offline)], said("Two.")].into()),
        ..two()
    });
    let heard = heard.unwrap();
    assert!(matches!(heard.parts[..], [Part::Lost(_), Part::Words(_)]));
    assert!(
        heard.text().contains("seconds are missing"),
        "{}",
        heard.text()
    );
    // The recognizer never says anything about it.
    let limits = Limits {
        piece: Duration::from_millis(20),
        ..SOON
    };
    let world = World {
        says: RefCell::new([vec![Said::Ready], said("Two.")].into()),
        ..two()
    };
    let (clips, _) = clips(world, limits);
    let heard = clips.listen(&player(), TEN_MINUTES, &Signal::default(), &mut || true);
    let parts = heard.unwrap().parts;
    assert!(
        matches!(parts[..], [Part::Lost(_), Part::Words(_)]),
        "{parts:?}"
    );
}

#[test]
fn where_the_next_piece_would_be_lost_as_well_it_ends_and_says_why() {
    let all = [
        (Lost::KeyRefused, "key"),
        (Lost::NoCredit, "credit"),
        (Lost::CannotLoad, "loaded"),
    ];
    for (why, word) in all {
        let long = || World {
            sound: vec![(0.0, 300.0, 0.1)],
            ..World::default()
        };
        let (heard, world) = listen(World {
            says: RefCell::new([vec![Said::Lost(why)]].into()),
            ..long()
        });
        let Err(Trouble::Failed(text)) = heard else {
            panic!("{heard:?}")
        };
        assert!(text.contains(word), "{text}");
        assert!(world.now.get() < Duration::from_secs(40));
        // What was understood before is worth something.
        let (heard, world) = listen(World {
            says: RefCell::new([said("One."), vec![Said::Lost(why)]].into()),
            ..long()
        });
        let heard = heard.unwrap();
        assert_eq!(heard.end, End::Time);
        assert!(matches!(
            heard.parts[..],
            [Part::Words(_), Part::Lost(_), ..]
        ));
        assert_eq!(world.pieces.borrow().len(), 2);
        // Also if it was all that there was.
        let (heard, _) = listen(World {
            sound: vec![(0.0, 3.0, 0.1)],
            says: RefCell::new([vec![Said::Lost(why)]].into()),
            ..World::default()
        });
        assert!(matches!(heard, Err(Trouble::Failed(_))), "{heard:?}");
    }
}

/// The clip is over before anybody knows that the key is wrong.
#[test]
fn nobody_waits_for_pieces_that_nobody_can_recognize() {
    let since = Instant::now();
    let (heard, world) = listen(World {
        takes: Some(Duration::from_millis(300)),
        says: RefCell::new([vec![Said::Lost(Lost::KeyRefused)]].into()),
        ..two()
    });
    assert!(matches!(heard, Err(Trouble::Failed(_))), "{heard:?}");
    assert_eq!(world.pieces.borrow().len(), 1, "the other one is not sent");
    assert!(since.elapsed() < Duration::from_secs(4));
}

#[test]
fn an_app_that_ends_was_heard_until_then() {
    let (heard, _) = listen(World {
        breaks: Some(12.5),
        ..two()
    });
    let heard = heard.unwrap();
    assert!(heard.time > Duration::from_secs(12), "{:?}", heard.time);
    assert_eq!((heard.text().as_str(), heard.end), ("Part 1.", End::Quiet));
    let (heard, _) = listen(World {
        breaks: Some(1.0),
        ..two()
    });
    assert_eq!(heard, Err(Trouble::Gone));
}

#[test]
fn a_translation_is_called_one_and_the_original_is_preferred() {
    let translated = vec![
        Said::SoFar("on".into()),
        Said::Translated("Hindi".into()),
        Said::Final("One.".into()),
    ];
    let original = vec![Said::English("Two.".into()), Said::Final("दो।".into())];
    let (heard, _) = listen(World {
        says: RefCell::new([translated, original].into()),
        ..two()
    });
    assert_eq!(heard.unwrap().text(), "[Translated from Hindi:] One.\nदो।");
}

/// A Tamil speaker can watch a film in Hindi.
#[test]
fn a_service_finds_out_the_language_of_the_clip_and_keeps_its_words() {
    let service = Service {
        translates: true,
        ..Service::new("key".into(), Some("ta-IN".into()))
    };
    let service = for_a_clip(service);
    assert_eq!((service.language, service.translates), (None, false));
    assert_eq!(service.key, "key");
    assert!(service.limits.answer > openctrl_cloud_speech::Limits::default().answer);
}

#[test]
fn without_a_key_nobody_is_recorded() {
    let speech = settings::Speech {
        by: SpeechBy::Sarvam,
        ..settings::Speech::default()
    };
    let mut keys = FakeStore::default();
    assert!(matches!(
        by_service(&speech, &keys),
        Err(Trouble::Failed(_))
    ));
    keys.close();
    let why = by_service(&speech, &keys).err();
    assert_eq!(why, Some(Trouble::Failed("It is locked.".into())));
    let (mut clips, world) = clips(two(), SOON);
    clips.words = Box::new(|| Err(Trouble::Failed("No key.".into())));
    let heard = clips.listen(&player(), TEN_MINUTES, &Signal::default(), &mut || true);
    assert_eq!(heard, Err(Trouble::Failed("No key.".into())));
    assert_eq!(world.opened.get(), 0);
}
