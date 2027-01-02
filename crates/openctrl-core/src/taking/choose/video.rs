//! The same area for a video: what is recorded with it, and what a video cannot do.

use super::sound::Sounds;
use super::{Choice, Chosen, Kind, NOTHING_CHOSEN, Screen};
use crate::film::{self, COUNTDOWN, Record, Source, With};
use crate::preset::Way;
use crate::taking::shot::shared;
use crate::taking::{ShownWindow, Take, Then, What};
use std::time::Duration;

const NO_LONG_PAGE: &str =
    "A video has no long page. Say “a window”, or “make it a picture” for the page.";
const NO_WORDS: &str = "Only a picture has words to copy. Say “make it a picture” first.";

/// What counts besides the area. It stays as it is while the person looks at a picture in between.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Video {
    /// A picture is taken without this being true.
    pub is_wanted: bool,
    pub with: With,
    pub then: film::Then,
    /// On besides `with`, but only while only sound is chosen. The person has not asked for them.
    pub by_itself: Sounds,
    /// The person has turned these on or off.
    pub said: Sounds,
}

impl Choice {
    /// `record` has what they have said already.
    pub fn of_video(
        screens: Vec<Screen>,
        here: usize,
        windows: &[ShownWindow],
        record: &Record,
    ) -> Choice {
        let picture = Take::of(What::AreaByHand);
        let mut choice = Choice::new(screens, here, windows, &picture);
        choice.records_like(record);
        choice
    }

    fn records_like(&mut self, record: &Record) {
        let video = &mut self.video;
        video.is_wanted = true;
        video.then = record.then;
        video.with = match record.what {
            // It says nothing about the camera and the pointer, so they are as before in the next video.
            film::What::OnlySound => With {
                camera: video.with.camera,
                pointer: video.with.pointer,
                ..record.with
            },
            _ => record.with,
        };
        video.by_itself = Sounds::default();
        // Nobody has to choose the countdown.
        self.wait = match record.wait <= COUNTDOWN {
            true => Duration::ZERO,
            false => record.wait,
        };
    }

    pub(super) fn becomes_video(&mut self, is_video: bool) {
        if !is_video {
            self.chosen = self.with_picture();
        }
        self.video.is_wanted = is_video;
    }

    /// Nothing is none of them.
    pub(super) fn goes_by_video(&mut self, way: &Way) -> Option<Kind> {
        let record = Record::in_this_way(way)?;
        self.records_like(&record);
        Some(match record.what {
            film::What::Front => Kind::Window,
            film::What::Screen => Kind::Screen,
            film::What::OnlySound => Kind::OnlySound,
            _ => Kind::Area,
        })
    }

    /// On or off, and nothing changes what it is now. A picture has no sound and no camera, so whoever wants one wants a video. What
    /// they turn off there is off in the next video.
    pub(super) fn records_with(&mut self, source: Source, on: Option<bool>) {
        let is_on = on.unwrap_or(!self.with().has(source));
        self.video.is_wanted |= is_on;
        if matches!(source, Source::Voice | Source::Computer) {
            self.sound_is_chosen(source);
        }
        self.video.with.set(source, is_on);
    }

    pub(super) fn then_video(&mut self, then: Then) -> Result<(), String> {
        self.video.then = match then {
            Then::Edit => film::Then::Edit,
            Then::Save => film::Then::Save,
            Then::Copy => film::Then::Copy,
            Then::Words => return Err(NO_WORDS.into()),
        };
        Ok(())
    }

    /// Why a video cannot be of this.
    pub(super) fn can_be(&self, kind: Kind) -> Result<(), String> {
        match kind {
            Kind::LongPage if self.video.is_wanted => Err(NO_LONG_PAGE.into()),
            Kind::Words if self.video.is_wanted => Err(NO_WORDS.into()),
            _ => Ok(()),
        }
    }

    /// What a picture can show and a video cannot becomes what comes next to it. The person sees it before anything begins: both
    /// systems give the pictures of one display at a time.
    pub(super) fn fits_video(&mut self) {
        if !self.video.is_wanted || self.pull.is_some() {
            return;
        }
        self.chosen = match self.chosen {
            Chosen::Screen => Chosen::Display(self.ground.here(None)),
            Chosen::Page(at) => match self.ground.window_with(1) {
                Ok((place, number)) if place == at => Chosen::Window(place, number),
                _ => Chosen::Area(at),
            },
            Chosen::Area(at) => {
                let display = self.ground.place_of(self.ground.here(Some(at)));
                Chosen::Area(shared(display, at).unwrap_or(at))
            }
            chosen => chosen,
        };
    }

    pub(super) fn way_of_video(&self) -> Way {
        let record = Record {
            what: match self.kind() {
                Kind::Window => film::What::Front, // not this one, because it is not there the next time
                Kind::Screen => film::What::Screen,
                Kind::OnlySound => film::What::OnlySound,
                _ => film::What::AreaByHand,
            },
            with: self.with(),
            wait: self.wait,
            then: self.video.then,
        };
        record.way().unwrap_or_default() // these always have one
    }

    /// The video that is wanted. Otherwise why there is none yet.
    pub fn record(&self) -> Result<Record, String> {
        let what = match self.chosen {
            Chosen::Nothing => return Err(NOTHING_CHOSEN.into()),
            Chosen::Area(at) | Chosen::Page(at) => film::What::Area(self.ground.in_points(at)),
            Chosen::Window(_, number) => film::What::Window(number),
            Chosen::Screen => film::What::Screen,
            Chosen::Display(at) => film::What::Display(at + 1),
            Chosen::OnlySound => {
                self.can_be_heard()?;
                film::What::OnlySound
            }
        };
        Ok(Record {
            what,
            with: self.with(),
            wait: self.wait.max(COUNTDOWN),
            then: self.video.then,
        })
    }

    pub fn is_video(&self) -> bool {
        self.video.is_wanted
    }

    /// The buttons that there are.
    pub fn kinds(&self) -> &'static [Kind] {
        match self.video.is_wanted {
            true => &Kind::OF_VIDEO,
            false => &Kind::OF_PICTURE,
        }
    }
}
