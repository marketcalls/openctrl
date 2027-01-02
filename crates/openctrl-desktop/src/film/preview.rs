//! Plays a recording as it will be when it is saved: with the cuts, the loudness of both sounds, and everything that lies over the
//! picture.

use super::Trouble;
use super::finished::{finish, has_camera, overlay};
use crate::video::{Picture, Show, soon};
use openctrl_core::film::{Changes, Millis, Part, Recorded, Recording, Speed, Track};
use openctrl_picture::film::Overlay;
use std::ops::Range;
use std::time::Duration;

/// For the window in which the person cuts. All times are those of the recording, also where something is cut out. Everything but
/// [`open`](Preview::open) returns at once, so the UI thread may use it.
///
/// The window asks for [`picture`](Preview::picture), draws it if there is a new one, and asks again after
/// [`until_next`](Preview::until_next), and after every change and every order.
pub struct Preview {
    show: Show,
    recorded: Recorded,
    changes: Changes,
    overlay: Overlay,
    /// What is left out of what one sees now. Not always that of the changes, see [`listen`](Preview::listen).
    left_out: Vec<Range<Duration>>,
    /// The newest picture of the screen, without anything over it. Needed again when the pointer moves over a screen that stands still.
    screen: Option<Picture>,
    /// That one is only near the moment that the person wants to see.
    is_rough: bool,
    /// It stands at the end of the picture that the person went back to, and has to go to its beginning as soon as that is known.
    goes_back: bool,
    camera: Option<Picture>,
    /// The size that the pictures have to fit into. Nothing for the whole size.
    window: Option<(u32, u32)>,
    /// For which time the window has a picture, up to which one it is right, and nothing if it has to be drawn in any case.
    drawn: Option<(Millis, Option<Millis>)>,
    /// Where it stops by itself, and what is cut out again then.
    listens: Option<Part>,
}

/// What is further away than this is not the next picture.
const LONG: Duration = Duration::from_millis(50);
/// Enough to be surely before something: what begins within a [`BLINK`](openctrl_core::film::BLINK) is seen already.
const HAIR: Duration = Duration::from_millis(5);

impl Preview {
    /// Stands at the beginning. Reads the files, so not on the UI thread.
    pub fn open(recording: &Recording, changes: &Changes) -> Result<Preview, Trouble> {
        Preview::with(recording, changes, true)
    }

    /// The same without any sound, also if the computer has a loudspeaker.
    pub fn open_silently(recording: &Recording, changes: &Changes) -> Result<Preview, Trouble> {
        Preview::with(recording, changes, false)
    }

    fn with(
        recording: &Recording,
        changes: &Changes,
        has_speaker: bool,
    ) -> Result<Preview, Trouble> {
        let recorded = recording.recorded.clone();
        let screen = recording.screen();
        let show = match (recorded.tracks.camera, has_speaker) {
            (true, _) => Show::open_both(&screen, &recording.camera(), has_speaker),
            (false, true) => Show::open(&screen),
            (false, false) => Show::open_silently(&screen),
        };
        let mut preview = Preview {
            show: show?,
            overlay: overlay(recording),
            recorded,
            changes: changes.clone(),
            left_out: Vec::new(),
            screen: None,
            is_rough: false,
            goes_back: false,
            camera: None,
            window: None,
            drawn: None,
            listens: None,
        };
        preview.use_changes();
        Ok(preview)
    }

    /// After every order that changed the video. It goes on playing if it plays.
    pub fn change(&mut self, changes: &Changes) {
        self.changes = changes.clone();
        self.listens = None;
        self.use_changes();
    }

    fn use_changes(&mut self) {
        self.cut_out(self.changes.left_out(&self.recorded));
        for track in [Track::Voice, Track::Computer] {
            if let Some(number) = self.recorded.tracks.number(track) {
                let loudness = self.changes.loudness(track).factor();
                self.show.set_loudness(number, loudness);
            }
        }
        self.show_camera();
        self.drawn = None;
    }

    /// Only if something else is cut out now. It is a jump for the files, and nobody wants to hear one because a sound gets louder.
    fn cut_out(&mut self, parts: Vec<Range<Duration>>) {
        if self.left_out == parts {
            return;
        }
        let before = self.time();
        self.show.cut_out(&parts);
        self.left_out = parts;
        if self.time() != before {
            // What one saw is cut out now.
            (self.screen, self.drawn) = (None, None);
        }
    }

    /// Nobody reads its pictures if they are not in the video.
    fn show_camera(&mut self) {
        let about = self.show.about();
        let (width, height) = self.window.unwrap_or((about.width, about.height));
        let is_on = has_camera(&self.recorded, &self.changes);
        self.show
            .show_beside(is_on.then(|| Overlay::camera_at_most(width, height)));
        if !is_on {
            self.camera = None;
        }
    }

    /// From the beginning again, if it was at the end.
    pub fn play(&mut self) {
        self.stop_listening();
        self.show.play();
    }

    pub fn pause(&mut self) {
        self.show.pause();
    }

    /// It stops by itself at the end, and at the end of a part that the person listens to.
    pub fn plays(&self) -> bool {
        self.show.plays()
    }

    /// In something that is cut out, it is the place where the cut is.
    pub fn go_to(&mut self, time: Millis) {
        self.stop_listening();
        self.seek(time.into());
    }

    /// `time` is one of the recording.
    fn seek(&mut self, time: Duration) {
        self.jump(self.show.cuts().seen_at(time));
    }

    fn jump(&mut self, seen: Duration) {
        self.show.go_to(seen);
        // The picture from before the jump may show something that is hidden there and not here.
        (self.screen, self.drawn) = (None, None);
        self.goes_back = false;
    }

    /// Stands still at the next picture of what is left.
    pub fn step_on(&mut self) {
        self.pause();
        let now = self.show.time();
        let next = self.show.next_picture().filter(|it| *it < now + LONG);
        let last = self.show.length().saturating_sub(HAIR);
        self.jump(next.unwrap_or(now + self.step()).min(last).max(now));
    }

    /// How far it is to the next picture, as long as nobody knows that, or if the screen stands still. The pointer and the camera go
    /// on there. A little too much, because too little would be the same picture.
    fn step(&self) -> Duration {
        let many = self.show.about().rate > 45.0;
        Duration::from_millis(if many { 17 } else { 34 })
    }

    /// Stands still at the picture before this one.
    pub fn step_back(&mut self) {
        self.pause();
        let now = self.show.time();
        let cuts = self.show.cuts();
        let began = self.screen.as_ref().map(|it| cuts.seen_at(it.time));
        let began = began.filter(|it| *it <= now && now < *it + LONG);
        let before = began.map_or(now.saturating_sub(self.step()), |it| {
            it.saturating_sub(HAIR)
        });
        self.jump(before);
        self.goes_back = began.is_some();
    }

    /// From the end of this picture to its beginning. Otherwise "hide it from here on" would leave out the picture that the person sees.
    /// Not if it stood for long: then they went back only a little, and stay there.
    fn stand_at(&mut self, picture: &Picture) {
        let now = self.show.time();
        let began = self.show.cuts().seen_at(picture.time);
        if std::mem::take(&mut self.goes_back) && began < now && now < began + LONG {
            self.show.stand_at(began);
        }
    }

    /// Plays only this part, also what is cut out of it, and stops then.
    pub fn listen(&mut self, part: Part) {
        let everything: Duration = self.recorded.length.into();
        let (from, to) = (part.from.into(), part.to.into());
        self.cut_out(vec![Duration::ZERO..from, to..everything]);
        self.listens = Some(part);
        self.seek(from);
        self.show.play();
    }

    fn stop_listening(&mut self) {
        if self.listens.take().is_some() {
            let time = self.time();
            self.cut_out(self.changes.left_out(&self.recorded));
            self.seek(time.into());
        }
    }

    /// 1 is as usual. A voice stays as high as it is. The saved video has its usual speed in any case.
    pub fn set_speed(&mut self, speed: f32) -> Result<(), Trouble> {
        self.show.set_speed(speed);
        match self.show.speed() == speed {
            true => Ok(()),
            false => Err(Trouble::Failed(Speed::BEYOND.into())),
        }
    }

    /// Which moment of the recording one hears and sees.
    pub fn time(&self) -> Millis {
        self.show.cuts().in_file(self.show.time()).into()
    }

    /// The same moment in the finished video, and how long that is. This is what stands under the picture.
    pub fn finished(&self) -> (Millis, Millis) {
        (self.show.time().into(), self.show.length().into())
    }

    /// The pictures come no larger than this from now on. A small window needs much less work then.
    pub fn fit_into(&mut self, width: u32, height: u32) {
        self.window = Some((width, height));
        self.show.fit_into(width, height);
        self.show_camera();
    }

    /// The finished picture of this moment, if it is another one than before. After a jump on a slow computer there is first one that
    /// is only near, see [`is_rough`](Preview::is_rough).
    pub fn picture(&mut self) -> Option<Picture> {
        let picture = self.show.picture();
        if let Some(picture) = &picture {
            self.stand_at(picture);
        }
        if let Some(picture) = self.show.beside() {
            (self.camera, self.drawn) = (Some(picture), None);
        }
        if let Some(picture) = picture {
            (self.screen, self.is_rough, self.drawn) = (Some(picture), false, None);
        } else if let Some(picture) = self.show.rough_picture() {
            (self.screen, self.is_rough, self.drawn) = (Some(picture), true, None);
        }
        if self.is_rough {
            return self.near();
        }
        if self.show.is_beside_late() {
            return None; // both belong together
        }
        let at = self.time();
        if let Some((from, next)) = self.drawn
            && from <= at
            && (next.is_none_or(|next| at < next) || self.is_over_soon())
        {
            return None;
        }
        let mut picture = self.screen.clone()?;
        let camera = self.camera.as_ref();
        finish(&mut self.overlay, &self.changes, at, &mut picture, camera);
        self.drawn = Some((at, self.overlay.next_change(&self.changes, at)));
        Some(picture)
    }

    /// Whether the next picture of the screen comes at once. Then nothing is drawn on this one any more, because what was hidden on it
    /// could be seen for a moment.
    fn is_over_soon(&self) -> bool {
        let next = self.show.next_picture();
        next.is_some_and(|next| next <= soon(self.show.time()))
    }

    /// Everything on it is as it was at its own moment, because something may be hidden there and not at the wanted one.
    fn near(&mut self) -> Option<Picture> {
        if self.drawn.is_some() {
            return None;
        }
        let mut picture = self.screen.clone()?;
        let at = picture.time.into();
        self.drawn = Some((at, None));
        // That of the camera has a moment of its own, and is left out if something was hidden only then.
        let changes = &self.changes;
        let camera = self.camera.as_ref().filter(|camera| {
            let mut then = changes.hidden_at(camera.time.into());
            then.all(|area| changes.hidden_at(at).any(|it| it == area))
        });
        finish(&mut self.overlay, changes, at, &mut picture, camera);
        Some(picture)
    }

    /// Whether the last picture is only near the moment that the person wants to see. The right one follows by itself.
    pub fn is_rough(&self) -> bool {
        self.is_rough
    }

    /// When to ask again. Nothing if the picture stays until somebody does something.
    pub fn until_next(&self) -> Option<Duration> {
        let screen = self.show.until_next();
        let next = self.drawn.and_then(|it| it.1).filter(|_| self.plays());
        let soon = Duration::from_millis(1);
        let left = |next: Millis| Duration::from_millis(next.0.saturating_sub(self.time().0));
        let overlay = next.map(|it| left(it).div_f32(self.show.speed()));
        screen
            .into_iter()
            .chain(overlay.map(|it| it.max(soon)))
            .min()
    }

    /// Why it does not go on.
    pub fn trouble(&self) -> Option<Trouble> {
        self.show.trouble().map(Trouble::from)
    }

    /// Waits until the files are free, because Windows neither moves nor deletes one that is still open. Otherwise it is enough to
    /// drop it.
    pub fn close(self) {
        self.show.close();
    }
}

#[cfg(test)]
mod tests {
    use super::super::sample::{CAMERA, RATE, SIZE, Sample};
    use super::super::{Job, Saving, open};
    use super::*;
    use crate::keep::Where;
    use crate::video::Reader;
    use crate::video::tests::{Folder, number, numbered, time_of};
    use openctrl_core::editor::{Area, Corner};
    use openctrl_core::film::{CameraSize, Format, Size, Tracks};
    use std::time::Instant;
    use std::{fs, thread};

    const LIMIT: Duration = Duration::from_secs(120);

    fn wait_for<T>(mut look: impl FnMut() -> Option<T>) -> T {
        let since = Instant::now();
        loop {
            if let Some(found) = look() {
                return found;
            }
            assert!(since.elapsed() < LIMIT);
            thread::sleep(Duration::from_millis(3));
        }
    }

    /// The right one, and its number.
    fn shown(preview: &mut Preview) -> u32 {
        let picture = wait_for(|| {
            assert_eq!(preview.trouble(), None);
            preview.picture().filter(|_| !preview.is_rough())
        });
        number(&picture, SIZE)
    }

    fn cut(recording: &Recording, parts: &[(u64, u64)]) -> Changes {
        let mut changes = Changes::first(&recording.recorded);
        for (from, to) in parts {
            changes.cut_out(Part::between(Millis(*from), Millis(*to)));
        }
        changes
    }

    #[test]
    fn steps_go_from_picture_to_picture_over_every_cut() {
        let folder = Folder::new();
        let Some(recording) = Sample::default().record(&folder) else {
            return;
        };
        let changes = cut(&recording, &[(1_000, 2_500)]);
        let mut preview = Preview::open_silently(&recording, &changes).unwrap();
        assert_eq!(shown(&mut preview), 0);
        preview.step_back();
        assert_eq!(shown(&mut preview), 0, "nothing is before the first one");
        preview.go_to(Millis(905));
        let mut seen = vec![shown(&mut preview)];
        let mut steps = |forward: bool, count: u32, preview: &mut Preview| {
            for _ in 0..count {
                match forward {
                    true => preview.step_on(),
                    false => preview.step_back(),
                }
                seen.push(shown(preview));
            }
            std::mem::take(&mut seen)
        };
        assert_eq!(steps(true, 5, &mut preview), [27, 28, 29, 75, 76, 77]);
        assert_eq!(steps(false, 6, &mut preview), [76, 75, 29, 28, 27, 26]);
        assert_eq!(steps(true, 2, &mut preview), [27, 28]);
        preview.go_to(Millis(9_000));
        shown(&mut preview);
        assert_eq!(steps(true, 2, &mut preview), [179, 179]);
        assert!(!preview.plays());
    }

    /// A screen that stands still has few pictures, and the pointer moves on it.
    #[test]
    fn steps_are_short_even_if_nothing_moves() {
        let folder = Folder::new();
        let sample = Sample {
            each: 90,
            ..Sample::default()
        };
        let Some(recording) = sample.record(&folder) else {
            return;
        };
        let changes = cut(&recording, &[]);
        let mut preview = Preview::open_silently(&recording, &changes).unwrap();
        shown(&mut preview);
        preview.go_to(Millis(1_500));
        shown(&mut preview);
        for (forward, at) in [(true, 1_534), (true, 1_568), (false, 1_534), (false, 1_500)] {
            match forward {
                true => preview.step_on(),
                false => preview.step_back(),
            }
            assert_eq!(shown(&mut preview), 0);
            assert!(preview.time().0.abs_diff(at) <= 1, "{:?}", preview.time());
        }
    }

    #[test]
    fn another_speed_stays_at_the_same_place() {
        let folder = Folder::new();
        let Some(recording) = Sample::default().record(&folder) else {
            return;
        };
        let changes = cut(&recording, &[]);
        let mut preview = Preview::open_silently(&recording, &changes).unwrap();
        preview.go_to(Millis(2_010));
        preview.set_speed(0.5).unwrap();
        assert_eq!(shown(&mut preview), 60);
        for speed in [*Speed::PLAYED.start(), *Speed::PLAYED.end()] {
            preview.set_speed(speed).unwrap();
        }
        for speed in [0.0, 0.249, 4.01, 50.0, f32::NAN] {
            assert!(preview.set_speed(speed).is_err(), "{speed}");
        }
        preview.set_speed(0.5).unwrap();
        assert_eq!(preview.time(), Millis(2_010));
        preview.play();
        preview.set_speed(2.0).unwrap();
        assert!(preview.plays());
        wait_for(|| (preview.time() > Millis(3_000)).then_some(()));
    }

    #[test]
    fn only_a_cut_makes_the_files_jump() {
        let folder = Folder::new();
        let Some(recording) = Sample::default().record(&folder) else {
            return;
        };
        let mut changes = cut(&recording, &[]);
        let mut preview = Preview::open_silently(&recording, &changes).unwrap();
        preview.go_to(Millis(2_010));
        assert_eq!(shown(&mut preview), 60);
        changes.voice.percent = 30;
        changes.computer.is_on = false;
        preview.change(&changes);
        assert_eq!(
            preview.until_next(),
            None,
            "nobody has to wait for anything"
        );
        let track = |it| recording.recorded.tracks.number(it).unwrap();
        let loud = [Track::Voice, Track::Computer].map(|it| preview.show.loudness(track(it)));
        assert!((loud[0] - 0.3).abs() < 1e-3 && loud[1] == 0.0, "{loud:?}");
        changes.cut_out(Part::between(Millis(2_000), Millis(3_000)));
        preview.change(&changes);
        assert_eq!(shown(&mut preview), 90, "what one saw is gone");
        assert_eq!(preview.time(), Millis(3_000));
    }

    #[test]
    fn the_camera_belongs_to_its_picture() {
        let folder = Folder::new();
        let sample = Sample {
            tracks: Tracks {
                camera: true,
                ..Tracks::default()
            },
            ..Sample::default()
        };
        let Some(recording) = sample.record(&folder) else {
            return;
        };
        let mut changes = cut(&recording, &[(0, 500)]);
        let mut preview = Preview::open_silently(&recording, &changes).unwrap();
        for at in [1_400, 4_020, 2_500] {
            preview.go_to(Millis(at));
            shown(&mut preview);
            let camera = preview.camera.as_ref().unwrap();
            let right = super::super::sample::camera_color(at as u32 / 1_000);
            let pairs = camera.pixels.iter().zip(right);
            assert!(pairs.clone().all(|it| it.0.abs_diff(it.1) < 40), "{at}");
        }
        changes.camera.is_on = false;
        preview.change(&changes);
        preview.go_to(Millis(3_000));
        assert_eq!(shown(&mut preview), 90);
        assert!(preview.camera.is_none() && preview.until_next().is_none());
    }

    /// After a jump on a slow computer one of the two pictures is there before the other one.
    #[test]
    fn what_was_hidden_is_not_seen_in_a_picture_that_is_only_near() {
        let folder = Folder::new();
        let sample = Sample {
            tracks: Tracks {
                camera: true,
                ..Tracks::default()
            },
            ..Sample::default()
        };
        let Some(recording) = sample.record(&folder) else {
            return;
        };
        let mut changes = cut(&recording, &[]);
        (changes.camera.size, changes.camera.corner) = (CameraSize::Big, Corner::BottomRight);
        // All of the camera, for a second
        changes.hide(
            Area {
                x: 160.0,
                y: 120.0,
                width: 160.0,
                height: 120.0,
            },
            Part::between(Millis(1_000), Millis(2_000)),
        );
        let mut preview = Preview::open_silently(&recording, &changes).unwrap();
        let mut near = |camera: u64, screen: u32| {
            let size = CAMERA;
            let red = [0, 0, 255, 255].repeat((size.0 * size.1) as usize);
            preview.camera = Some(Picture {
                time: Duration::from_millis(camera),
                width: size.0,
                height: size.1,
                pixels: red,
            });
            (preview.screen, preview.drawn) = (Some(numbered(screen * RATE, SIZE)), None);
            let picture = preview.near().unwrap();
            let middle = (185 * SIZE.0 as usize + 257) * 4;
            picture.pixels[middle..middle + 3].to_vec()
        };
        assert_eq!(near(3_400, 3), [0, 0, 255]);
        assert_eq!(near(1_500, 1), [0, 0, 0]);
        assert_eq!(near(500, 1), [0, 0, 0]);
        assert_eq!(
            near(1_500, 3),
            [128; 3],
            "it was hidden when the camera saw it"
        );
    }

    /// The file ends somewhere in the middle, as after a pulled plug, and the camera left nothing that anybody can read.
    #[test]
    fn what_a_crash_left_can_be_watched_and_saved() {
        let folder = Folder::new();
        let sample = Sample {
            seconds: 8,
            size: (640, 480),
            tracks: Tracks {
                camera: true,
                ..Sample::default().tracks
            },
            crashes_after: Some(6),
            ..Sample::default()
        };
        let Some(recording) = sample.record(&folder) else {
            return;
        };
        fs::write(recording.camera(), "nothing").unwrap();
        let recording = open(recording.folder()).unwrap();
        let length = recording.recorded.length;
        println!("{length} s of 8 are left");
        assert!(length >= Millis(1_000) && length < Millis(8_000));
        assert!(!recording.recorded.tracks.camera);

        let changes = cut(&recording, &[(500, 800)]);
        let mut preview = Preview::open_silently(&recording, &changes).unwrap();
        preview.play();
        wait_for(|| {
            assert_eq!(preview.trouble(), None);
            preview.picture();
            (!preview.plays() && preview.until_next().is_none()).then_some(())
        });
        assert!(preview.time().0.abs_diff(length.0) < 50);
        preview.close();
        let job = Job {
            recording,
            changes,
            format: Format::Mp4,
            size: Size::Usual,
            name: "After a crash".into(),
            place: Where::Path(folder.file("")),
            replaces: false,
        };
        let saving = Saving::start(job).unwrap();
        let saved = wait_for(|| saving.result()).unwrap();
        let about = Reader::open(&saved.file).unwrap().about().clone();
        let right = Duration::from(length) - Duration::from_millis(300);
        assert!(about.length.abs_diff(right) < time_of(2), "{about:?}");
    }
}
