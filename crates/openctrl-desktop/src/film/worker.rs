//! Takes the pieces as they come and writes them into the folder. One thread does all of it, in the order in which they came.

use super::beside::Beside;
use super::fresh::Fresh;
use super::gaps::Gaps;
use super::hovering::Hovering;
use super::open::InUse;
use super::pieces::{COVER, Frame, Piece, Pieces};
use super::pointing::Pointer;
use super::recorder::{Job, Shared};
use super::rested::Rested;
use super::source::{Lookout, Screen, Sources, Subject};
use super::{Trouble, disk};
use crate::keep;
use crate::microphone::level;
use crate::video::{self, Format, Pace, Picture, Sound, Writer};
use openctrl_core::editor::Color;
use openctrl_core::film::{
    Allowed, Check, End, Event, Guard, Kind, Millis, Note, Over, Phase, Recorded, Recording,
    Source, Track, TrailFile, What, With, frames, has_to_end, minutes_left, time,
};
use openctrl_core::taking::Of;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// So often somebody looks at the windows.
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// So long a browser may take until it says which page it shows. Until then the window counts as hidden.
const PAGE: Duration = Duration::from_secs(2);
/// So many seconds before it begins, everything is opened. A wireless headset and a camera need some.
const SOON: u32 = 20;
/// At least so often it sees whether it has to end.
const TICK: Duration = Duration::from_millis(50);
/// So often it looks at the disk and writes down what is new.
const KEEP_HOUSE: Duration = Duration::from_secs(1);
/// A pulled plug costs about so much.
const SECURE: Duration = Duration::from_secs(5);
/// Some sounds arrive late. At the end it waits for them, but not longer than this.
const LATE: Duration = Duration::from_millis(500);
/// If nothing may be seen for so long in the beginning, the video begins with a covered picture. The sounds are waiting for one.
const NO_PICTURE: Duration = Duration::from_secs(1);
/// So much memory the pictures take that wait for the next look, in bytes. With less room a slow look costs more of them.
const WAITING: usize = 128 << 20;
/// But so many can wait, however large they are, and more than that are of no use.
const WAIT: std::ops::RangeInclusive<usize> = 8..=30;
/// After so many looks without an answer the person is told why there is no picture.
const BLIND: u32 = 10;
const PICTURES_OF_CAMERA: u32 = 30;
/// Of a recording that has only sound.
const BLACK_SIZE: (u32, u32) = (640, 360);

/// From the countdown to the finished files.
pub(super) fn record(shared: &Arc<Shared>, sources: &Arc<dyn Sources>, job: &Job) -> Over {
    let mut worker = match Worker::open(shared, sources, job) {
        Ok(worker) => worker,
        // Whoever stopped it meanwhile does not want to know.
        Err(_) if shared.ended().is_some() => return Over::Nothing(None),
        Err(trouble) => return Over::Nothing(Some(trouble.to_string())),
    };
    worker.run(&**sources);
    worker.finish()
}

struct Worker {
    shared: Arc<Shared>,
    pieces: Pieces,
    /// Nothing if there is only sound.
    subject: Option<Subject>,
    files: Files,
    beside: Beside,
    looking: Option<JoinHandle<()>>,
    guard: Guard<Frame>,
    rested: Rested<Frame>,
    gaps: Gaps,
    fresh: Fresh,
    pointer: Hovering,
    has_picture: bool,
    /// How often nobody could say what was there, one after the other.
    blind: u32,
    /// Up to when everything arrived, by the clock: looks, my voice, and the computer.
    until: [Duration; 3],
    next_house: Duration,
}

/// So many pictures of this size wait for the next look.
fn room_for(width: u32, height: u32) -> usize {
    let one = width as usize * height as usize * 4;
    (WAITING / one.max(1)).clamp(*WAIT.start(), *WAIT.end())
}

/// The folder while it is written. If the recording never began, it takes itself back.
struct Files {
    has_begun: bool,
    recording: Recording,
    screen: Option<Writer>,
    camera: Option<Writer>,
    trail: Option<TrailFile>,
    securing: Option<(Sender<()>, JoinHandle<()>)>,
    /// The folder is in use until all files are closed, so this is the last one.
    _in_use: InUse,
}

impl Files {
    fn create(job: &Job, with: With, subject: Option<&Subject>) -> Result<Files, Trouble> {
        let (width, height) = subject.map_or(BLACK_SIZE, |it| (it.width, it.height));
        let recorded = Recorded {
            kind: subject.map_or(Kind::Sound, |it| it.kind),
            app: subject.map_or_else(String::new, |it| it.app.name.clone()),
            title: subject.map_or_else(String::new, |it| it.title.clone()),
            began: keep::now(),
            width,
            height,
            scale: subject.map_or(1.0, |it| width as f32 / it.place.width.max(1.0)),
            tracks: with.into(),
            ..Recorded::default()
        };
        let format = Format {
            width,
            height,
            rate: subject.map_or(1, |it| it.rate),
            sounds: recorded.tracks.channels(),
            pace: Pace::Live,
        };
        let recording = Recording::create(&job.among, recorded)?;
        let mut files = Files {
            has_begun: false,
            _in_use: InUse::new(recording.folder()),
            recording,
            screen: None,
            camera: None,
            trail: None,
            securing: None,
        };
        files.screen = Some(Writer::new(&files.recording.screen(), &format)?);
        if with.pointer {
            files.trail = Some(files.recording.new_trail()?);
        }
        Ok(files)
    }

    fn open_camera(&mut self, width: u32, height: u32) -> Result<(), Trouble> {
        let format = Format {
            width,
            height,
            rate: PICTURES_OF_CAMERA,
            sounds: Vec::new(),
            pace: Pace::Live,
        };
        self.camera = Some(Writer::new(&self.recording.camera(), &format)?);
        Ok(())
    }

    /// Again and again, on a thread of its own, because a disk can take long for it.
    fn secure(&mut self) {
        let files = self.all();
        let (end, ended) = channel();
        let work = move || {
            while ended.recv_timeout(SECURE) == Err(RecvTimeoutError::Timeout) {
                for file in &files {
                    let _ = disk::secure(file); // tried again in some seconds
                }
            }
        };
        let thread = thread::Builder::new().name("recording to disk".into());
        // Without it a pulled plug costs more, and everything else works.
        self.securing = thread.spawn(work).ok().map(|thread| (end, thread));
    }

    /// Those that are not replaced as a whole.
    fn all(&self) -> Vec<PathBuf> {
        let recording = &self.recording;
        let all = [recording.screen(), recording.camera(), recording.pointer()];
        all.into_iter().filter(|it| it.exists()).collect()
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        if let Some((end, thread)) = self.securing.take() {
            drop(end);
            let _ = thread.join(); // it has nothing to say
        }
        (self.screen, self.camera, self.trail) = (None, None, None);
        if !self.has_begun {
            let _ = self.recording.clone().take_back(); // at worst some of its files stay
        }
    }
}

/// A window of its own of which there may be no picture. Without this, the video would be gray from its beginning to its end.
///
/// Gives back the title of the window, if nothing hidden has it: one look before it and one after it found nothing, as with the
/// pictures. Otherwise it is empty.
fn refuse_hidden(
    shared: &Shared,
    sources: &dyn Sources,
    subject: &Subject,
    lookout: &mut dyn Lookout,
) -> Result<String, Trouble> {
    let Of::Window(itself) = subject.of else {
        return Ok(String::new()); // what is hidden is kept out of it, and the rest can be seen
    };
    if let Some(why) = shared.lock().rules.hides(&subject.app, None) {
        return Err(Trouble::Refused(why));
    }
    let until = shared.clock.now() + PAGE;
    let mut title = None;
    loop {
        let rules = shared.lock().rules.clone();
        let is_hidden = lookout
            .look(&rules)
            .map(|kept| kept.iter().any(|it| it.number == itself));
        if shared.ended().is_some() {
            return Ok(String::new());
        }
        if is_hidden == Ok(false) {
            if let Some(title) = title {
                return Ok(title);
            }
            title = Some(sources.title(itself).unwrap_or_default());
            continue;
        }
        title = None;
        if shared.clock.now() >= until {
            // If nobody can see the windows at all, the person is told while it records, and it may get better.
            return match is_hidden {
                Ok(_) => Err(Trouble::Refused(HIDDEN_PAGE.into())),
                Err(_) => Ok(String::new()),
            };
        }
        shared.sleep(LOOK_EVERY);
    }
}

/// A countdown can last ten minutes, and nobody is to be heard or seen in all that time. Waits until everything has to be opened, and
/// says whether it had to.
fn wait_until_soon(shared: &Shared) -> Result<bool, Trouble> {
    let mut has_waited = false;
    loop {
        shared.heed_the_signal();
        match shared.state().phase {
            Phase::GetsReady(left) if left > SOON => shared.sleep(LOOK_EVERY),
            // Nobody is told, because they stopped it.
            Phase::Ends => return Err(Trouble::Failed(End::Stopped.in_words().into())),
            _ => return Ok(has_waited),
        }
        has_waited = true;
    }
}

const HIDDEN_PAGE: &str = "This window shows a page that you hid from openctrl, or a page whose address openctrl cannot see. Bring it \
                           to the front or open another page, and say it again";

impl Worker {
    /// Opens everything, which takes some seconds at worst. If one thing fails that the person wanted, there is no recording: nobody
    /// should talk for half an hour and find out then that the microphone was off. What the person has not allowed is another matter.
    /// They said no themselves, so it does without that and says so.
    fn open(
        shared: &Arc<Shared>,
        sources: &Arc<dyn Sources>,
        job: &Job,
    ) -> Result<Worker, Trouble> {
        let mut subject = match job.what {
            What::OnlySound => None,
            _ => Some(sources.subject(&job.what)?),
        };
        shared.lock().state.kind = subject.as_ref().map_or(Kind::Sound, |it| it.kind);
        // First of all, so that not even the microphone is on for a window that is refused.
        let mut lookout = match &subject {
            Some(subject) => Some(sources.lookout(subject)?),
            None => None,
        };
        let mut refuse_hidden = || {
            if let Some((subject, lookout)) = subject.as_mut().zip(lookout.as_mut()) {
                subject.title = refuse_hidden(shared, &**sources, subject, &mut **lookout)?;
            }
            Ok::<_, Trouble>(())
        };
        refuse_hidden()?;
        let pieces = Pieces::new(shared.clock);
        let mut beside = Beside::new(shared, sources, &pieces)?;
        if wait_until_soon(shared)? {
            refuse_hidden()?; // much can have changed
        }
        let camera = beside.open(job, &pieces)?;
        let with = shared.lock().state.with;
        let mut files = Files::create(job, with, subject.as_ref())?;
        let folder = files.recording.folder().to_owned();
        if has_to_end(Duration::ZERO, sources.room(&folder)).is_some() {
            return Err(Trouble::NoRoom);
        }
        if let Some((width, height)) = camera {
            files.open_camera(width, height)?;
        }
        let looking = match subject.as_ref().zip(lookout) {
            Some((subject, lookout)) => {
                let screen = sources.screen(subject, &pieces)?;
                Some(look(shared, &pieces, screen, lookout)?)
            }
            None => None,
        };
        files.secure();
        shared.lock().folder = Some(folder);
        let Recorded { width, height, .. } = files.recording.recorded;
        let place = subject.as_ref().map(|it| it.place).unwrap_or_default();
        let pointer = Pointer::new(place, (width, height));
        Ok(Worker {
            shared: shared.clone(),
            pieces,
            pointer: Hovering::new(pointer, shared.clock.now()),
            subject,
            files,
            beside,
            looking,
            guard: Guard::new(room_for(width, height)),
            rested: Rested::new(),
            gaps: Gaps::default(),
            fresh: Fresh::default(),
            has_picture: false,
            blind: 0,
            until: [Duration::ZERO; 3],
            next_house: Duration::ZERO,
        })
    }

    fn run(&mut self, sources: &dyn Sources) {
        loop {
            if let Some(piece) = self.pieces.next(TICK) {
                self.take(piece);
            }
            self.shared.heed_the_signal();
            if self.shared.begin() {
                self.files.has_begun = true;
                self.files.recording.recorded.began = keep::now();
                self.write_down();
            }
            self.pointer_since();
            let now = self.shared.clock.now();
            if let Some((_, end)) = self.shared.ended() {
                if self.is_complete(end) || now >= end + LATE {
                    return;
                }
                continue;
            }
            let length = self.length();
            self.shared.end_in_time(None);
            if !self.has_picture && length >= NO_PICTURE
                || self.subject.is_none() && !length.is_zero()
            {
                self.cover_everything();
            }
            self.look_for_new_pictures(now);
            if now >= self.next_house {
                self.next_house = now + KEEP_HOUSE;
                self.keep_house(sources, length);
            }
        }
    }

    /// Or the person talks about what one cannot see in the video, and nobody tells them.
    fn look_for_new_pictures(&mut self, now: Duration) {
        // If nobody can look at the windows, they know it already.
        let is_wanted =
            self.subject.is_some() && self.recorded(now).is_some() && self.blind < BLIND;
        if let Some(words) = self.fresh.tells(now, is_wanted) {
            self.shared.note(Source::Screen, words.into());
        }
    }

    /// Whether everything that happened before the end has arrived.
    fn is_complete(&self, end: Duration) -> bool {
        let tracks = self.files.recording.recorded.tracks;
        let [looked, voice, computer] = self.until.map(|it| it >= end);
        (looked || self.subject.is_none())
            && (voice || !tracks.voice)
            && (computer || !tracks.computer)
    }

    fn length(&self) -> Duration {
        let now = self.shared.clock.now();
        self.shared.lock().course.length(now)
    }

    fn take(&mut self, piece: Piece) {
        match piece {
            Piece::Screen(frame) => {
                let at = frame.picture.time;
                self.pointer.moves_to(at, frame.place);
                match self.recorded(at) {
                    Some(_) => self.fresh.came(self.shared.clock.now()),
                    None => self.rested.came(at),
                }
                self.guard
                    .add(at, frame.drawn, frame.without.clone(), frame);
            }
            Piece::Looked(Some(check)) => {
                (self.until[0], self.blind) = (check.from, 0);
                self.pointer_since();
                let shared = self.shared.clone();
                let recorded = |at| shared.lock().course.recorded(at).map(Millis::from);
                for event in self.pointer.looked(&check, recorded) {
                    self.point(event);
                }
                for allowed in self.guard.checked(check) {
                    self.picture(allowed);
                }
            }
            Piece::Looked(None) => {
                self.guard.unknown();
                self.blind += 1;
                if self.blind == BLIND {
                    self.shared.note(Source::Screen, NOT_SEEN.into());
                }
            }
            Piece::Voice(sound) => self.sound(Track::Voice, &sound),
            Piece::Computer(sound) => self.sound(Track::Computer, &sound),
            Piece::Camera(mut picture) => {
                let Some(at) = self.recorded(picture.time) else {
                    return;
                };
                self.gaps.picture(at.into());
                picture.time = Millis::whole(at);
                let done = self.files.camera.as_ref().map(|it| it.picture(picture));
                if let Some(Err(why)) = done {
                    self.shared.lose(Source::Camera, why.to_string());
                }
            }
            Piece::Pointer { at, x, y, what } => self.pointer.says(at, (x, y), what),
            Piece::Gone => {
                self.shared.end(End::Gone);
            }
            Piece::Note(about, words) => self.shared.note(about, words),
            Piece::Back(source, words) => self.shared.find(source, words),
            Piece::Lost(Source::Screen, why) => {
                if self.shared.end(End::Broken) {
                    self.shared.note(Source::Screen, why);
                }
            }
            Piece::Lost(source, why) => {
                if source == Source::Camera {
                    self.gaps.lost();
                }
                self.shared.lose(source, why);
                self.beside.lost(source);
            }
        }
    }

    fn recorded(&self, at: Duration) -> Option<Duration> {
        self.shared.lock().course.recorded(at)
    }

    /// Something could not be written into the video.
    fn check(&self, done: Result<(), video::Trouble>) {
        let Err(why) = done else {
            return;
        };
        match why {
            video::Trouble::NoSpace => {
                self.shared.end(End::NoRoom);
            }
            why => {
                if self.shared.end(End::Broken) {
                    self.shared.note(Source::Screen, why.to_string());
                }
            }
        }
    }

    /// What must not be seen is gone before it gets anywhere else.
    fn picture(&mut self, allowed: Allowed<Frame>) {
        let Some(at) = self.recorded(allowed.at) else {
            self.rested.may_be_seen(allowed);
            return;
        };
        self.begin_with_the_screen(at);
        self.write_allowed(at, allowed);
    }

    /// If nothing was seen yet since the recording began or went on.
    fn begin_with_the_screen(&mut self, until: Duration) {
        let shared = self.shared.clone();
        let recorded = |from, to| shared.lock().course.pieces(from, to);
        if let Some((at, allowed)) = self.rested.goes_on(recorded)
            && at < until
        {
            self.write_allowed(at, allowed);
        }
    }

    fn write_allowed(&mut self, at: Duration, allowed: Allowed<Frame>) {
        let Some(mut picture) = allowed.frame.covered(&allowed.cover) else {
            return;
        };
        picture.time = Millis::whole(at);
        self.fresh.got_in(self.shared.clock.now());
        self.write(picture);
    }

    fn write(&mut self, picture: Picture) {
        self.has_picture = true;
        if let Some(writer) = &self.files.screen {
            self.check(writer.picture(picture));
        }
    }

    /// Black if there is only sound.
    fn cover_everything(&mut self) {
        if self.has_picture {
            return;
        }
        let Recorded { width, height, .. } = self.files.recording.recorded;
        let Color(red, green, blue) = match self.subject {
            Some(_) => COVER,
            None => Color(0, 0, 0),
        };
        let pixels = [blue, green, red, 255].repeat(width as usize * height as usize);
        self.write(Picture {
            time: Duration::ZERO,
            width,
            height,
            pixels,
        });
    }

    fn sound(&mut self, track: Track, sound: &Sound) {
        let tracks = self.files.recording.recorded.tracks;
        let Some(number) = tracks.number(track) else {
            return;
        };
        let channels = usize::from(tracks.channels()[number]);
        let until = sound.time + time((sound.samples.len() / channels) as u64);
        self.until[match track {
            Track::Voice => 1,
            Track::Computer => 2,
        }] = until;
        self.shared.heard(track, level(&sound.samples));
        let parts = self.shared.lock().course.pieces(sound.time, until);
        for part in parts {
            let samples = |length: Duration| frames(length) as usize * channels;
            let wanted = sound.samples.iter().skip(samples(part.skip));
            let piece = Sound {
                time: part.at,
                samples: wanted.take(samples(part.length)).copied().collect(),
            };
            if let Some(writer) = &self.files.screen {
                self.check(writer.sound(number, &piece));
            }
        }
    }

    /// Where the pointer stands while it begins, and while it goes on after a pause.
    fn pointer_since(&mut self) {
        let since = self.shared.lock().course.since();
        if let Some(event) = self.pointer.records_since(since) {
            self.point(event);
        }
    }

    fn point(&mut self, event: Event) {
        let added = self.files.trail.as_mut().map(|trail| trail.add(&event));
        if let Some(Err(why)) = added {
            self.files.trail = None;
            self.shared
                .lose(Source::Pointer, Trouble::from(why).to_string());
        }
    }

    fn keep_house(&mut self, sources: &dyn Sources, length: Duration) {
        if let Some(Err(why)) = self.files.trail.as_mut().map(TrailFile::flush) {
            self.files.trail = None;
            self.shared
                .lose(Source::Pointer, Trouble::from(why).to_string());
        }
        self.write_down();
        let room = sources.room(self.files.recording.folder());
        let written = self.files.recording.bytes();
        let at = self.shared.clock.now();
        let is_away = self.shared.lock().course.is_left_alone(at);
        self.beside.person_is_away(is_away);
        let mut now = self.shared.lock();
        now.state.minutes_left = room.map(|it| minutes_left(it, written, length));
        now.state.left_out = self.left_out();
        drop(now);
        self.shared.end_in_time(room);
    }

    fn left_out(&self) -> u64 {
        let writer = self.files.screen.as_ref().map_or(0, Writer::left_out);
        self.guard.left_out() + self.pieces.left_out() + writer
    }

    /// If there is something new that a crash should not take along.
    fn write_down(&mut self) {
        let before = self.files.recording.recorded.clone();
        self.update();
        if self.files.recording.recorded != before
            && let Err(why) = self.files.recording.write()
        {
            let end = match Trouble::from(why) {
                Trouble::NoRoom => End::NoRoom,
                _ => End::Broken,
            };
            self.shared.end(end);
        }
    }

    fn update(&mut self) {
        let length = self.length().into();
        let now = self.shared.lock();
        let recorded = &mut self.files.recording.recorded;
        recorded.pauses = now.course.pauses().into();
        recorded.own_commands = now.course.own_commands().to_vec().into();
        recorded.marks = now.course.marks().to_vec().into();
        recorded.without_camera = self.gaps.now(length, now.course.ended().is_some()).into();
    }

    /// Completes the files. Whatever fails now, what was written stays.
    fn finish(mut self) -> Over {
        self.beside.close();
        if let Some(looking) = self.looking.take() {
            let _ = looking.join(); // its last look waits in the line
        }
        while let Some(piece) = self.pieces.next(Duration::ZERO) {
            self.take(piece);
        }
        let length = self.length();
        let why = self.shared.ended().map_or(End::Broken, |it| it.0);
        if length.is_zero() {
            let notes = self.shared.lock().state.notes.pop();
            let words = notes.map_or_else(|| why.in_words().into(), |it| it.words);
            self.files.has_begun = false; // and so nothing is left of them
            return Over::Nothing((why != End::Stopped).then_some(words));
        }
        self.begin_with_the_screen(length);
        self.cover_everything();
        let is_whole = self.complete_screen(length);
        if let Some(writer) = self.files.camera.take()
            && let Err(why) = writer.finish(length)
        {
            self.shared.lose(Source::Camera, why.to_string());
        }
        if let Some(mut trail) = self.files.trail.take()
            && let Err(why) = trail.to_disk()
        {
            self.shared
                .lose(Source::Pointer, Trouble::from(why).to_string());
        }
        self.update();
        let left_out = self.left_out();
        let recording = &mut self.files.recording;
        if is_whole {
            recording.recorded.length = length.into();
            recording.recorded.end = Some(why);
        } // otherwise whoever opens it finds out how long it is, as after a crash
        // No picture came, so the file is not there.
        recording.recorded.tracks.camera &= recording.camera().exists();
        let folder = recording.folder().to_owned();
        if let Err(why) = recording.write() {
            // Then it is opened as after a crash, too.
            self.shared
                .note(Source::Screen, Trouble::from(why).to_string());
        }
        for file in self.files.all() {
            let _ = disk::secure(&file); // it is written, and the system does it a little later
        }
        let mut now = self.shared.lock();
        now.state.left_out = left_out;
        match now.course.is_unwanted() {
            true => Over::ThrownAway(folder),
            false => Over::Kept(folder, why),
        }
    }

    /// False if something of the end is missing in the file. The person is told, whatever ended the recording.
    fn complete_screen(&mut self, length: Duration) -> bool {
        let writer = self.files.screen.take();
        let Some(Err(why)) = writer.map(|it| it.finish(length)) else {
            return true;
        };
        let words = why.to_string();
        // It may have ended just because of that.
        let is_told = |it: &Note| it.about == Source::Screen && it.words == words;
        let is_told = self.shared.lock().state.notes.iter().any(is_told);
        if !is_told {
            self.shared
                .note(Source::Screen, format!("{NO_END}. {words}"));
        }
        false
    }
}

const NO_END: &str =
    "The end of this video could not be written, and everything before it is there";

const NOT_SEEN: &str = "openctrl cannot see which windows are open. Until it can, the video shows no new pictures, because something \
                        hidden could be on them";

/// Somebody may have opened a password manager there.
const PAGE_KEPT_OUT: &str = "openctrl cannot see which page your browser shows. Until it can, this window is not in the video";
const PAGE_SEEN: &str = "openctrl cannot see which page your browser shows. If it is one with your passwords, it can be seen in the \
                         video";

/// Looks at the windows until the end, and once after it, because the last pictures wait for that.
fn look(
    shared: &Arc<Shared>,
    pieces: &Pieces,
    mut screen: Box<dyn Screen>,
    mut lookout: Box<dyn Lookout>,
) -> Result<JoinHandle<()>, Trouble> {
    let (shared, pieces) = (shared.clone(), pieces.clone());
    let clock = shared.clock;
    let work = move || {
        let (mut without, mut is_told): (Vec<u64>, _) = (Vec::new(), false);
        loop {
            let is_last = shared.ended().is_some();
            let rules = shared.lock().rules.clone();
            let from = clock.now();
            let hidden = lookout.look(&rules);
            let to = clock.now();
            if let Ok(hidden) = &hidden {
                let mut windows: Vec<u64> = hidden.iter().map(|it| it.number).collect();
                windows.sort_unstable();
                if windows != without {
                    screen.leave_out(&windows);
                    without = windows;
                }
            }
            let check = hidden.map(|hidden| Check { from, to, hidden });
            pieces.give(Piece::Looked(check.ok()));
            if !is_told && lookout.misses_a_page() {
                is_told = true;
                let is_alone = shared.lock().state.kind == Kind::Window;
                let words = match is_alone || !rules.hidden.is_empty() {
                    true => PAGE_KEPT_OUT,
                    false => PAGE_SEEN,
                };
                pieces.give(Piece::Note(Source::Screen, words.into()));
            }
            if is_last {
                return;
            }
            shared.sleep(LOOK_EVERY.saturating_sub(to - from));
        }
    };
    let thread = thread::Builder::new().name("recording windows".into());
    thread
        .spawn(work)
        .map_err(|why| Trouble::Failed(why.to_string()))
}
