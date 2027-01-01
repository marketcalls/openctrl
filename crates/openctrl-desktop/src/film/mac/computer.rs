//! Everything that the computer plays, except for openctrl itself and for the apps that nobody may hear.
//!
//! It comes from the same part of the system as the pictures, but from a stream of its own. What the other one leaves out changes all
//! the time while it records, and the sound of an app must not come and go with that. Both write the same clock on what they give, so
//! they stay together. This stream has a picture too, because the system cannot do without it, so that one is as small and as rare as
//! it can be.
//!
//! The system can leave out every app that has a window, with all its programs. That is done from the beginning. When another one plays
//! that nobody may hear, the stream gets a new filter, and until that works there is no sound (`unheard.rs`).

use super::lookout::begin;
use super::stream::{BY_THE_PERSON, Calls, Stopped, Stream};
use super::watch::Watch;
use super::{may_see, sample};
use crate::film::Trouble;
use crate::film::pieces::{Piece, Pieces};
use crate::film::source::{Opened, RulesNow};
use crate::film::unheard::{Held, Hidden, Players, Told};
use crate::mac::system;
use crate::microphone::players;
use crate::playing::{content, with_all_parts};
use crate::video::Sound;
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_foundation::NSArray;
use objc2_screen_capture_kit::{
    SCContentFilter, SCShareableContent, SCStreamConfiguration, SCStreamOutputType,
};
use openctrl_core::film::{RATE, Source, must_be_silent};
use openctrl_core::safety::Rules;
use openctrl_core::screen::Running;
use std::process;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// So often it looks who plays. Every sound waits for the next look.
const LOOKS: Duration = Duration::from_millis(100);
/// How often it is opened again if the system ends it, such as when the display was unplugged on which it hangs.
const TRIES: u32 = 5;
const AGAIN: Duration = Duration::from_millis(500);
/// After so long without trouble these are forgotten.
const SETTLED: Duration = Duration::from_secs(10);
/// An app without a window cannot be left out. It may have one a little later.
const NO_WINDOW: Duration = Duration::from_secs(2);
/// When the system says that it has a new filter, a sound from just before can still be on its way.
const ON_ITS_WAY: Duration = Duration::from_millis(50);

pub(super) fn open(pieces: &Pieces, rules: RulesNow) -> Result<Opened, Trouble> {
    may_see(Source::Computer)?;
    let watch = Watch::open(pieces, || true)?;
    let (tell, stopped) = channel();
    let mut computer = Computer {
        pieces: pieces.clone(),
        rules,
        held: Arc::default(),
        players: Players::default(),
        told: Told::default(),
        tell,
    };
    let stream = autoreleasepool(|_| computer.open()).map_err(|why| {
        Trouble::Failed(format!(
            "The sound of the computer cannot be recorded: {why}"
        ))
    })?;
    let (end, ended) = channel();
    let pieces = pieces.clone();
    let keep = move || keep(stream, &mut computer, &stopped, &ended, &pieces);
    begin("recording computer", keep)?;
    Ok(Box::new((end, watch)))
}

/// What [`keep`] keeps open.
trait Opens {
    type Stream;

    fn open(&mut self) -> Result<Self::Stream, String>;

    /// Again and again while it is open. After an error it is closed and opened again.
    fn look(&mut self, stream: &mut Self::Stream) -> Result<(), String>;
}

/// Opens it again if the system ends it, until nobody wants it any more. `ended` only closes, and nothing is ever sent there.
fn keep<O: Opens>(
    first: O::Stream,
    opens: &mut O,
    stopped: &Receiver<Stopped>,
    ended: &Receiver<()>,
    pieces: &Pieces,
) {
    let mut stream = Some(first);
    let (mut tries, mut since, mut why) = (0, Instant::now(), String::new());
    while ended.recv_timeout(LOOKS) == Err(RecvTimeoutError::Timeout) {
        for now in stopped.try_iter() {
            match now {
                Stopped::ByThePerson => {
                    pieces.give(Piece::Lost(Source::Screen, BY_THE_PERSON.into()));
                    return;
                }
                Stopped::Because(now) => (stream, why) = (None, now),
            }
        }
        if let Some(open) = &mut stream {
            if since.elapsed() > SETTLED {
                tries = 0;
            }
            if let Err(now) = autoreleasepool(|_| opens.look(open)) {
                (stream, why) = (None, now);
            }
            continue;
        }
        if tries >= TRIES {
            let words = format!("The sound of the computer is not recorded any more: {why}");
            pieces.give(Piece::Lost(Source::Computer, words));
            return;
        }
        if tries > 0 && since.elapsed() < AGAIN {
            continue;
        }
        (tries, since) = (tries + 1, Instant::now());
        match autoreleasepool(|_| opens.open()) {
            Ok(new) => stream = Some(new),
            Err(now) => why = now,
        }
    }
}

/// The sound of the computer, as the system gives it.
struct Computer {
    pieces: Pieces,
    rules: RulesNow,
    held: Arc<Mutex<Held>>,
    players: Players,
    told: Told,
    /// The system has ended it, and why.
    tell: Sender<Stopped>,
}

/// A stream and whom it leaves out.
struct Hearing {
    stream: Stream,
    left: Vec<Left>,
    /// What the person had hidden when it was decided.
    hidden: Vec<String>,
    decided: Instant,
}

/// An app that the system leaves out, and when it was started. If it is started again, it is another one for the system.
struct Left {
    app: Running,
    started: Option<u64>,
}

impl Left {
    fn of(app: Running) -> Left {
        let started = system::started(app.pid);
        Left { app, started }
    }

    /// Whether the system counts this one to it. A helper can have a process that openctrl does not know.
    fn holds(&self, hidden: &Hidden) -> bool {
        let is_it = self.app.pid == hidden.player || self.app.pid == hidden.app.pid;
        is_it || self.app.id == hidden.app.id && system::started(self.app.pid) == self.started
    }
}

fn lock(held: &Mutex<Held>) -> MutexGuard<'_, Held> {
    held.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Opens for Computer {
    type Stream = Hearing;

    fn open(&mut self) -> Result<Hearing, String> {
        let rules = (self.rules)();
        let content = content().ok_or(NO_ANSWER)?;
        let (filter, left) = everything_but(&content, &rules)?;
        let (held, pieces) = (self.held.clone(), self.pieces.clone());
        let (tell, unknown) = (self.tell.clone(), self.tell.clone());
        let calls = Calls {
            comes: Box::new(move |piece| {
                if !hear(piece, &pieces, &held) {
                    let why = "it has a form that openctrl does not know";
                    let _ = unknown.send(Stopped::Because(why.into())); // as below
                }
            }),
            stopped: Box::new(move |why| {
                let _ = tell.send(why); // the recording may be over
            }),
        };
        lock(&self.held).again_from(self.pieces.clock().now());
        let stream = Stream::open(&filter, &wishes(), SCStreamOutputType::Audio, calls)?;
        Ok(Hearing {
            stream,
            left,
            hidden: rules.hidden,
            decided: Instant::now(),
        })
    }

    /// Gives what is known to be right, and lets the system leave out whoever plays now and may not be heard.
    fn look(&mut self, hearing: &mut Hearing) -> Result<(), String> {
        let (at, rules) = (self.pieces.clock().now(), (self.rules)());
        let heard = self.heard(&rules, &hearing.left);
        let is_new =
            rules.hidden != hearing.hidden || heard.iter().any(|it| !self.told.has(it.player));
        if is_new {
            lock(&self.held).refuse();
        } else {
            let fine = lock(&self.held).fine(at);
            for sound in fine {
                self.pieces.give(Piece::Computer(sound));
            }
            if heard.is_empty() || hearing.decided.elapsed() < NO_WINDOW {
                return Ok(());
            }
        }
        let content = content().ok_or(NO_ANSWER)?;
        let (filter, left) = everything_but(&content, &rules)?;
        let has_changed = has_changed(&hearing.left, &left);
        if has_changed {
            lock(&self.held).refuse();
            hearing.stream.update(&filter)?;
        }
        if is_new || has_changed {
            lock(&self.held).again_from(self.pieces.clock().now() + ON_ITS_WAY);
        }
        (hearing.left, hearing.hidden) = (left, rules.hidden.clone());
        hearing.decided = Instant::now();
        for hidden in self.heard(&rules, &hearing.left) {
            if let Some(note) = self.told.tell(hidden.player, &hidden.app) {
                self.pieces.give(note);
            }
        }
        Ok(())
    }
}

impl Computer {
    /// Whoever plays now, may not be heard, and is not left out.
    fn heard(&mut self, rules: &Rules, left: &[Left]) -> Vec<Hidden> {
        let mut hidden = self.players.hidden(rules, &players());
        hidden.retain(|it| !left.iter().any(|left| left.holds(it)));
        hidden
    }
}

fn has_changed(before: &[Left], now: &[Left]) -> bool {
    let all = |left: &[Left]| {
        let mut all: Vec<_> = left.iter().map(|it| (it.app.pid, it.started)).collect();
        all.sort_unstable();
        all
    };
    all(before) != all(now)
}

const NO_ANSWER: &str = "macOS does not answer";

/// Everything that plays, without the apps that nobody may hear. Those have to have a window, or the system does not know them.
fn everything_but(
    content: &SCShareableContent,
    rules: &Rules,
) -> Result<(Retained<SCContentFilter>, Vec<Left>), String> {
    // SAFETY: only reads lists and numbers of the content, and gives valid objects to a new one.
    unsafe {
        let display = content.displays().firstObject().ok_or("no display is on")?;
        let apps = content.applications();
        let pids = apps.iter().map(|it| it.processID().cast_unsigned());
        // openctrl is left out by another wish.
        let pids = pids.filter(|it| *it != process::id());
        let apps = pids.map(system::running);
        let hidden: Vec<Running> = apps.filter(|it| must_be_silent(rules, it)).collect();
        let filter = SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::from_retained_slice(&with_all_parts(content, &hidden)),
            &NSArray::new(),
        );
        Ok((filter, hidden.into_iter().map(Left::of).collect()))
    }
}

/// Whether this was a sound as it was asked for, or nothing at all.
fn hear(piece: &CMSampleBuffer, pieces: &Pieces, held: &Mutex<Held>) -> bool {
    let Some((stamp, samples)) = sample::sound(piece, RATE) else {
        return true;
    };
    // What was heard before the clock was started is not wanted.
    if let Some((time, samples)) = pieces.clock().of_system(stamp).zip(samples.clone()) {
        lock(held).add(Sound { time, samples });
    }
    samples.is_some()
}

fn wishes() -> Retained<SCStreamConfiguration> {
    // SAFETY: only sets numbers of a new object.
    unsafe {
        let wishes = SCStreamConfiguration::new();
        wishes.setCapturesAudio(true);
        wishes.setSampleRate(RATE as isize);
        wishes.setChannelCount(2);
        wishes.setExcludesCurrentProcessAudio(true);
        wishes.setWidth(2);
        wishes.setHeight(2);
        wishes.setShowsCursor(false);
        wishes.setMinimumFrameInterval(CMTime::new(60, 1));
        wishes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::clock::Clock;
    use std::thread;

    /// Opens what this makes, and nothing of the system.
    struct Made<F>(u32, F);

    impl<F: FnMut(u32) -> Result<(), String>> Opens for Made<F> {
        type Stream = ();

        fn open(&mut self) -> Result<(), String> {
            self.0 += 1;
            (self.1)(self.0)
        }

        fn look(&mut self, _: &mut ()) -> Result<(), String> {
            Ok(())
        }
    }

    /// What the system would refuse at run time is noticed here. Nothing is recorded.
    #[test]
    fn the_system_takes_the_wishes() {
        let wishes = wishes();
        // SAFETY: only reads numbers.
        unsafe {
            assert!(wishes.capturesAudio() && wishes.excludesCurrentProcessAudio());
            assert_eq!((wishes.sampleRate(), wishes.channelCount()), (48_000, 2));
            let between = wishes.minimumFrameInterval();
            assert_eq!((between.value, between.timescale), (60, 1));
        }
    }

    #[test]
    fn a_stream_that_the_system_ends_is_opened_again_and_then_given_up() {
        let pieces = Pieces::new(Clock::start());
        let (tell, stopped) = channel();
        let (_end, ended) = channel();
        tell.send(Stopped::Because("the display went away".into()))
            .unwrap();
        // The second one works for a moment, and nothing works after it.
        let mut opens = Made(0, |count| match count {
            1 => {
                tell.send(Stopped::Because("once more".into())).unwrap();
                Ok(())
            }
            _ => Err("no display is on".to_string()),
        });
        keep((), &mut opens, &stopped, &ended, &pieces);
        assert_eq!(opens.0, TRIES);
        let Some(Piece::Lost(Source::Computer, why)) = pieces.next(Duration::ZERO) else {
            panic!("nobody said it");
        };
        assert!(why.contains("no display is on"), "{why}");
    }

    /// Their word counts for the whole recording, also if it has only sound.
    #[test]
    fn what_the_person_stops_in_the_menu_of_the_system_does_not_begin_again() {
        let pieces = Pieces::new(Clock::start());
        let (tell, stopped) = channel();
        let (_end, ended) = channel();
        tell.send(Stopped::ByThePerson).unwrap();
        let mut opens = Made(0, |_| Ok(()));
        keep((), &mut opens, &stopped, &ended, &pieces);
        assert_eq!(opens.0, 0);
        let lost = pieces.next(Duration::ZERO);
        assert!(matches!(lost, Some(Piece::Lost(Source::Screen, _))));
    }

    #[test]
    fn it_is_off_as_soon_as_nobody_wants_it() {
        let (end, ended) = channel::<()>();
        let (_tell, stopped) = channel();
        let pieces = Pieces::new(Clock::start());
        let keeper = thread::spawn(move || {
            let mut opens = Made(0, |_| Err("nobody asked".to_string()));
            keep((), &mut opens, &stopped, &ended, &pieces);
            opens.0
        });
        drop(end);
        assert_eq!(keeper.join().unwrap(), 0);
    }

    fn hidden(player: u32, pid: u32) -> Hidden {
        let (name, id) = ("Diary".into(), "com.example.diary".into());
        Hidden {
            player,
            app: Running { name, id, pid },
        }
    }

    /// The process that plays may be one that the system does not list.
    #[test]
    fn a_helper_goes_with_its_app_and_a_new_start_is_another_app() {
        let own = process::id();
        let left = Left::of(hidden(own, own).app);
        assert!(left.holds(&hidden(own, 7)) && left.holds(&hidden(7, own)));
        assert!(left.holds(&hidden(7, 7)), "by its name");
        let ended = Left {
            started: Some(1),
            ..Left::of(hidden(own, own).app)
        };
        assert!(!ended.holds(&hidden(7, 7)));
        let again = || vec![Left::of(hidden(own, own).app)];
        assert!(!has_changed(&again(), &again()));
        assert!(has_changed(&again(), &[ended]) && has_changed(&[], &again()));
    }
}
