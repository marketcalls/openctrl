//! Gets the sound and the pictures of a video ready, in the order in which they are heard and seen. Parts that are cut out are never
//! read.

use super::player::{BLOCK, Block};
use super::{Cuts, Picture, Pictures, Reader, Sound, Sounds, Trouble};
use openctrl_core::film::{BLINK, frames, time};
use std::collections::VecDeque;
use std::time::Duration;

/// Where pictures and sound come from: a file, or something made up in a test.
pub(crate) trait Film {
    type Pictures: Iterator<Item = Result<Picture, Trouble>>;
    type Sounds: Iterator<Item = Result<Sound, Trouble>>;
    /// Beginning with the one that is seen at this moment.
    fn pictures_from(&self, time: Duration) -> Result<Self::Pictures, Trouble>;
    fn sound_from(&self, track: usize, time: Duration) -> Result<Self::Sounds, Trouble>;
    /// How many channels each track has, one or two.
    fn channels(&self) -> Vec<u16>;
}

/// The file as one thread reads it.
pub(crate) struct File {
    pub reader: Reader,
    /// The pictures come no larger than this. Nothing for the size that they have.
    pub at_most: Option<(u32, u32)>,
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

/// The sound gets quiet before a cut and loud after it within this time. Otherwise one hears a click at every cut, and where a video
/// begins or ends in the middle of a word.
const FADE: u64 = frames(Duration::from_millis(4));

/// The sound of all tracks from one place on.
pub(crate) struct Feed<F: Film> {
    cuts: Cuts,
    part: usize,
    /// In samples of the file.
    place: u64,
    voices: Vec<Voice<F::Sounds>>,
}

impl<F: Film> Feed<F> {
    pub fn new(film: &F, cuts: Cuts, seen: u64) -> Result<Feed<F>, Trouble> {
        let (part, place) = cuts.find(seen);
        let mut feed = Feed {
            cuts,
            part,
            place,
            voices: Vec::new(),
        };
        feed.open(film)?;
        Ok(feed)
    }

    fn open(&mut self, film: &F) -> Result<(), Trouble> {
        self.voices.clear();
        if self.part < self.cuts.parts().len() {
            for (track, channels) in film.channels().into_iter().enumerate() {
                self.voices.push(Voice {
                    sounds: film.sound_from(track, time(self.place))?.fuse(),
                    channels: usize::from(channels.max(1)),
                    start: 0,
                    piece: Vec::new(),
                });
            }
        }
        Ok(())
    }

    /// The next short piece, without length at the end.
    pub fn next(&mut self, film: &F) -> Result<Block, Trouble> {
        let Some(part) = self.cuts.parts().get(self.part).copied() else {
            return Ok(Block::default());
        };
        let length = BLOCK.min(part.to - self.place);
        let mut tracks = Vec::new();
        for voice in &mut self.voices {
            tracks.push(voice.read(self.place, length)?);
        }
        if part.from > 0 && self.place < part.from + FADE {
            let since = self.place - part.from;
            fade(&mut tracks, |index| since + index);
        }
        if self.place + length + FADE > part.to {
            let left = part.to - self.place;
            fade(&mut tracks, |index| left - index - 1);
        }
        self.place += length;
        if self.place >= part.to {
            self.part += 1;
            if let Some(next) = self.cuts.parts().get(self.part) {
                self.place = next.from;
                self.open(film)?;
            }
        }
        Ok(Block { length, tracks })
    }
}

/// `distance` says how far each sample is from the cut.
fn fade(tracks: &mut [Vec<f32>], distance: impl Fn(u64) -> u64) {
    for track in tracks {
        for (index, sample) in track.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let part = distance(index as u64).min(FADE) as f32 / FADE as f32;
            *sample = sample.map(|it| it * part);
        }
    }
}

/// One track.
struct Voice<I: Iterator> {
    sounds: std::iter::Fuse<I>,
    channels: usize,
    /// Where the piece begins that was read last.
    start: u64,
    piece: Vec<f32>,
}

impl<I: Iterator<Item = Result<Sound, Trouble>>> Voice<I> {
    /// Two channels. Empty if all of it is silent.
    fn read(&mut self, from: u64, length: u64) -> Result<Vec<f32>, Trouble> {
        let mut out = Vec::new();
        loop {
            let end = self.start + (self.piece.len() / self.channels) as u64;
            let (first, last) = (self.start.max(from), end.min(from + length));
            if first < last {
                out.resize(length as usize * 2, 0.0);
                let take = (first - self.start) as usize..(last - self.start) as usize;
                let into = &mut out[(first - from) as usize * 2..(last - from) as usize * 2];
                copy(
                    &self.piece[take.start * self.channels..take.end * self.channels],
                    into,
                );
            }
            if end >= from + length {
                return Ok(out);
            }
            let Some(sound) = self.sounds.next() else {
                return Ok(out); // silent up to the end
            };
            let sound = sound?;
            self.start = frames(sound.time);
            self.piece = sound.samples;
        }
    }
}

fn copy(from: &[f32], into: &mut [f32]) {
    match from.len() == into.len() {
        true => into.copy_from_slice(from),
        // One channel is heard on both sides.
        false => {
            for (into, from) in into.as_chunks_mut::<2>().0.iter_mut().zip(from) {
                *into = [*from; 2];
            }
        }
    }
}

/// The pictures from one place on, each with the time at which one sees it.
pub(crate) struct Reel<F: Film> {
    cuts: Cuts,
    part: usize,
    place: u64,
    pictures: Option<F::Pictures>,
}

impl<F: Film> Reel<F> {
    pub fn new(cuts: Cuts, seen: u64) -> Reel<F> {
        let (part, place) = cuts.find(seen);
        Reel {
            cuts,
            part,
            place,
            pictures: None,
        }
    }

    /// Nothing at the end.
    pub fn next(&mut self, film: &F) -> Result<Option<(Duration, Picture)>, Trouble> {
        while let Some(part) = self.cuts.parts().get(self.part).copied() {
            let pictures = match &mut self.pictures {
                Some(pictures) => pictures,
                empty => empty.insert(film.pictures_from(time(self.place))?),
            };
            let picture = pictures.next().transpose()?;
            let picture = picture.filter(|it| frames(it.time) < part.to);
            let Some(picture) = picture else {
                self.part += 1;
                self.place = self.cuts.parts().get(self.part).map_or(0, |it| it.from);
                self.pictures = None;
                continue;
            };
            // The first one may have begun before the cut.
            let place = time(frames(picture.time).max(self.place));
            return Ok(Some((self.cuts.seen_at(place), picture)));
        }
        Ok(None)
    }
}

/// Whoever wants the picture of this moment gets the one that is seen then, see [`BLINK`].
pub(crate) fn soon(now: Duration) -> Duration {
    now.saturating_add(BLINK.into())
}

/// Pictures that are ready, and the one that is due.
pub(super) struct Screen {
    waiting: VecDeque<(Duration, Picture)>,
    room: usize,
    missed: u64,
    /// Whether the next one is shown even if its time has not come, because something else is on the screen.
    is_new: bool,
    /// One that is only near the next one, for somebody who would have to wait for it.
    rough: Option<Picture>,
    /// When the one on the screen began to be seen. Nothing after a jump.
    shown: Option<Duration>,
    has_ended: bool,
}

/// In no usual video a picture is seen for a shorter time.
const BRIEF: Duration = Duration::from_millis(8);

impl Screen {
    pub fn new(room: usize) -> Screen {
        Screen {
            waiting: VecDeque::new(),
            room,
            missed: 0,
            is_new: true,
            rough: None,
            shown: None,
            has_ended: false,
        }
    }

    /// After a jump.
    pub fn clear(&mut self) {
        self.waiting.clear();
        self.is_new = true;
        self.rough = None;
        self.shown = None;
        self.has_ended = false;
    }

    pub fn has_room(&self) -> bool {
        self.waiting.len() < self.room
    }

    pub fn add(&mut self, seen: Duration, picture: Picture) {
        self.waiting.push_back((seen, picture));
        self.rough = None;
    }

    pub fn add_rough(&mut self, picture: Picture) {
        self.rough = Some(picture);
    }

    /// Only once, and only as long as the right one is not there.
    pub fn rough(&mut self) -> Option<Picture> {
        self.rough.take()
    }

    /// The picture for this moment, if it is another one than before. Those that nobody saw count as missed.
    pub fn due(&mut self, now: Duration) -> Option<Picture> {
        let due = self.waiting.iter().take_while(|it| it.0 <= now).count();
        let due = match due {
            0 if self.is_new => 1,
            due => due,
        };
        let mut pictures = self.waiting.drain(..due.min(self.waiting.len()));
        let (seen, picture) = pictures.next_back()?;
        self.missed += pictures.count() as u64;
        self.shown = Some(seen);
        self.is_new = false;
        Some(picture)
    }

    /// When the next one is due. Nothing if none is ready.
    pub fn next(&self) -> Option<Duration> {
        self.waiting.front().map(|it| it.0)
    }

    /// No more will come, so nobody has to wait for one.
    pub fn end(&mut self) {
        self.has_ended = true;
        if self.waiting.is_empty() {
            self.is_new = false;
        }
    }

    /// So many were given up because all of them would have come too late.
    pub fn skip(&mut self, pictures: u64) {
        self.missed += pictures;
    }

    /// Whether an old picture is still on the screen, because none came after a jump.
    pub fn is_waiting(&self) -> bool {
        self.is_new
    }

    /// Whether another picture may belong to this moment, which is not ready yet. In a pause and at the end, too.
    pub fn is_late(&self, now: Duration) -> bool {
        let is_old = self.shown.is_some_and(|it| now >= it + BRIEF);
        is_old && self.waiting.is_empty() && !self.has_ended
    }

    pub fn missed(&self) -> u64 {
        self.missed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video::RATE;
    use crate::video::player::Player;
    use std::cell::Cell;
    use std::ops::Range;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;
    const SECOND: fn(u64) -> Duration = Duration::from_secs;

    /// Every sample on the left says at which second of the file it is heard. On the right, if there are two channels, all are the
    /// same, so one sees where a cut made the sound quiet.
    struct Made {
        length: Duration,
        channels: Vec<u16>,
        opened: Cell<usize>,
    }

    fn made(seconds: u64, channels: &[u16]) -> Made {
        Made {
            length: SECOND(seconds),
            channels: channels.to_vec(),
            opened: Cell::new(0),
        }
    }

    const PICTURE: fn(u64) -> Duration = |index| SECOND(1) * index as u32 / 30;
    const PACKET: u64 = 1_024;
    const RIGHT: f32 = 0.5;

    /// Of ten seconds, the last three are silent, and nothing comes for them.
    fn is_silent(place: u64) -> bool {
        place / u64::from(RATE) % 10 >= 7
    }

    /// It changes every thousandth of a second.
    fn sample(place: u64) -> f32 {
        (((place / 48 * 48) as f64 / f64::from(RATE) + 1.0) / 5_000.0) as f32
    }

    fn second(sample: f32) -> f64 {
        f64::from(sample) * 5_000.0 - 1.0
    }

    impl Film for Made {
        type Pictures = Box<dyn Iterator<Item = Result<Picture, Trouble>>>;
        type Sounds = Box<dyn Iterator<Item = Result<Sound, Trouble>>>;

        fn pictures_from(&self, from: Duration) -> Result<Self::Pictures, Trouble> {
            self.opened.set(self.opened.get() + 1);
            let first = (from.as_micros() + 20) as u64 * 30 / 1_000_000;
            let length = self.length;
            let pictures = (first..).map(|index| Picture {
                time: PICTURE(index),
                width: 1,
                height: 1,
                pixels: vec![0; 4],
            });
            Ok(Box::new(
                pictures.take_while(move |it| it.time < length).map(Ok),
            ))
        }

        fn sound_from(&self, track: usize, from: Duration) -> Result<Self::Sounds, Trouble> {
            let channels = usize::from(self.channels[track]);
            let packets = frames(from) / PACKET..frames(self.length).div_ceil(PACKET);
            let packets = packets.map(|it| it * PACKET).filter(|it| !is_silent(*it));
            Ok(Box::new(packets.map(move |start| {
                let mut samples = Vec::with_capacity(PACKET as usize * channels);
                let mut place = start;
                while place < start + PACKET {
                    let end = (place + 1).next_multiple_of(48).min(start + PACKET);
                    let same = [sample(place), RIGHT];
                    let count = (end - place) as usize;
                    match channels {
                        1 => samples.resize(samples.len() + count, same[0]),
                        _ => samples.extend_from_slice(same.repeat(count).as_slice()),
                    }
                    place = end;
                }
                Ok(Sound {
                    time: time(start),
                    samples,
                })
            })))
        }

        fn channels(&self) -> Vec<u16> {
            self.channels.clone()
        }
    }

    fn cuts(length: Duration, parts: &[(u64, u64)]) -> Cuts {
        let parts: Vec<_> = parts.iter().map(|it| MILLI(it.0)..MILLI(it.1)).collect();
        Cuts::new(length, &parts)
    }

    fn all_sound(film: &Made, cuts: Cuts, from: u64) -> Vec<Vec<f32>> {
        let mut feed = Feed::new(film, cuts, from).unwrap();
        let mut all = vec![Vec::new(); film.channels.len()];
        loop {
            let block = feed.next(film).unwrap();
            if block.length == 0 {
                return all;
            }
            for (all, mut track) in all.iter_mut().zip(block.tracks) {
                track.resize(block.length as usize * 2, 0.0);
                all.extend(track.as_chunks::<2>().0.iter().map(|it| it[0]));
            }
        }
    }

    #[test]
    fn the_sound_of_all_tracks_is_at_its_place() {
        let film = made(12, &[1, 2]);
        let all = all_sound(&film, cuts(film.length, &[]), 0);
        for track in all {
            assert_eq!(track.len(), 12 * RATE as usize);
            let end = track.len() - FADE as usize;
            for (place, heard) in track[..end].iter().enumerate().step_by(97) {
                let wanted = match is_silent(place as u64 / PACKET * PACKET) {
                    true => 0.0,
                    false => sample(place as u64),
                };
                assert_eq!(*heard, wanted, "at {place}");
            }
        }
    }

    #[test]
    fn a_cut_leaves_out_exactly_its_part_and_makes_no_click() {
        let film = made(7, &[1]);
        let all = all_sound(
            &film,
            cuts(film.length, &[(1_000, 2_500), (4_000, 4_100)]),
            0,
        );
        let rate = RATE as usize;
        assert_eq!(all[0].len(), rate * 54 / 10);
        for (seen, in_file) in [(0.5, 0.5), (1.1, 2.6), (2.4, 3.9), (2.6, 4.2), (5.3, 6.9)] {
            let heard = second(all[0][(seen * rate as f64) as usize]);
            assert!((heard - in_file).abs() < 0.002, "{heard} at {seen}");
        }
        assert!(all[0][rate - 1] < 1e-5 && all[0][rate] < 1e-5);
        // Also where it was trimmed.
        let trimmed = all_sound(&film, cuts(film.length, &[(0, 1_000), (5_000, 7_000)]), 0);
        let (first, last) = (trimmed[0][0], trimmed[0][4 * rate - 1]);
        assert!(first < 1e-5 && last < 1e-5, "{first} {last}");
        // From the middle of the second part on
        let rest = all_sound(&film, cuts(film.length, &[(1_000, 2_500)]), 2 * RATE as u64);
        assert!((second(rest[0][0]) - 3.5).abs() < 0.002);
    }

    #[test]
    fn a_video_without_sound_or_without_anything_is_silent() {
        let film = made(2, &[]);
        let mut feed = Feed::new(&film, cuts(film.length, &[]), 0).unwrap();
        let blocks = std::iter::from_fn(|| feed.next(&film).ok().filter(|it| it.length > 0));
        assert_eq!(blocks.map(|it| it.length).sum::<u64>(), 2 * u64::from(RATE));
        let film = made(2, &[1]);
        let nothing = cuts(film.length, &[(0, 2_000)]);
        assert!(all_sound(&film, nothing.clone(), 0)[0].is_empty());
        assert!(Reel::new(nothing, 0).next(&film).unwrap().is_none());
    }

    #[test]
    fn pictures_follow_each_other_over_a_cut() {
        let film = made(7, &[]);
        let mut reel = Reel::new(cuts(film.length, &[(1_010, 2_510)]), 0);
        let mut all = Vec::new();
        while let Some((seen, picture)) = reel.next(&film).unwrap() {
            all.push((seen, picture.time));
        }
        assert!(all.windows(2).all(|it| it[0].0 < it[1].0));
        // 31 before the cut, the one that is seen at 2.51 s, and the rest
        assert_eq!(all.len(), 31 + 1 + 134);
        assert_eq!(all[31], (MILLI(1_010), PICTURE(75)));
        assert_eq!(all[30].1, PICTURE(30));
        assert_eq!(film.opened.get(), 2);
    }

    fn picture(index: u64) -> Picture {
        Picture {
            time: PICTURE(index),
            width: 1,
            height: 1,
            pixels: vec![0; 4],
        }
    }

    /// Or the window stops asking when the sound is over, and the last picture of the video is never seen.
    #[test]
    fn a_picture_that_is_not_ready_in_time_is_waited_for() {
        let mut screen = Screen::new(4);
        screen.add(PICTURE(0), picture(0));
        assert!(screen.due(PICTURE(0)).is_some());
        assert!(
            !screen.is_late(PICTURE(0) + MILLI(5)),
            "it is the right one"
        );
        assert!(screen.is_late(PICTURE(2)), "nobody knows whether it is");
        screen.add(PICTURE(1), picture(1));
        assert!(!screen.is_late(PICTURE(2)), "it is there and due");
        assert!(screen.due(PICTURE(2)).is_some());
        assert!(screen.is_late(PICTURE(3)));
        screen.end();
        assert!(!screen.is_late(PICTURE(3)), "no more will come");
        screen.clear();
        assert!(!screen.is_late(PICTURE(3)), "that is a jump");
    }

    #[test]
    fn a_picture_comes_once_and_those_that_are_too_late_are_counted() {
        let mut screen = Screen::new(4);
        assert!(screen.due(SECOND(9)).is_none());
        for index in 3..7 {
            assert!(screen.has_room());
            screen.add(PICTURE(index), picture(index));
        }
        assert!(!screen.has_room());
        // Something has to be on the screen at once.
        assert_eq!(screen.due(Duration::ZERO), Some(picture(3)));
        assert_eq!(screen.due(Duration::ZERO), None);
        assert_eq!(screen.next(), Some(PICTURE(4)));
        assert_eq!(screen.due(PICTURE(4)), Some(picture(4)));
        assert_eq!(screen.missed(), 0);
        assert_eq!(screen.due(SECOND(1)), Some(picture(6)));
        assert_eq!((screen.missed(), screen.next()), (1, None));
    }

    /// Everything that a real computer does, without one: a loudspeaker with a clock of its own, sound that takes a while until it
    /// is heard, and a disk that sometimes has no time.
    struct World<'a> {
        film: &'a Made,
        player: Player,
        screen: Screen,
        feed: Feed<Made>,
        reel: Reel<Made>,
        /// What the loudspeaker got last, and when that is heard.
        out: std::collections::VecDeque<(Duration, Vec<f32>)>,
        shown: Duration,
        worst: f64,
        compared: u64,
    }

    /// The loudspeaker asks for so much at once, runs so many parts in a million too fast, and is late by so much.
    const ASKS: u64 = 1_024;
    const TOO_FAST: f64 = 200e-6;
    const DELAY: Duration = Duration::from_millis(120);

    impl World<'_> {
        fn new<'a>(film: &'a Made, cuts: &[Range<Duration>]) -> World<'a> {
            let mut player = Player::new(film.length, film.channels.len());
            player.cut_out(cuts, Duration::ZERO);
            player.play();
            let cuts = player.cuts().clone();
            World {
                film,
                screen: Screen::new(4),
                feed: Feed::new(film, cuts.clone(), 0).unwrap(),
                reel: Reel::new(cuts, 0),
                player,
                out: std::collections::VecDeque::new(),
                shown: Duration::ZERO,
                worst: 0.0,
                compared: 0,
            }
        }

        fn read_ahead(&mut self, has_sound: bool) {
            while has_sound && let Some(wanted) = self.player.wants() {
                let block = self.feed.next(self.film).unwrap();
                self.player.take(wanted, block);
            }
            while self.screen.has_room()
                && let Some((seen, picture)) = self.reel.next(self.film).unwrap()
            {
                self.screen.add(seen, picture);
            }
        }

        fn ask(&mut self, now: Duration) {
            let mut out = vec![0.0; 2 * ASKS as usize];
            self.player.fill(&mut out, now + DELAY);
            self.out.push_back((now + DELAY, out));
            if self.out.len() > 9 {
                self.out.pop_front();
            }
        }

        /// What a person hears and sees now.
        fn look(&mut self, now: Duration) {
            if let Some(picture) = self.screen.due(self.player.time(now)) {
                self.shown = picture.time;
            }
            let rate = f64::from(RATE) * (1.0 + TOO_FAST);
            let heard = self
                .out
                .iter()
                .rev()
                .find(|it| it.0 <= now)
                .and_then(|(at, out)| {
                    let place = (now - *at).as_secs_f64() * rate;
                    out.as_chunks::<2>().0.get(place as usize)
                });
            let Some([left, right]) = heard else {
                return;
            };
            // Silence says nothing, and neither does the moment of a cut.
            if *left > 0.0 && (self.film.channels == [1] || *right == RIGHT) {
                let apart = (second(*left) - self.shown.as_secs_f64()).abs();
                self.worst = self.worst.max(apart);
                self.compared += 1;
            }
        }
    }

    fn worst_of(film: &Made, cuts: &[Range<Duration>]) -> (f64, Duration) {
        let mut world = World::new(film, cuts);
        let each = ASKS as f64 / (f64::from(RATE) * (1.0 + TOO_FAST));
        let mut asked = 0_u64;
        while world.player.plays() {
            let now = Duration::from_secs_f64(asked as f64 * each);
            // Every 100 seconds no sound is ready for a while, so the loudspeaker runs empty.
            world.read_ahead(now.as_millis() % 100_000 > 700);
            world.ask(now);
            // A system never calls exactly in time.
            world.look(now + MILLI(1 + asked % 7));
            world.look(now + MILLI(12 + asked % 5));
            asked += 1;
        }
        assert!(world.compared > asked, "{} of {asked}", world.compared);
        // Around a cut two pictures can follow each other so quickly that nobody could see both.
        assert!(world.screen.missed() <= cuts.len() as u64);
        (world.worst, Duration::from_secs_f64(asked as f64 * each))
    }

    #[test]
    fn after_an_hour_sound_and_picture_are_still_together() {
        let film = made(3_650, &[1]);
        let (worst, took) = worst_of(&film, &[]);
        println!("{:.1} ms apart at most in {took:?}", worst * 1_000.0);
        assert!(worst < 0.04, "{worst} s apart");
        assert!(took > SECOND(3_600));
    }

    #[test]
    fn many_cuts_do_not_part_sound_and_picture() {
        let film = made(600, &[2]);
        let cuts: Vec<_> = (0..290)
            .map(|index| MILLI(index * 2_000 + 777)..MILLI(index * 2_000 + 1_000 + index))
            .collect();
        let (worst, took) = worst_of(&film, &cuts);
        println!("{:.1} ms apart at most in {took:?}", worst * 1_000.0);
        assert!(worst < 0.04, "{worst} s apart");
    }
}
