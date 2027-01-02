//! Choosing an area on the screen, and the way in which its picture is taken or its video is recorded. The voice, the mouse and the
//! keys give the same [`Order`]s, and [`Choice`] knows what came of them. Only computes.
//!
//! Places count in the units of the system here, points on macOS and pixels on Windows, because only so the displays lie beside each
//! other without a gap. Everybody else counts in points, so they are changed on the way in, from [`Shown`](super::Shown), and on the
//! way out, into a [`Take`] or a [`Record`](crate::film::Record).

mod change;
pub(super) mod ground;
mod mouse;
mod said;
mod sound;
mod video;

pub use change::{Change, Much, Sides};
pub use ground::{Number, Screen};
pub use mouse::{Grip, Under};
pub use said::read;

use super::{ShownWindow, Take, Then, What};
use crate::film::Source;
use crate::preset::{self, Preset, Way};
use crate::screen::Place;
use ground::Ground;
use mouse::Pull;
use std::time::Duration;
use video::Video;

const NOTHING_CHOSEN: &str =
    "Nothing is chosen yet. Draw an area, or say “window one” or “the left half”.";
const NO_WINDOW: &str = "No window is open. Say “the whole screen” or “the left half”.";
const NOTHING_BEFORE: &str = "There is nothing to take back.";
const NO_LAST_AREA: &str = "You have not taken an area yet. Draw one, or say “window one”.";

/// What the picture or the video shows. These are the words on the buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Area,
    Window,
    Screen,
    LongPage,
    /// Of any of the others. Only the text in it is copied.
    Words,
    /// No picture at all. Only what can be recorded can be that.
    OnlySound,
}

impl Kind {
    /// In the order in which they stand there.
    pub const OF_PICTURE: [Kind; 5] = [
        Kind::Area,
        Kind::Window,
        Kind::Screen,
        Kind::LongPage,
        Kind::Words,
    ];
    pub const OF_VIDEO: [Kind; 4] = [Kind::Area, Kind::Window, Kind::Screen, Kind::OnlySound];

    /// On its button, so this can be said.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Area => "Area",
            Kind::Window => "Window",
            Kind::Screen => "Whole screen",
            Kind::LongPage => "Long page",
            Kind::Words => "Words",
            Kind::OnlySound => "Only sound",
        }
    }
}

/// One thing that a person wants while they choose.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// A video, or else a picture. What was chosen stays.
    Video(bool),
    Kind(Kind),
    /// By its number. The one in front is 1.
    Window(usize),
    /// Everything from one to the other.
    Windows(usize, usize),
    /// By the name of its app, or by words of its title.
    Named(String),
    /// By its number, or the one that the person is at.
    Display(Option<usize>),
    Part(Part, Of),
    /// The same area as the last time.
    Last,
    Change(Change),
    /// The change before once more, so much of it.
    More(Much),
    /// So many pixels wide and high.
    Size(f32, f32),
    /// What was chosen before.
    Back,
    /// On or off. Nothing changes what it is now.
    Pointer(Option<bool>),
    /// The same for what is recorded with a video. Whoever turns one on wants a video.
    With(Source, Option<bool>),
    Wait(Duration),
    Then(Then),
    /// A way with a name. Only the one that is set then is meant, and the area is still to be chosen.
    Preset(Preset),
    Take,
    Leave,
}

/// How much of something, seen from its top left corner. Everything counts from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

/// What a [`Part`] belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Of {
    /// The display that the person is at.
    Here,
    Display(usize),
    Window(usize),
    /// What is chosen now. Nothing means the window in front.
    It,
}

/// What came of an [`Order`].
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    Yes,
    /// The person wants it now: ask [`Choice::take`], or [`Choice::record`] if it is a video.
    Takes,
    Leaves,
    /// Nothing has changed. Why, and what the person can do.
    No(String),
}

/// What is in the picture as far as it is known.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Chosen {
    #[default]
    Nothing,
    Area(Place),
    /// With the number by which the system knows it.
    Window(Place, u64),
    /// All displays.
    Screen,
    /// The place in the list, which begins with 0.
    Display(usize),
    /// The window in front. What goes on below it is not seen yet.
    Page(Place),
    /// No picture.
    OnlySound,
}

/// What [`Order::Back`] brings back.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Before {
    chosen: Chosen,
    is_video: bool,
}

/// Everything that is chosen, until the picture is taken.
#[derive(Clone, Debug)]
pub struct Choice {
    ground: Ground,
    chosen: Chosen,
    pointer: bool,
    wait: Duration,
    then: Then,
    /// Instead of `then`, only the text is copied.
    words: bool,
    /// The name of the preset and its way. It counts as long as nothing else was changed after it.
    preset: Option<(String, Way)>,
    before: Vec<Before>,
    last_change: Option<Change>,
    /// Several windows fit what was said, so their numbers have to be seen.
    asks: bool,
    pull: Option<Pull>,
    /// The last press found only sound, so nobody has seen a picture before it.
    pressed_without_picture: bool,
    video: Video,
}

impl Choice {
    /// `screens` are the displays in the order of [`Shown::displays`](super::Shown::displays), and `here` the one that the person is
    /// at. `take` has what they have said already.
    pub fn new(screens: Vec<Screen>, here: usize, windows: &[ShownWindow], take: &Take) -> Choice {
        Choice {
            ground: Ground::new(screens, here, windows),
            chosen: Chosen::Nothing,
            pointer: take.pointer,
            wait: take.wait,
            then: match take.then {
                Then::Words => Then::Edit,
                then => then,
            },
            words: take.then == Then::Words,
            preset: None,
            before: Vec::new(),
            last_change: None,
            asks: false,
            pull: None,
            pressed_without_picture: false,
            video: Video::default(),
        }
    }

    /// Either all of them or none, so that half a sentence changes nothing.
    pub fn give(&mut self, orders: &[Order]) -> Done {
        let was = self.clone();
        self.asks = false;
        let begins_unseen = orders.contains(&Order::Take) && !self.is_only_sound();
        let mut all = orders.iter().enumerate();
        let done = all.try_fold(Done::Yes, |_, (at, order)| {
            let done = self.follow(order)?;
            if *order == Order::Kind(Kind::OnlySound) {
                self.goes_by_its_sentence(&orders[..at], begins_unseen);
            }
            Ok(done)
        });
        // Only at the end, because "with the camera, window one" says last that there is a picture.
        let done = match done.and_then(|done| self.can_have(orders).map(|()| done)) {
            Ok(done) => done,
            Err(why) => {
                let asks = self.asks;
                *self = Choice { asks, ..was };
                return Done::No(why);
            }
        };
        self.fits_video();
        if !orders.contains(&Order::Back) {
            self.has_left(Before {
                chosen: was.chosen,
                is_video: was.video.is_wanted,
            });
        }
        done
    }

    /// One more step to go back, if something else is chosen now.
    fn has_left(&mut self, before: Before) {
        if before.chosen != self.chosen {
            self.before.push(before);
        }
    }

    fn goes_back(&mut self) -> Result<(), String> {
        let before = self.before.pop().ok_or(NOTHING_BEFORE)?;
        // Only a video can be without a picture, so this can have made one of a picture, or the other way round.
        if self.is_only_sound() || before.chosen == Chosen::OnlySound {
            self.video.is_wanted = before.is_video;
        }
        self.chosen = before.chosen;
        Ok(())
    }

    fn follow(&mut self, order: &Order) -> Result<Done, String> {
        match order {
            Order::Take => {
                match self.is_video() {
                    true => drop(self.record()?),
                    false => drop(self.take()?),
                }
                return Ok(Done::Takes);
            }
            Order::Leave => return Ok(Done::Leaves),
            Order::Back => self.goes_back()?,
            Order::Video(is_video) => self.becomes_video(*is_video),
            Order::Kind(kind) => self.becomes(*kind)?,
            Order::Change(change) => self.changes(*change)?,
            Order::More(much) => {
                let change = self.last_change.ok_or_else(|| self.no_area())?;
                self.changes(Change {
                    much: *much,
                    ..change
                })?;
            }
            Order::Size(width, height) => {
                let area = self.area().ok_or_else(|| self.no_area())?;
                self.chosen = Chosen::Area(self.ground.sized(area, *width, *height));
            }
            Order::Pointer(on) if self.is_video() => self.records_with(Source::Pointer, *on),
            Order::Pointer(on) => {
                self.pointer = on.unwrap_or(!self.pointer);
            }
            Order::With(source, on) => self.records_with(*source, *on),
            Order::Wait(wait) => self.wait = *wait,
            Order::Then(then) if self.is_video() => self.then_video(*then)?,
            Order::Then(then) => {
                self.words = *then == Then::Words;
                if !self.words {
                    self.then = *then;
                }
            }
            Order::Preset(preset) => self.goes_by(preset)?,
            order => self.chosen = self.found(order)?,
        }
        Ok(Done::Yes)
    }

    /// Where something is that the person has named.
    fn found(&mut self, order: &Order) -> Result<Chosen, String> {
        let ground = &self.ground;
        Ok(match order {
            Order::Window(number) => self.window(*number)?,
            Order::Windows(first, last) => Chosen::Area(ground.windows(*first, *last)?),
            Order::Named(name) => match ground.named(name)[..] {
                [] => return Err(ground.unknown(name)),
                [number] => self.window(number)?,
                [first, second, ..] => {
                    self.asks = true;
                    return Err(format!(
                        "There are several. Say “window {first}” or “window {second}”."
                    ));
                }
            },
            Order::Display(number) => Chosen::Display(ground.display(*number)?),
            Order::Part(part, of) => {
                let whole = match of {
                    Of::Here => ground.place_of(ground.here(self.place(self.with_picture()))),
                    Of::Display(number) => ground.place_of(ground.display(Some(*number))?),
                    Of::Window(number) => ground.window(*number)?,
                    Of::It => match self.area() {
                        Some(area) => area,
                        None => ground.window(1)?,
                    },
                };
                Chosen::Area(ground.part(whole, *part))
            }
            Order::Last => {
                let last = super::last_area().and_then(|it| ground.seen(ground.out_of_points(it)));
                Chosen::Area(last.ok_or(NO_LAST_AREA)?)
            }
            _ => self.chosen,
        })
    }

    /// The one with this number, which a person counts from 1.
    fn window(&self, number: usize) -> Result<Chosen, String> {
        let (place, number) = self.ground.window_with(number)?;
        Ok(Chosen::Window(place, number))
    }

    fn becomes(&mut self, kind: Kind) -> Result<(), String> {
        self.can_be(kind)?;
        self.chosen = match (kind, self.with_picture()) {
            (Kind::OnlySound, _) => {
                self.becomes_only_sound();
                return Ok(()); // "only the words" is still set for a picture
            }
            (Kind::Words, now) => now,
            (Kind::Area, Chosen::Window(at, _) | Chosen::Page(at) | Chosen::Area(at)) => {
                Chosen::Area(at)
            }
            // Everything is in that, so a part of it is meant.
            (Kind::Area, _) => Chosen::Nothing,
            (Kind::Window, _) => self.window(1)?,
            (Kind::LongPage, _) => Chosen::Page(self.ground.in_front().ok_or(NO_WINDOW)?),
            (Kind::Screen, now) if self.is_video() => {
                let area = self.place(now).filter(|_| now != Chosen::Screen);
                Chosen::Display(self.ground.here(area))
            }
            (Kind::Screen, _) => Chosen::Screen,
        };
        self.words = kind == Kind::Words;
        Ok(())
    }

    fn changes(&mut self, change: Change) -> Result<(), String> {
        let area = self.area().ok_or_else(|| self.no_area())?;
        self.chosen = Chosen::Area(self.ground.changed(area, change));
        self.last_change = Some(change);
        Ok(())
    }

    fn goes_by(&mut self, preset: &Preset) -> Result<(), String> {
        let way = &preset.way;
        if let Some(kind) = self.goes_by_video(way) {
            self.becomes(kind)?;
            self.fits_video();
            self.is_kept_as(&preset.name);
            return Ok(());
        }
        self.becomes_video(false);
        let kind = match way.what {
            preset::What::Window => Kind::Window,
            preset::What::Screen => Kind::Screen,
            preset::What::LongPage => Kind::LongPage,
            preset::What::Words => Kind::Words,
            _ => Kind::Area,
        };
        self.becomes(kind)?;
        self.pointer = way.pointer;
        self.wait = Duration::from_secs(way.wait_seconds.into()).min(super::LONGEST_WAIT);
        self.then = match way.then {
            preset::Then::Edit | preset::Then::Keep => Then::Edit,
            preset::Then::Copy => Then::Copy,
            preset::Then::Save => Then::Save,
        };
        self.is_kept_as(&preset.name);
        Ok(())
    }

    /// How it would be taken or recorded now, to keep that under a name.
    pub fn way(&self) -> Way {
        if self.is_video() {
            return self.way_of_video();
        }
        Way {
            what: match self.kind() {
                Kind::Area => preset::What::Area,
                Kind::Window => preset::What::Window,
                Kind::Screen => preset::What::Screen,
                Kind::LongPage => preset::What::LongPage,
                Kind::Words => preset::What::Words,
                Kind::OnlySound => preset::What::OnlySound, // never here, because that is a video
            },
            pointer: self.pointer,
            wait_seconds: u32::try_from(self.wait.as_secs()).unwrap_or_default(),
            then: match self.then {
                Then::Copy => preset::Then::Copy,
                Then::Save => preset::Then::Save,
                Then::Edit | Then::Words => preset::Then::Edit,
            },
            ..Way::default()
        }
    }

    /// The person has kept it under this name.
    pub fn is_kept_as(&mut self, name: &str) {
        self.preset = Some((name.into(), self.way()));
    }

    /// The picture that is wanted. Otherwise why there is none yet.
    pub fn take(&self) -> Result<Take, String> {
        let what = match self.chosen {
            Chosen::Nothing | Chosen::OnlySound => return Err(NOTHING_CHOSEN.into()),
            Chosen::Area(area) | Chosen::Window(area, _) => What::Area(self.ground.in_points(area)),
            Chosen::Screen => What::Screen,
            Chosen::Display(at) => What::Display(at + 1),
            Chosen::Page(_) => What::LongPage,
        };
        Ok(Take {
            what,
            pointer: self.pointer,
            wait: self.wait,
            then: self.then(),
        })
    }
}

/// What is to be seen.
impl Choice {
    /// The button that is chosen.
    pub fn kind(&self) -> Kind {
        match self.chosen {
            _ if self.words && !self.is_video() => Kind::Words,
            Chosen::Nothing | Chosen::Area(_) => Kind::Area,
            Chosen::Window(..) => Kind::Window,
            Chosen::Screen | Chosen::Display(_) => Kind::Screen,
            Chosen::Page(_) => Kind::LongPage,
            Chosen::OnlySound => Kind::OnlySound,
        }
    }

    pub fn pointer(&self) -> bool {
        match self.is_video() {
            true => self.with().pointer,
            false => self.pointer,
        }
    }

    pub fn wait(&self) -> Duration {
        self.wait
    }

    pub fn then(&self) -> Then {
        match self.words {
            true => Then::Words,
            false => self.then,
        }
    }

    pub fn preset(&self) -> Option<&str> {
        let (name, way) = self.preset.as_ref()?;
        (*way == self.way()).then_some(name)
    }

    /// Everything that is in the picture lies in this. Nothing if nothing is chosen.
    pub fn area(&self) -> Option<Place> {
        self.place(self.chosen)
    }

    fn place(&self, chosen: Chosen) -> Option<Place> {
        match chosen {
            Chosen::Nothing | Chosen::OnlySound => None,
            Chosen::Area(at) | Chosen::Window(at, _) | Chosen::Page(at) => Some(at),
            Chosen::Screen => Some(self.ground.all()),
            Chosen::Display(at) => Some(self.ground.place_of(at)),
        }
    }

    /// The area with a grip at each side and each corner. Nothing if nobody can pull at it: a long page has the size of its window,
    /// and several displays have no corners of their own.
    pub fn with_grips(&self) -> Option<Place> {
        let is_one = match self.chosen {
            Chosen::Page(_) => false,
            Chosen::Screen => self.ground.screens().len() == 1,
            _ => true,
        };
        self.area().filter(|_| is_one)
    }

    /// What stays bright. Several only if all displays are chosen, because they may have different heights.
    pub fn frames(&self) -> Vec<Place> {
        match self.chosen {
            Chosen::Screen => self.ground.screens().iter().map(|it| it.place).collect(),
            _ => self.area().into_iter().collect(),
        }
    }

    /// So large the picture becomes. Nothing for a long page, because nobody knows how long it is.
    pub fn pixels(&self) -> Option<(u32, u32)> {
        match self.chosen {
            Chosen::Nothing | Chosen::Page(_) => None,
            _ => Some(self.ground.pixels(self.area()?)),
        }
    }

    /// Where each window has its number. None while an area is there, because they would only be in the way.
    pub fn numbers(&self) -> Vec<Number> {
        let is_open = matches!(self.chosen, Chosen::Nothing | Chosen::Window(..));
        match (is_open || self.asks) && self.pull.is_none() {
            true => self.ground.numbers(),
            false => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
