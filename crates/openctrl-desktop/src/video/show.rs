//! Plays a video from a file: reads ahead on threads of its own, gives the sound to the loudspeaker, and has the picture for this
//! moment.

mod pictures;
mod sound;

use super::feed::Screen;
use super::player::Player;
use super::{About, Cuts, Picture, Reader, Trouble};
use pictures::show_pictures;
use sound::play_sound;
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
    has_speaker: bool,
}

struct State {
    player: Player,
    /// The video itself, and perhaps one beside it.
    views: Vec<View>,
    trouble: Option<Trouble>,
    /// When the loudspeaker asked for sound the last time.
    asked: Duration,
    is_over: bool,
}

/// The pictures of one file.
struct View {
    path: PathBuf,
    screen: Screen,
    /// Nobody reads pictures that nobody wants.
    is_on: bool,
    /// The pictures have to begin again, because of a jump or another size.
    turn: u64,
    /// When the person jumped, if that was the reason.
    jumped: Option<Duration>,
    /// How long it took the last time to find the picture after that.
    took: Duration,
    /// No larger than this. Nothing for the size of the video.
    at_most: Option<(u32, u32)>,
}

/// Which pictures of a show.
const ITSELF: usize = 0;
const BESIDE: usize = 1;

impl Show {
    /// Stands at the beginning. Reads the file, so not on the UI thread.
    pub fn open(file: &Path) -> Result<Show, Trouble> {
        Show::begin(&[file], true)
    }

    /// The same without any sound, also if the computer has a loudspeaker.
    pub fn open_silently(file: &Path) -> Result<Show, Trouble> {
        Show::begin(&[file], false)
    }

    /// With a second video of the same time, such as that of a camera. Only its pictures are of use, see
    /// [`beside`](Show::beside), and only its parts that are left of the first one.
    pub fn open_both(file: &Path, beside: &Path, has_speaker: bool) -> Result<Show, Trouble> {
        Show::begin(&[file, beside], has_speaker)
    }

    fn begin(files: &[&Path], has_speaker: bool) -> Result<Show, Trouble> {
        let file = files.first().ok_or(Trouble::Unreadable)?;
        let about = Reader::open(file)?.about().clone();
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                player: Player::new(about.length, about.sounds.len()),
                views: files.iter().map(|it| View::new(it)).collect(),
                trouble: None,
                asked: Duration::ZERO,
                is_over: false,
            }),
            changed: Condvar::new(),
            began: Instant::now(),
            has_speaker,
        });
        let mut show = Show {
            shared: shared.clone(),
            about,
            threads: Vec::new(),
        };
        // If one of them cannot start, dropping the show ends the others.
        show.threads
            .push(start("video sound", &shared, play_sound)?);
        for view in 0..files.len() {
            let work = move |shared: &Arc<Shared>| show_pictures(shared, view);
            show.threads.push(start("video pictures", &shared, work)?);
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
        let mut state = self.shared.lock();
        state.player.go_to(seen);
        state.start_pictures_again(Some(self.shared.now()));
        drop(state);
        self.shared.changed.notify_all();
    }

    /// The same for a moment at which one sees the picture that is there already. So only what lies beside it is read again.
    pub fn stand_at(&self, seen: Duration) {
        let mut state = self.shared.lock();
        state.player.go_to(seen);
        for beside in state.views.iter_mut().skip(BESIDE) {
            beside.start_again(None);
        }
        drop(state);
        self.shared.changed.notify_all();
    }

    /// 1 is as usual, and everything from a quarter to four times works. A voice stays as high as it is.
    pub fn set_speed(&self, speed: f32) {
        self.change(|player, now| player.set_speed(speed, now));
    }

    pub fn speed(&self) -> f32 {
        self.shared.lock().player.speed()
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
        self.change_view(ITSELF, |view| {
            let is_new = view.at_most != Some((width, height));
            view.at_most = Some((width, height));
            is_new
        });
    }

    /// The same for the video beside it, and whether anybody wants to see it at all.
    pub fn show_beside(&self, size: Option<(u32, u32)>) {
        self.change_view(BESIDE, |view| {
            let is_new = view.is_on != size.is_some() || view.at_most != size;
            (view.is_on, view.at_most) = (size.is_some(), size);
            is_new
        });
    }

    /// The picture of this moment, if it is another one than before.
    pub fn picture(&self) -> Option<Picture> {
        self.look(ITSELF, |screen, time| screen.due(time))
    }

    /// Some picture near this moment, if the right one is not there yet and needs long. Each of them comes once.
    pub fn rough_picture(&self) -> Option<Picture> {
        self.look(ITSELF, |screen, _| screen.rough())
    }

    /// The picture of this moment in the video beside it.
    pub fn beside(&self) -> Option<Picture> {
        self.look(BESIDE, |screen, time| screen.due(time))
    }

    fn look(
        &self,
        view: usize,
        take: impl FnOnce(&mut Screen, Duration) -> Option<Picture>,
    ) -> Option<Picture> {
        let now = self.shared.now();
        let mut state = self.shared.lock();
        let time = state.player.time(now);
        let picture = take(&mut state.views.get_mut(view)?.screen, time);
        drop(state);
        if picture.is_some() {
            self.shared.changed.notify_all();
        }
        picture
    }

    /// Whether the last picture of the video beside it is from before a jump. Not if nobody wants to see it.
    pub fn is_beside_late(&self) -> bool {
        let state = self.shared.lock();
        let beside = state.views.get(BESIDE);
        beside.is_some_and(|it| it.is_on && it.screen.is_waiting())
    }

    /// When the next picture is due that is not there yet, as far as somebody knows.
    pub fn next_picture(&self) -> Option<Duration> {
        self.shared.lock().views[ITSELF].screen.next()
    }

    /// When to ask again. Nothing if the picture stays until somebody does something.
    pub fn until_next(&self) -> Option<Duration> {
        let now = self.shared.now();
        self.shared.lock().until_next(now)
    }

    /// How many pictures nobody saw, because the computer was too slow.
    pub fn missed(&self) -> u64 {
        self.shared.lock().views[ITSELF].screen.missed()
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
            state.start_pictures_again(None);
        }
        drop(state);
        self.shared.changed.notify_all();
    }

    /// `change` says whether other pictures are needed now.
    fn change_view(&self, view: usize, change: impl FnOnce(&mut View) -> bool) {
        let mut state = self.shared.lock();
        if let Some(view) = state.views.get_mut(view)
            && change(view)
        {
            view.start_again(None);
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
    fn until_next(&self, now: Duration) -> Option<Duration> {
        if self.trouble.is_some() {
            return None;
        }
        let time = self.player.time(now);
        // What the loudspeaker has already is still to be heard at the end and after a pause, and the pictures go with it.
        let moves = self.player.plays() || !self.player.is_heard(now);
        let views = self.views.iter().filter(|it| it.is_on);
        let next = views.filter_map(|view| match view.screen.next() {
            _ if view.screen.is_waiting() || view.screen.is_late(time) => Some(SOON),
            Some(next) if moves || next <= time => Some(
                next.saturating_sub(time)
                    .div_f32(self.player.speed())
                    .clamp(Duration::from_millis(1), LOOK_UP),
            ),
            None if moves => Some(SOON),
            _ => None,
        });
        next.min()
    }

    fn start_pictures_again(&mut self, jumped: Option<Duration>) {
        for view in &mut self.views {
            view.start_again(jumped);
        }
    }
}

impl View {
    fn new(path: &Path) -> View {
        View {
            path: path.into(),
            screen: Screen::new(PICTURES),
            is_on: true,
            turn: 0,
            jumped: None,
            took: Duration::ZERO,
            at_most: None,
        }
    }

    fn start_again(&mut self, jumped: Option<Duration>) {
        self.turn += 1;
        self.jumped = jumped;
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

    /// Whether this is true up to then. Returns as soon as it is not.
    fn is_still(&self, until: Duration, look: impl Fn(&State) -> bool) -> bool {
        let mut state = self.lock();
        while !state.is_over && look(&state) {
            let left = until.saturating_sub(self.now());
            if left.is_zero() {
                return true;
            }
            let later = self.changed.wait_timeout(state, left);
            state = later.unwrap_or_else(PoisonError::into_inner).0;
        }
        false
    }
}

fn start(
    name: &str,
    shared: &Arc<Shared>,
    work: impl FnOnce(&Arc<Shared>) -> Result<(), Trouble> + Send + 'static,
) -> Result<JoinHandle<()>, Trouble> {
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

#[cfg(test)]
mod tests {
    use super::sound::{Sounding, Task};
    use super::*;
    use crate::video::Pace;
    use crate::video::player::{BLOCK, Block};
    use crate::video::tests::{Folder, SIZE, number, numbered, time_of, write};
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
    fn a_fast_video_ends_earlier_at_the_same_picture() {
        let folder = Folder::new();
        let Some(show) = show(&folder, 3) else {
            return;
        };
        watch(&show, one);
        show.set_speed(3.0);
        assert_eq!(show.speed(), 3.0);
        let began = Instant::now();
        show.play();
        let seen = watch(&show, ended);
        let took = began.elapsed();
        println!("3 seconds in {took:?}, {} pictures", seen.len());
        assert!(took > Duration::from_millis(950), "{took:?} is too fast");
        assert!(seen.is_sorted_by(|one, next| one < next), "{seen:?}");
        assert_eq!(seen.last(), Some(&89));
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

    fn next(show: &Show, mut look: impl FnMut(&Show) -> Option<Picture>) -> Picture {
        let began = Instant::now();
        loop {
            if let Some(picture) = look(show) {
                return picture;
            }
            assert!(began.elapsed() < LIMIT, "{:?}", show.trouble());
            thread::sleep(SOON);
        }
    }

    /// As on a computer that takes long to find a picture.
    #[test]
    fn whoever_drags_sees_something_near_first_and_then_the_right_one() {
        let folder = Folder::new();
        let Some(show) = show(&folder, 6) else {
            return;
        };
        watch(&show, one);
        let be_slow = || show.shared.lock().views[ITSELF].took = pictures::SLOW * 2;
        let (mut rough, mut exact) = (0, 0);
        for index in 0..40 {
            be_slow();
            show.go_to(time_of(index * 4) + Duration::from_millis(2));
            thread::sleep(Duration::from_millis(10));
            if let Some(picture) = show.rough_picture() {
                // It can be from before the last jump, and up to two seconds before its moment.
                let number = number(&picture, SIZE);
                assert!(number <= index * 4 && number + 70 >= index * 4, "{number}");
                assert_eq!(time_of(number).abs_diff(picture.time).as_millis(), 0);
                assert!(
                    show.until_next().is_some(),
                    "the right one is still to come"
                );
                rough += 1;
            }
            exact += u32::from(show.picture().is_some());
        }
        println!("{rough} rough and {exact} exact pictures on the way");
        assert_eq!(number(&next(&show, Show::picture), SIZE), 156);
        assert!(show.rough_picture().is_none() && show.until_next().is_none());
        // A single jump on a slow computer needs nobody to wait for a hint.
        be_slow();
        show.go_to(time_of(100));
        let near = number(&next(&show, Show::rough_picture), SIZE);
        assert!((30..=100).contains(&near), "{near}");
        assert_eq!(number(&next(&show, Show::picture), SIZE), 100);
        // What was cut out is not shown, not even roughly.
        show.cut_out(&[time_of(20)..time_of(99)]);
        next(&show, Show::picture);
        be_slow();
        show.go_to(time_of(25));
        let began = Instant::now();
        while show.until_next().is_some() {
            let rough = show.rough_picture().map(|it| number(&it, SIZE));
            assert!(rough.is_none_or(|it| !(20..99).contains(&it)), "{rough:?}");
            if let Some(picture) = show.picture() {
                assert_eq!(number(&picture, SIZE), 104);
            }
            assert!(began.elapsed() < LIMIT);
        }
    }

    #[test]
    fn a_video_beside_it_shows_the_same_moment() {
        let folder = Folder::new();
        let (one, other) = (folder.file("one.mp4"), folder.file("other.mp4"));
        if write(&one, Pace::Patient, 3).is_none() {
            return;
        }
        write(&other, Pace::Patient, 3).unwrap();
        let show = Show::open_both(&one, &other, false).unwrap();
        show.show_beside(Some((160, 160)));
        show.cut_out(&[time_of(10)..time_of(40)]);
        for (at, index) in [(5, 5), (10, 40), (50, 80)] {
            show.go_to(time_of(at) + Duration::from_millis(2));
            let picture = next(&show, Show::beside);
            assert_eq!((picture.width, number(&picture, SIZE)), (160, index));
            assert!(!show.is_beside_late());
            assert_eq!(number(&next(&show, Show::picture), SIZE), index);
        }
        show.go_to(Duration::ZERO);
        show.play();
        let began = Instant::now();
        let (mut screen, mut beside) = (0, 0);
        while show.plays() || show.until_next().is_some() {
            screen = show.picture().map_or(screen, |it| number(&it, SIZE));
            beside = show.beside().map_or(beside, |it| number(&it, SIZE));
            assert!(began.elapsed() < LIMIT);
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!((screen, beside), (89, 89));
        // Nobody wants it, and nobody waits for it.
        show.show_beside(None);
        show.go_to(Duration::ZERO);
        next(&show, Show::picture);
        assert!(show.beside().is_none() && show.until_next().is_none());
        assert!(!show.is_beside_late());
        show.close();
        fs::remove_file(other).unwrap();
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

    /// The loudspeaker gets the last sound some time before one hears it, and only then the last picture is due. After a pause as well.
    #[test]
    fn the_last_picture_comes_while_the_last_sound_is_on_its_way() {
        const WAY: Duration = Duration::from_millis(200);
        for (ends_at, last) in [(1_000, 950), (500, 450)] {
            let mut view = View::new(Path::new("made-up.mp4"));
            for time in [0, last] {
                let time = Duration::from_millis(time);
                view.screen.add(time, numbered(0, SIZE));
            }
            view.screen.end();
            let mut state = State {
                player: Player::new(Duration::from_secs(1), 0),
                views: vec![view],
                trouble: None,
                asked: Duration::ZERO,
                is_over: false,
            };
            state.player.play();
            let mut now = Duration::ZERO;
            while state.player.time(Duration::from_secs(9)) < Duration::from_millis(ends_at) {
                while let Some(wanted) = state.player.wants() {
                    let (length, tracks) = (BLOCK, Vec::new());
                    state.player.take(wanted, Block { length, tracks });
                }
                state.player.fill(&mut [0.0; BLOCK as usize * 2], now + WAY);
                now += Duration::from_millis(10);
            }
            state.player.pause();
            let mut seen = Vec::new();
            while let Some(wait) = state.until_next(now) {
                let time = state.player.time(now);
                seen.extend(state.views[ITSELF].screen.due(time).map(|_| time));
                assert!(now < Duration::from_secs(3), "it looks for ever");
                now += wait;
            }
            let last = Duration::from_millis(last);
            assert!(seen.last().is_some_and(|it| *it >= last), "{seen:?}");
        }
    }

    /// Everything about a device, without one.
    #[test]
    fn a_loudspeaker_that_is_silent_for_too_long_is_replaced() {
        let mut state = State {
            player: Player::new(Duration::from_secs(9), 0),
            views: Vec::new(),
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
