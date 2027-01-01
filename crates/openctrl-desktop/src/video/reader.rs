//! Reads a video.

use super::{Picture, Sound, Trouble, system};
use std::fs;
use std::path::Path;
use std::time::Duration;

/// A video that is open. It stays on its thread. Whoever wants to read on two threads opens the file twice, which is quick.
pub struct Reader {
    source: system::Source,
    about: About,
}

#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub length: Duration,
    pub width: u32,
    pub height: u32,
    /// Pictures a second on average. In a recording of the screen they do not come evenly.
    pub rate: f32,
    /// How many channels each track of sound has here, one or two.
    pub sounds: Vec<u16>,
}

impl About {
    /// The size that fits into this one and has the shape of the video. Never larger than the video itself.
    pub fn fitting(&self, width: u32, height: u32) -> (u32, u32) {
        let (own_width, own_height) = (f64::from(self.width), f64::from(self.height));
        let smaller = (f64::from(width) / own_width).min(f64::from(height) / own_height);
        match smaller < 1.0 {
            true => {
                let side = |pixels: f64| ((pixels * smaller).round() as u32).max(1);
                (side(own_width), side(own_height))
            }
            false => (self.width, self.height),
        }
    }
}

impl Reader {
    pub fn open(file: &Path) -> Result<Reader, Trouble> {
        if !fs::metadata(file).is_ok_and(|it| it.is_file() && it.len() > 0) {
            return Err(Trouble::Unreadable);
        }
        let (source, about) = system::Source::open(file)?;
        Ok(Reader { source, about })
    }

    pub fn about(&self) -> &About {
        &self.about
    }

    /// Exactly what is seen at this moment. After the end it is the last picture.
    pub fn picture_at(&self, time: Duration) -> Result<Picture, Trouble> {
        let last = self.about.length.saturating_sub(Duration::from_millis(1));
        let mut pictures = self.pictures_from(time.min(last), None)?;
        pictures.next().unwrap_or(Err(Trouble::Unreadable))
    }

    /// Some picture near this moment, no larger than this, for a timeline. It is found quickly, because it may be up to two seconds
    /// off.
    pub fn small_picture(
        &self,
        near: Duration,
        width: u32,
        height: u32,
    ) -> Result<Picture, Trouble> {
        let size = self.about.fitting(width.max(1), height.max(1));
        self.source.small(near.min(self.about.length), size)
    }

    /// One after the other, beginning with the one that is seen at this moment. `at_most` makes them smaller, which saves work if
    /// the window is small.
    pub fn pictures_from(
        &self,
        time: Duration,
        at_most: Option<(u32, u32)>,
    ) -> Result<Pictures, Trouble> {
        let all = (self.about.width, self.about.height);
        let size = at_most.map_or(all, |(width, height)| {
            self.about.fitting(width.max(1), height.max(1))
        });
        Ok(Pictures(self.source.pictures(time, size)?))
    }

    /// The sound of one track from this moment on, in pieces of any length. Whoever plays it has to look at their times, because a
    /// piece can begin a little before the moment, and there can be gaps.
    pub fn sound_from(&self, track: usize, time: Duration) -> Result<Sounds, Trouble> {
        let channels = self.about.sounds.get(track).copied();
        let channels = channels.ok_or(Trouble::Unreadable)?;
        Ok(Sounds(self.source.sounds(track, time, channels)?))
    }
}

/// Ends after the last picture, or after an error.
pub struct Pictures(system::Pictures);

impl Iterator for Pictures {
    type Item = Result<Picture, Trouble>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}

/// Ends after the last piece, or after an error.
pub struct Sounds(system::Sounds);

impl Iterator for Sounds {
    type Item = Result<Sound, Trouble>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0.next()
    }
}
