//! The same area for a video: what is recorded with it, and what a video cannot do.

use super::{Choice, Chosen, Kind, NOTHING_CHOSEN, Screen};
use crate::film::{self, COUNTDOWN, Record, Source, With};
use crate::preset::{self, Way};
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
        self.video = Video {
            is_wanted: true,
            with: record.with,
            then: record.then,
        };
        // Nobody has to choose the countdown.
        self.wait = match record.wait <= COUNTDOWN {
            true => Duration::ZERO,
            false => record.wait,
        };
    }

    pub(super) fn becomes_video(&mut self, is_video: bool) {
        self.video.is_wanted = is_video;
    }

    /// Nothing is none of them.
    pub(super) fn goes_by_video(&mut self, way: &Way) -> Option<Kind> {
        let record = Record::in_this_way(way)?;
        self.records_like(&record);
        Some(match record.what {
            film::What::Front => Kind::Window,
            film::What::Screen => Kind::Screen,
            _ => Kind::Area,
        })
    }

    /// On or off, and nothing changes what it is now. A picture has no sound and no camera, so whoever wants one wants a video.
    pub(super) fn records_with(&mut self, source: Source, on: Option<bool>) {
        let is_on = on.unwrap_or(!self.video.with.has(source));
        if !self.video.is_wanted && !is_on {
            return;
        }
        self.video.is_wanted = true;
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
        let With {
            my_voice,
            computer,
            camera,
            pointer,
        } = self.video.with;
        Way {
            what: match self.kind() {
                Kind::Window => preset::What::VideoOfWindow,
                Kind::Screen => preset::What::VideoOfScreen,
                _ => preset::What::VideoOfArea,
            },
            pointer,
            wait_seconds: u32::try_from(self.wait.as_secs()).unwrap_or_default(),
            then: match self.video.then {
                film::Then::Keep => preset::Then::Keep,
                film::Then::Edit => preset::Then::Edit,
                film::Then::Copy => preset::Then::Copy,
                film::Then::Save => preset::Then::Save,
            },
            my_voice,
            computer_sound: computer,
            camera,
            ..Way::default()
        }
    }

    /// The video that is wanted. Otherwise why there is none yet.
    pub fn record(&self) -> Result<Record, String> {
        let what = match self.chosen {
            Chosen::Nothing => return Err(NOTHING_CHOSEN.into()),
            Chosen::Area(at) | Chosen::Page(at) => film::What::Area(self.ground.in_points(at)),
            Chosen::Window(_, number) => film::What::Window(number),
            Chosen::Screen => film::What::Screen,
            Chosen::Display(at) => film::What::Display(at + 1),
        };
        Ok(Record {
            what,
            with: self.video.with,
            wait: self.wait.max(COUNTDOWN),
            then: self.video.then,
        })
    }

    pub fn is_video(&self) -> bool {
        self.video.is_wanted
    }

    /// What is recorded with a video.
    pub fn with(&self) -> With {
        self.video.with
    }

    /// The buttons that there are.
    pub fn kinds(&self) -> &'static [Kind] {
        match self.video.is_wanted {
            true => &Kind::ALL[..3],
            false => &Kind::ALL,
        }
    }
}
