//! The pictures of the finished video: without what is cut out, and with everything that lies over them. Files are made of these, and
//! the window for cutting shows the same.

use super::Trouble;
use crate::video::{self, Cuts, File, Picture, Reader, Reel, soon};
use openctrl_core::film::{BLINK, Changes, Millis, Recorded, Recording, Trail, frames, time};
use openctrl_picture::film::{Canvas, Overlay, Still};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// How close the pictures follow each other.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pace {
    /// Two pictures of the screen are at least so far apart. Nothing if none may be missing.
    pub screen: Duration,
    /// The same if the screen stands still, and only the pointer or the camera moves.
    pub over_it: Duration,
    /// After so long the same picture comes again.
    pub again: Duration,
}

/// All of them, one after the other. Only some are in the memory at a time. It reads and draws, so not on the UI thread.
pub(super) struct Finished {
    screen: Seen,
    camera: Option<Seen>,
    overlay: Overlay,
    changes: Changes,
    cuts: Cuts,
    pace: Pace,
    /// When the next one is seen. Nothing after the last one.
    due: Option<Duration>,
}

impl Finished {
    /// `at_most` makes them smaller. Their times are those of the finished video.
    pub fn open(
        recording: &Recording,
        changes: &Changes,
        at_most: Option<(u32, u32)>,
        pace: Pace,
    ) -> Result<Finished, Trouble> {
        Finished::open_at(recording, changes, at_most, pace, Duration::ZERO)
    }

    /// The same from a later moment of the finished video on.
    pub fn open_at(
        recording: &Recording,
        changes: &Changes,
        at_most: Option<(u32, u32)>,
        pace: Pace,
        from: Duration,
    ) -> Result<Finished, Trouble> {
        let recorded = &recording.recorded;
        let cuts = changes.cuts(recorded);
        let from = time(frames(from)); // as exact as the cuts are, or the first picture would seem to come later
        let screen = Seen::open(&recording.screen(), &cuts, at_most, from)?;
        let (width, height) = screen.size();
        let camera = match has_camera(recorded, changes) {
            true => Some(Overlay::camera_at_most(width, height)),
            false => None,
        };
        let camera = camera.map(|size| Seen::open(&recording.camera(), &cuts, Some(size), from));
        Ok(Finished {
            screen,
            camera: camera.transpose()?,
            overlay: overlay(recording),
            changes: changes.clone(),
            pace,
            due: Some(from).filter(|it| *it < cuts.length()),
            cuts,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        self.screen.size()
    }

    fn picture(&mut self, seen: Duration) -> Result<Picture, Trouble> {
        self.screen.go_to(seen)?;
        if let Some(camera) = &mut self.camera {
            camera.go_to(seen)?;
        }
        let picture = self.screen.picture().cloned();
        let mut picture = picture.ok_or(video::Trouble::Unreadable)?;
        picture.time = seen;
        let at = self.cuts.in_file(seen).into();
        let camera = self.camera.as_ref().and_then(Seen::picture);
        finish(&mut self.overlay, &self.changes, at, &mut picture, camera);
        self.due = self.after(seen, at);
        Ok(picture)
    }

    /// When something changes the next time. `at` is the same moment in the recording.
    fn after(&self, seen: Duration, at: Millis) -> Option<Duration> {
        let Pace {
            screen,
            over_it,
            again,
        } = self.pace;
        let later = |time: Option<Millis>| time.map(|it| self.cuts.seen_at(it.into()));
        let camera = self.camera.as_ref().and_then(Seen::next);
        let moves = later(self.overlay.next_change(&self.changes, at));
        // What is hidden is so exactly from its moment on, however close the pictures are.
        let hides = later(next_border(&self.changes, at));
        let all = [
            (self.screen.next(), screen),
            (hides, screen),
            (camera, over_it),
            (moves, over_it),
            (Some(seen + again), again),
        ];
        let all = all.iter();
        let next = all.filter_map(|(time, apart)| Some((*time)?.max(seen + *apart)));
        // Times of the recording are rounded, and it has to go on in any case.
        let next = next.min()?.max(seen + Duration::from_millis(1));
        (soon(next) < self.cuts.length()).then_some(next)
    }
}

impl Iterator for Finished {
    type Item = Result<Picture, Trouble>;

    /// Ends after the last picture, or after an error.
    fn next(&mut self) -> Option<Self::Item> {
        let due = self.due.take()?;
        Some(self.picture(due))
    }
}

/// The pictures of one file, and which one is seen now.
struct Seen {
    file: File,
    reel: Reel<File>,
    now: Option<Picture>,
    next: Option<(Duration, Picture)>,
}

impl Seen {
    fn open(
        file: &Path,
        cuts: &Cuts,
        at_most: Option<(u32, u32)>,
        from: Duration,
    ) -> Result<Seen, Trouble> {
        let reader = Reader::open(file)?;
        let file = File { reader, at_most };
        let mut reel = Reel::new(cuts.clone(), frames(from));
        let next = reel.next(&file)?;
        Ok(Seen {
            file,
            reel,
            now: None,
            next,
        })
    }

    fn size(&self) -> (u32, u32) {
        let about = self.file.reader.about();
        let all = (about.width, about.height);
        let at_most = self.file.at_most;
        at_most.map_or(all, |(width, height)| about.fitting(width, height))
    }

    fn next(&self) -> Option<Duration> {
        self.next.as_ref().map(|it| it.0)
    }

    /// The first one is seen from the beginning, also if it came a little later.
    fn picture(&self) -> Option<&Picture> {
        let next = || self.next.as_ref().map(|it| &it.1);
        self.now.as_ref().or_else(next)
    }

    /// Only forward.
    fn go_to(&mut self, seen: Duration) -> Result<(), Trouble> {
        let seen = soon(seen);
        while let Some((_, picture)) = self.next.take_if(|it| it.0 <= seen) {
            self.now = Some(picture);
            self.next = self.reel.next(&self.file)?;
        }
        Ok(())
    }
}

/// What one sees at this moment of the recording, in full size. It reads the files, so not on the UI thread. An error if a newer openctrl
/// may have hidden something in a way that nobody here knows.
pub fn picture_at(
    recording: &Recording,
    changes: &Changes,
    at: Millis,
) -> Result<Picture, Trouble> {
    changes.understood(&recording.recorded)?;
    let seen = soon(at.into());
    let mut picture = Reader::open(&recording.screen())?.picture_at(seen)?;
    let camera = match has_camera(&recording.recorded, changes) {
        true => Some(Reader::open(&recording.camera())?.picture_at(seen)?),
        false => None,
    };
    let mut overlay = overlay(recording);
    finish(&mut overlay, changes, at, &mut picture, camera.as_ref());
    Ok(picture)
}

/// Whether a picture of the camera is to be drawn in.
pub(super) fn has_camera(recorded: &Recorded, changes: &Changes) -> bool {
    recorded.tracks.camera && changes.camera.is_on
}

pub(super) fn overlay(recording: &Recording) -> Overlay {
    let trail = Arc::new(Trail::read(&recording.pointer()));
    Overlay::new(&recording.recorded, trail)
}

/// Draws everything over a picture that lies over it at this moment of the recording.
pub(super) fn finish(
    overlay: &mut Overlay,
    changes: &Changes,
    at: Millis,
    picture: &mut Picture,
    camera: Option<&Picture>,
) {
    let camera = camera.and_then(|it| Still::new(it.width, it.height, &it.pixels));
    let (width, height) = (picture.width, picture.height);
    if let Some(mut canvas) = Canvas::new(width, height, &mut picture.pixels) {
        overlay.finish(changes, at, &mut canvas, camera);
        // What is hidden from the next moment on is in this picture already, and nobody would notice it.
        let soon = Millis(at.0.saturating_add(BLINK.0));
        overlay.cover(changes, soon, &mut canvas);
    }
}

fn next_border(changes: &Changes, after: Millis) -> Option<Millis> {
    let borders = changes.borders_of_hidden();
    borders.filter(|it| *it > after).min()
}

#[cfg(test)]
mod tests {
    use super::super::sample::{CAMERA, SIZE, Sample, camera_color};
    use super::*;
    use crate::video::tests::{Folder, number, time_of};
    use openctrl_core::film::{Part, Tracks};

    const EVERYTHING: Pace = Pace {
        screen: Duration::ZERO,
        over_it: Duration::from_nanos(33_333_333),
        again: Duration::from_secs(1),
    };

    /// The screen stands still for long, and the camera goes on beside it.
    #[test]
    fn the_camera_shows_the_same_moment_as_the_screen() {
        let folder = Folder::new();
        let sample = Sample {
            each: 45,
            tracks: Tracks {
                camera: true,
                ..Tracks::default()
            },
            ..Sample::default()
        };
        let Some(recording) = sample.record(&folder) else {
            return;
        };
        let mut changes = Changes::first(&recording.recorded);
        changes.cut_out(Part::between(Millis(1_500), Millis(4_100)));
        let open = |changes: &Changes| {
            Finished::open(&recording, changes, Some((160, 500)), EVERYTHING).unwrap()
        };
        let mut all = open(&changes);
        assert_eq!(all.size(), (160, 120));
        let cuts = changes.cuts(&recording.recorded);
        let (mut count, mut last) = (0, None);
        while let Some(picture) = all.next().map(Result::unwrap) {
            assert!(last.is_none_or(|last| last < picture.time));
            let at = cuts.in_file(picture.time) + Duration::from_micros(500);
            assert!(time_of(number(&picture, SIZE)).abs_diff(at) < Duration::from_millis(1_501));
            let camera = all.camera.as_ref().unwrap().picture().unwrap();
            assert_eq!(
                (camera.width, camera.height),
                (96, 72),
                "{CAMERA:?} is too large"
            );
            let right = camera_color(at.as_secs() as u32);
            let is_right = camera
                .pixels
                .iter()
                .zip(right)
                .all(|it| it.0.abs_diff(it.1) < 40);
            assert!(
                is_right,
                "{at:?}: {:?} is not {right:?}",
                &camera.pixels[..3]
            );
            (count, last) = (count + 1, Some(picture.time));
        }
        assert!((95..=104).contains(&count), "{count} in 3.4 s");

        // Without the camera nobody reads it, and nothing moves.
        changes.camera.is_on = false;
        let still = open(&changes);
        assert!(still.camera.is_none() && still.count() <= 8);
    }

    #[test]
    fn a_picture_comes_no_sooner_than_it_is_wanted() {
        let folder = Folder::new();
        let sample = Sample {
            seconds: 2,
            ..Sample::default()
        };
        let Some(recording) = sample.record(&folder) else {
            return;
        };
        let changes = Changes::first(&recording.recorded);
        let apart = Duration::from_millis(100);
        let pace = Pace {
            screen: apart,
            over_it: apart,
            again: Duration::from_secs(60),
        };
        let all = Finished::open(&recording, &changes, None, pace).unwrap();
        for (index, picture) in all.enumerate() {
            let picture = picture.unwrap();
            assert_eq!(picture.time, apart * index as u32);
            assert_eq!(number(&picture, SIZE), index as u32 * 3);
        }
    }

    #[test]
    fn one_moment_is_a_picture_in_full_size() {
        let folder = Folder::new();
        let Some(recording) = Sample::default().record(&folder) else {
            return;
        };
        let changes = Changes::first(&recording.recorded);
        let picture = picture_at(&recording, &changes, Millis(2_005)).unwrap();
        assert_eq!((picture.width, picture.height), SIZE);
        assert_eq!(number(&picture, SIZE), 60);
        let last = picture_at(&recording, &changes, Millis(99_000)).unwrap();
        assert_eq!(number(&last, SIZE), 179);
    }
}
