//! Everything that the computer plays, except for openctrl itself.
//!
//! It comes from the same part of the system as the pictures, but from a stream of its own. What the other one leaves out changes
//! while it records, and the sound of an app must not come and go with that. Both write the same clock on what they give, so they stay
//! together. This stream has a picture too, because the system cannot do without it, so that one is as small and as rare as it can be.

use super::lookout::begin;
use super::stream::{BY_THE_PERSON, Calls, Stopped, Stream};
use super::watch::Watch;
use super::{may_see, sample};
use crate::film::Trouble;
use crate::film::pieces::{Piece, Pieces};
use crate::film::source::Opened;
use crate::playing::content;
use crate::video::Sound;
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_foundation::NSArray;
use objc2_screen_capture_kit::{SCContentFilter, SCStreamConfiguration, SCStreamOutputType};
use openctrl_core::film::{RATE, Source};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// How often it is opened again if the system ends it, such as when the display was unplugged on which it hangs.
const TRIES: u32 = 5;
const AGAIN: Duration = Duration::from_millis(500);
/// After so long without trouble these are forgotten.
const SETTLED: Duration = Duration::from_secs(10);

pub(super) fn open(pieces: &Pieces) -> Result<Opened, Trouble> {
    may_see(Source::Computer)?;
    let watch = Watch::open(pieces, || true)?;
    let (tell, stopped) = channel();
    let opens = Opens {
        pieces: pieces.clone(),
        tell,
    };
    let stream = autoreleasepool(|_| opens.open()).map_err(|why| {
        Trouble::Failed(format!(
            "The sound of the computer cannot be recorded: {why}"
        ))
    })?;
    let (end, ended) = channel();
    let keep = move || keep(stream, || opens.open(), &stopped, &ended, &opens.pieces);
    begin("recording computer", keep)?;
    Ok(Box::new((end, watch)))
}

/// Opens it again if the system ends it, until nobody wants it any more. `ended` only closes, and nothing is ever sent there.
fn keep<S>(
    first: S,
    open: impl Fn() -> Result<S, String>,
    stopped: &Receiver<Stopped>,
    ended: &Receiver<()>,
    pieces: &Pieces,
) {
    let mut stream = Some(first);
    let (mut tries, mut since, mut why) = (0, Instant::now(), String::new());
    while ended.recv_timeout(AGAIN) == Err(RecvTimeoutError::Timeout) {
        for now in stopped.try_iter() {
            match now {
                Stopped::ByThePerson => {
                    pieces.give(Piece::Lost(Source::Screen, BY_THE_PERSON.into()));
                    return;
                }
                Stopped::Because(now) => (stream, why) = (None, now),
            }
        }
        if stream.is_some() {
            if since.elapsed() > SETTLED {
                tries = 0;
            }
            continue;
        }
        if tries >= TRIES {
            let words = format!("The sound of the computer is not recorded any more: {why}");
            pieces.give(Piece::Lost(Source::Computer, words));
            return;
        }
        (tries, since) = (tries + 1, Instant::now());
        match autoreleasepool(|_| open()) {
            Ok(new) => stream = Some(new),
            Err(now) => why = now,
        }
    }
}

struct Opens {
    pieces: Pieces,
    /// The system has ended it, and why.
    tell: Sender<Stopped>,
}

impl Opens {
    fn open(&self) -> Result<Stream, String> {
        let content = content().ok_or("macOS does not answer")?;
        // SAFETY: only reads a list of the content, and gives valid objects to a new one.
        let filter = unsafe {
            let display = content.displays().firstObject().ok_or("no display is on")?;
            SCContentFilter::initWithDisplay_excludingWindows(
                SCContentFilter::alloc(),
                &display,
                &NSArray::new(),
            )
        };
        let (pieces, tell, unknown) = (self.pieces.clone(), self.tell.clone(), self.tell.clone());
        let calls = Calls {
            comes: Box::new(move |piece| {
                if !hear(piece, &pieces) {
                    let why = "it has a form that openctrl does not know";
                    let _ = unknown.send(Stopped::Because(why.into())); // as below
                }
            }),
            stopped: Box::new(move |why| {
                let _ = tell.send(why); // the recording may be over
            }),
        };
        Stream::open(&filter, &wishes(), SCStreamOutputType::Audio, calls)
    }
}

/// Whether this was a sound as it was asked for, or nothing at all.
fn hear(piece: &CMSampleBuffer, pieces: &Pieces) -> bool {
    let Some((stamp, samples)) = sample::sound(piece, RATE) else {
        return true;
    };
    // What was heard before the clock was started is not wanted.
    if let Some((time, samples)) = pieces.clock().of_system(stamp).zip(samples.clone()) {
        pieces.give(Piece::Computer(Sound { time, samples }));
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
    use std::cell::Cell;
    use std::thread;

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
        let opened = Cell::new(0);
        tell.send(Stopped::Because("the display went away".into()))
            .unwrap();
        // The second one works for a moment, and nothing works after it.
        let open = || {
            opened.set(opened.get() + 1);
            match opened.get() {
                1 => {
                    tell.send(Stopped::Because("once more".into())).unwrap();
                    Ok(())
                }
                _ => Err("no display is on".to_string()),
            }
        };
        keep((), open, &stopped, &ended, &pieces);
        assert_eq!(opened.get(), TRIES);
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
        let opened = Cell::new(false);
        let open = || {
            opened.set(true);
            Ok(())
        };
        keep((), open, &stopped, &ended, &pieces);
        assert!(!opened.get());
        let lost = pieces.next(Duration::ZERO);
        assert!(matches!(lost, Some(Piece::Lost(Source::Screen, _))));
    }

    #[test]
    fn it_is_off_as_soon_as_nobody_wants_it() {
        let (end, ended) = channel::<()>();
        let (_tell, stopped) = channel();
        let pieces = Pieces::new(Clock::start());
        let alive = std::sync::Arc::new(());
        let stream = alive.clone();
        let keeper = thread::spawn(move || {
            let open = || Err("nobody asked".to_string());
            keep(stream, open, &stopped, &ended, &pieces);
        });
        drop(end);
        keeper.join().unwrap();
        assert_eq!(std::sync::Arc::strong_count(&alive), 1);
    }
}
