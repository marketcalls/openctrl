//! Plays a video from a file: reads ahead on threads of its own, gives the sound to the loudspeaker, and has the picture for this
//! moment.

use super::cuts::Cuts;
use super::feed::{Feed, Film, Reel, Screen};
use super::player::{Player, Wanted};
use super::speaker::Speaker;
use super::track::frames;
use super::{About, Picture, Pictures, Reader, Sounds, Trouble};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// A video in a window. Everything but [`open`](Show::open) returns at once, so the UI thread may use it.
///
/// The window asks for [`picture`](Show::picture), draws it if there is a new one, and asks again after
/// [`until_next`](Show::until_next).
pub struct Show {
    shared: Arc<Shared>,
    about: About,
    threads: Vec<JoinHandle<()>>,
}

/// So many pictures are ready. They take 8 MB each in a usual video.
const PICTURES: usize = 4;
/// So often a window asks while it waits for the first picture after a jump.
const SOON: Duration = Duration::from_millis(8);
/// The threads look up after this time, if nobody wakes them.
const LOOK_UP: Duration = Duration::from_millis(250);
/// A loudspeaker that asks for nothing for so long is broken, and the video would stand still with it.
const DEAF: Duration = Duration::from_secs(2);
/// Pictures that are later than this are given up, and it goes on a little ahead of the sound.
const TOO_LATE: Duration = Duration::from_millis(500);

struct Shared {
    state: Mutex<State>,
    /// Somebody said something, or something was used up.
    changed: Condvar,
    /// All times are counted from here.
    began: Instant,
    file: PathBuf,
    has_speaker: bool,
}

struct State {
    player: Player,
    screen: Screen,
    /// The pictures have to begin again, because of a jump or another size.
    turn: u64,
    /// No larger than this. Nothing for the size of the video.
    at_most: Option<(u32, u32)>,
    trouble: Option<Trouble>,
    /// When the loudspeaker asked for sound the last time.
    asked: Duration,
    is_over: bool,
}

impl Show {
    /// Stands at the beginning. Reads the file, so not on the UI thread.
    pub fn open(file: &Path) -> Result<Show, Trouble> {
        Show::begin(file, true)
    }

    /// The same without any sound, also if the computer has a loudspeaker.
    pub fn open_silently(file: &Path) -> Result<Show, Trouble> {
        Show::begin(file, false)
    }

    fn begin(file: &Path, has_speaker: bool) -> Result<Show, Trouble> {
        let about = Reader::open(file)?.about().clone();
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                player: Player::new(about.length, about.sounds.len()),
                screen: Screen::new(PICTURES),
                turn: 0,
                at_most: None,
                trouble: None,
                asked: Duration::ZERO,
                is_over: false,
            }),
            changed: Condvar::new(),
            began: Instant::now(),
            file: file.to_owned(),
            has_speaker,
        });
        let mut show = Show {
            shared: shared.clone(),
            about,
            threads: Vec::new(),
        };
        // If the second one cannot start, dropping the show ends the first.
        for (name, work) in [
            ("video pictures", show_pictures as Work),
            ("video sound", play_sound),
        ] {
            show.threads.push(start(name, &shared, work)?);
        }
        Ok(show)
    }

    pub fn about(&self) -> &About {
        &self.about
    }

    /// From the beginning again, if it was at the end.
    pub fn play(&self) {
        self.change(|player, _| player.play());
    }

    pub fn pause(&self) {
        self.change(|player, _| player.pause());
    }

    /// It stops by itself at the end.
    pub fn plays(&self) -> bool {
        self.shared.lock().player.plays()
    }

    /// To a time of what one sees. Goes on playing if it plays.
    pub fn go_to(&self, seen: Duration) {
        self.change(|player, _| player.go_to(seen));
    }

    /// Leaves out exactly these parts of the file from now on. None at all brings everything back.
    pub fn cut_out(&self, parts: &[Range<Duration>]) {
        self.change(|player, now| player.cut_out(parts, now));
    }

    /// What is left, and how its times fit to those of the file.
    pub fn cuts(&self) -> Cuts {
        self.shared.lock().player.cuts().clone()
    }

    /// From 0, which is off, over 1, which is as it was recorded, to 4.
    pub fn set_loudness(&self, track: usize, loudness: f32) {
        self.change(|player, _| player.set_loudness(track, loudness));
    }

    pub fn loudness(&self, track: usize) -> f32 {
        self.shared.lock().player.loudness(track)
    }

    /// How long it is without the parts that are cut out.
    pub fn length(&self) -> Duration {
        self.shared.lock().player.length()
    }

    /// Which moment one hears and sees, counted without the parts that are cut out.
    pub fn time(&self) -> Duration {
        self.shared.lock().player.time(self.shared.now())
    }

    /// The pictures come no larger than this from now on. A small window needs much less work then.
    pub fn fit_into(&self, width: u32, height: u32) {
        let mut state = self.shared.lock();
        let at_most = Some((width, height));
        if state.at_most != at_most {
            state.at_most = at_most;
            state.start_pictures_again();
            drop(state);
            self.shared.changed.notify_all();
        }
    }

    /// The picture of this moment, if it is another one than before.
    pub fn picture(&self) -> Option<Picture> {
        let now = self.shared.now();
        let mut state = self.shared.lock();
        let time = state.player.time(now);
        let picture = state.screen.due(time);
        drop(state);
        if picture.is_some() {
            self.shared.changed.notify_all();
        }
        picture
    }

    /// When to ask again. Nothing if the picture stays until somebody does something.
    pub fn until_next(&self) -> Option<Duration> {
        let now = self.shared.now();
        let state = self.shared.lock();
        if state.trouble.is_some() {
            return None;
        }
        let time = state.player.time(now);
        match state.screen.next() {
            _ if state.screen.is_waiting() => Some(SOON),
            Some(next) if state.player.plays() || next <= time => Some(
                next.saturating_sub(time)
                    .clamp(Duration::from_millis(1), LOOK_UP),
            ),
            None if state.player.plays() => Some(SOON),
            _ => None,
        }
    }

    /// How many pictures nobody saw, because the computer was too slow.
    pub fn missed(&self) -> u64 {
        self.shared.lock().screen.missed()
    }

    /// Why it does not go on.
    pub fn trouble(&self) -> Option<Trouble> {
        self.shared.lock().trouble.clone()
    }

    /// Waits until the file is free, because Windows neither moves nor deletes one that is still open. Otherwise it is enough to drop
    /// the show.
    pub fn close(mut self) {
        self.shared.end();
        for thread in self.threads.drain(..) {
            let _ = thread.join(); // it has nothing to say any more
        }
    }

    fn change(&self, change: impl FnOnce(&mut Player, Duration)) {
        let mut state = self.shared.lock();
        let jumps = state.player.jumps();
        change(&mut state.player, self.shared.now());
        if state.player.jumps() != jumps {
            state.start_pictures_again();
        }
        drop(state);
        self.shared.changed.notify_all();
    }
}

impl Drop for Show {
    fn drop(&mut self) {
        self.shared.end();
    }
}

impl State {
    fn start_pictures_again(&mut self) {
        self.turn += 1;
        self.screen.clear();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> Duration {
        self.began.elapsed()
    }

    fn end(&self) {
        self.lock().is_over = true;
        self.changed.notify_all();
    }

    /// Waits until there is something to do. Nothing if it is over.
    fn wait_for<T>(&self, mut look: impl FnMut(&mut State) -> Option<T>) -> Option<T> {
        let mut state = self.lock();
        loop {
            if state.is_over {
                return None;
            }
            if let Some(found) = look(&mut state) {
                return Some(found);
            }
            let later = self.changed.wait_timeout(state, LOOK_UP);
            state = later.unwrap_or_else(PoisonError::into_inner).0;
        }
    }
}

type Work = fn(&Arc<Shared>) -> Result<(), Trouble>;

fn start(name: &str, shared: &Arc<Shared>, work: Work) -> Result<JoinHandle<()>, Trouble> {
    let shared = shared.clone();
    let run = move || {
        if let Err(trouble) = work(&shared) {
            let mut state = shared.lock();
            state.player.pause();
            state.trouble.get_or_insert(trouble);
        }
    };
    let thread = thread::Builder::new().name(name.into()).spawn(run);
    thread.map_err(|error| Trouble::Broken(error.to_string()))
}

/// The file as one thread reads it.
struct File {
    reader: Reader,
    at_most: Option<(u32, u32)>,
}

impl Film for File {
    type Pictures = Pictures;
    type Sounds = Sounds;

    fn pictures_from(&self, time: Duration) -> Result<Pictures, Trouble> {
        self.reader.pictures_from(time, self.at_most)
    }

    fn sound_from(&self, track: usize, time: Duration) -> Result<Sounds, Trouble> {
        self.reader.sound_from(track, time)
    }

    fn channels(&self) -> Vec<u16> {
        self.reader.about().sounds.clone()
    }
}

/// The pictures of one turn.
struct Run {
    turn: u64,
    cuts: Cuts,
    reel: Reel<File>,
}

fn show_pictures(shared: &Arc<Shared>) -> Result<(), Trouble> {
    let mut file = File {
        reader: Reader::open(&shared.file)?,
        at_most: None,
    };
    let rate = file.reader.about().rate;
    let (mut turn, mut run) = (None, None);
    loop {
        // Another turn begins at the place where the player is. At the end there is nothing to do until somebody jumps.
        let found = shared.wait_for(|state| match turn == Some(state.turn) {
            true => (state.screen.has_room() && run.is_some()).then_some(None),
            false => {
                let place = state.player.time(shared.now());
                let cuts = state.player.cuts().clone();
                Some(Some((state.turn, state.at_most, cuts, place)))
            }
        });
        let Some(found) = found else {
            return Ok(());
        };
        if let Some((new, at_most, cuts, place)) = found {
            turn = Some(new);
            file.at_most = at_most;
            // At the end one sees the last picture.
            let place = frames(place).min(cuts.frames().saturating_sub(1));
            let reel = Reel::new(cuts.clone(), place);
            run = Some(Run {
                turn: new,
                cuts,
                reel,
            });
        }
        let Some(now) = run.as_mut() else {
            continue;
        };
        let next = now.reel.next(&file)?;
        let mut state = shared.lock();
        if now.turn != state.turn {
            continue;
        }
        let Some((seen, picture)) = next else {
            state.screen.end();
            run = None;
            continue;
        };
        let time = state.player.time(shared.now());
        let late = time.saturating_sub(seen);
        state.screen.add(seen, picture);
        if late > TOO_LATE && state.player.plays() {
            let skipped = (late + TOO_LATE / 2).as_secs_f32() * rate;
            state.screen.skip(skipped as u64);
            now.reel = Reel::new(now.cuts.clone(), frames(time + TOO_LATE / 2));
        }
    }
}

/// What the thread for the sound has to do.
enum Task {
    Play,
    /// The loudspeaker is gone or does not ask any more.
    Replace,
    StandStill,
    Read(Wanted, Cuts),
}

/// The loudspeaker, if it is needed.
#[derive(Default)]
struct Sounding {
    speaker: Option<Speaker>,
    plays: bool,
    /// How many of them did not ask for sound since it plays.
    deaf: u32,
}

impl Sounding {
    fn task(&self, state: &State, now: Duration) -> Option<Task> {
        let plays = state.player.plays();
        if plays != self.plays {
            // What is on its way is still heard.
            return match plays {
                true => Some(Task::Play),
                false => state.player.is_heard(now).then_some(Task::StandStill),
            };
        }
        let is_lost = self.speaker.as_ref().is_some_and(Speaker::is_lost);
        if plays && (is_lost || now.saturating_sub(state.asked) > DEAF) {
            return Some(Task::Replace);
        }
        let wanted = state.player.wants()?;
        Some(Task::Read(wanted, state.player.cuts().clone()))
    }

    fn open(&mut self, shared: &Arc<Shared>) {
        // A device that only one program may use would be busy before the old one is closed.
        drop(self.speaker.take());
        let has_speaker = shared.has_speaker && self.deaf < 2;
        self.speaker = Some(open_speaker(shared, has_speaker));
        let mut state = shared.lock();
        state.asked = shared.now();
    }
}

fn play_sound(shared: &Arc<Shared>) -> Result<(), Trouble> {
    let file = File {
        reader: Reader::open(&shared.file)?,
        at_most: None,
    };
    let mut sounding = Sounding::default();
    let mut feed: Option<(u64, Feed<File>)> = None;
    while let Some(task) = shared.wait_for(|state| sounding.task(state, shared.now())) {
        match task {
            Task::Play => {
                shared.lock().asked = shared.now();
                match &sounding.speaker {
                    Some(speaker) if !speaker.is_lost() => speaker.stand_still(false),
                    _ => sounding.open(shared),
                }
                sounding.plays = true;
            }
            Task::Replace => {
                sounding.deaf += 1;
                sounding.open(shared);
            }
            Task::StandStill => {
                // The next time there may be a real one.
                let speaker = sounding.speaker.take();
                sounding.speaker = speaker.filter(Speaker::is_real);
                if let Some(speaker) = &sounding.speaker {
                    speaker.stand_still(true);
                }
                (sounding.plays, sounding.deaf) = (false, 0);
            }
            Task::Read(wanted, cuts) => {
                let (_, feed) = match feed.take().filter(|it| it.0 == wanted.jump) {
                    Some(known) => feed.insert(known),
                    None => feed.insert((wanted.jump, Feed::new(&file, cuts, wanted.from)?)),
                };
                let block = feed.next(&file)?;
                shared.lock().player.take(wanted, block);
            }
        }
    }
    Ok(())
}

fn open_speaker(shared: &Arc<Shared>, has_speaker: bool) -> Speaker {
    let fill = |shared: &Arc<Shared>| {
        let shared = shared.clone();
        move |out: &mut [f32], delay: Duration| {
            let now = shared.now();
            let mut state = shared.lock();
            state.asked = now;
            state.player.fill(out, now + delay);
            drop(state);
            shared.changed.notify_all();
        }
    };
    let lost = {
        let shared = shared.clone();
        move || shared.changed.notify_all()
    };
    let real = match has_speaker {
        true => Speaker::open(fill(shared), lost).ok(),
        false => None,
    };
    real.unwrap_or_else(|| Speaker::nobody(fill(shared)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::Pace;
    use crate::video::tests::{Folder, SIZE, number, time_of, write};
    use std::{fs, thread};

    /// A busy computer may take its time, but something is wrong after this.
    const LIMIT: Duration = Duration::from_secs(60);

    /// Nothing if there is no part for videos. All of them are silent.
    fn show(folder: &Folder, seconds: u32) -> Option<Show> {
        let file = folder.file("show.mp4");
        write(&file, Pace::Patient, seconds)?;
        Some(Show::open_silently(&file).unwrap())
    }

    /// As a window does it, until `done`. Says the numbers that it saw.
    fn watch(show: &Show, done: impl Fn(&Show, &[u32]) -> bool) -> Vec<u32> {
        let (began, mut seen) = (Instant::now(), Vec::new());
        while !done(show, &seen) {
            assert!(
                began.elapsed() < LIMIT,
                "saw {seen:?}, {:?}",
                show.trouble()
            );
            if let Some(picture) = show.picture() {
                let now = show.cuts().in_file(show.time());
                assert!(picture.time <= now + Duration::from_millis(1), "too early");
                seen.push(number(&picture, SIZE));
            }
            thread::sleep(show.until_next().unwrap_or(SOON));
        }
        seen
    }

    fn ended(show: &Show, seen: &[u32]) -> bool {
        !show.plays() && !seen.is_empty() && show.until_next().is_none()
    }

    fn one(_: &Show, seen: &[u32]) -> bool {
        !seen.is_empty()
    }

    #[test]
    fn a_video_plays_from_the_beginning_to_the_end() {
        let folder = Folder::new();
        let Some(show) = show(&folder, 2) else {
            return;
        };
        assert_eq!(watch(&show, one), [0]);
        assert_eq!(show.until_next(), None, "nothing happens before it plays");
        let began = Instant::now();
        show.play();
        let seen = watch(&show, ended);
        let took = began.elapsed();
        assert!(took > Duration::from_millis(1_900), "{took:?} is too fast");
        assert!(seen.is_sorted_by(|one, next| one < next), "{seen:?}");
        assert_eq!(seen.last(), Some(&59));
        println!(
            "{} pictures in {took:?}, {} missed",
            seen.len(),
            show.missed()
        );
        assert!(seen.len() == 59 || show.missed() > 0);
        // Playing again begins at the beginning.
        show.play();
        let seen = watch(&show, one);
        assert!(seen[0] < 59, "{seen:?}");
        show.close();
        fs::remove_file(folder.file("show.mp4")).unwrap();
    }

    #[test]
    fn a_jump_shows_its_picture_at_once_even_in_a_pause() {
        let folder = Folder::new();
        let Some(show) = show(&folder, 3) else {
            return;
        };
        watch(&show, one);
        for index in [70, 5, 89, 44] {
            show.go_to(time_of(index) + Duration::from_millis(5));
            assert_eq!(watch(&show, one), [index]);
            assert_eq!(show.until_next(), None);
        }
        show.go_to(Duration::MAX);
        assert_eq!(watch(&show, one), [89]);
        // A small window gets small pictures of the same moment.
        show.go_to(time_of(20));
        watch(&show, one);
        show.fit_into(100, 100);
        let began = Instant::now();
        let small = loop {
            assert!(began.elapsed() < LIMIT);
            if let Some(picture) = show.picture() {
                break picture;
            }
            thread::sleep(SOON);
        };
        assert_eq!((small.width, small.height), (100, 75));
        assert_eq!(number(&small, SIZE), 20);
    }

    #[test]
    fn what_is_cut_out_is_never_seen() {
        let folder = Folder::new();
        let Some(show) = show(&folder, 3) else {
            return;
        };
        show.cut_out(&[time_of(20)..time_of(60), Duration::ZERO..time_of(5)]);
        assert_eq!(show.length().as_millis(), 1_500);
        show.play();
        let seen = watch(&show, ended);
        assert!(
            seen.iter().all(|it| (5..20).contains(it) || *it >= 60),
            "{seen:?}"
        );
        assert_eq!(seen.last(), Some(&89));
        // Nothing is left, and that is no trouble.
        show.cut_out(&[Duration::ZERO..Duration::MAX]);
        show.play();
        assert!(!show.plays());
        assert_eq!(show.trouble(), None);
    }

    #[test]
    fn a_file_that_is_no_video_is_said() {
        let folder = Folder::new();
        let file = folder.file("words.mp4");
        fs::write(&file, "These are only words.").unwrap();
        for file in [file, folder.file("nothing.mp4")] {
            let trouble = Show::open_silently(&file).err().unwrap();
            assert!(
                matches!(trouble, Trouble::Unreadable | Trouble::Missing),
                "{trouble}"
            );
        }
    }

    /// Everything about a device, without one.
    #[test]
    fn a_loudspeaker_that_is_silent_for_too_long_is_replaced() {
        let mut state = State {
            player: Player::new(Duration::from_secs(9), 0),
            screen: Screen::new(1),
            turn: 0,
            at_most: None,
            trouble: None,
            asked: Duration::from_secs(10),
            is_over: false,
        };
        let mut sounding = Sounding::default();
        let now = Duration::from_secs(10);
        assert!(matches!(sounding.task(&state, now), Some(Task::Read(..))));
        state.player.play();
        assert!(matches!(sounding.task(&state, now), Some(Task::Play)));
        sounding.plays = true;
        assert!(matches!(
            sounding.task(&state, now + DEAF),
            Some(Task::Read(..))
        ));
        let later = now + DEAF * 2;
        assert!(matches!(sounding.task(&state, later), Some(Task::Replace)));
        state.player.pause();
        assert!(matches!(
            sounding.task(&state, later),
            Some(Task::StandStill)
        ));
    }
}
