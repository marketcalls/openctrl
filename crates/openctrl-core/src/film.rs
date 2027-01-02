//! Videos of the screen with their sound: what a person wants to record, what they say while it records, how it is kept, and how they
//! cut it afterwards. No system is in here. The desktop crates only record what they are told, and `openctrl-picture` draws.
//!
//! - [`Record`] is what the person wants. Only their own word or click makes one: no step of an AI, of a saved task or of a coding
//!   agent can ask for a recording, and none may be added. Whoever begins one has to say who wants it, see [`Asker`].
//! - [`During`] is what they say meanwhile, [`Course`] knows when it runs, pauses and ends, [`State`] is what the sign on the screen
//!   shows, and [`Warned`] tells once that the end is near.
//! - [`Guard`] decides which pictures of the screen may be in the video at all.
//! - [`Recording`] is a folder on the disk that can be opened after every crash.
//! - [`Order`] is what they say to cut it, and [`Changes`] is what came of that. The recording itself is never changed. Each [`Cut`]
//!   stays in a list as it was made, and only playing and saving make one thing of them. [`Steps`] are what "undo" goes back to.
//! - [`Unclear`] is a video that a newer openctrl changed in a way that this one does not know. Nothing finished is made of it.
//!
//! There are three times, and each has its own place:
//!
//! 1. The clock of the computer, as a `Duration` since the sources were opened. It goes on in a pause. Only the sources, the guard
//!    and the timeline know it.
//! 2. The time of the recording, without its pauses: [`Millis`]. The files, the orders and the timeline in the window all mean this
//!    one, also after something was cut out. So "at 0:12" is the same place before and after a cut.
//! 3. The time of the finished video, without what was cut out. [`Cuts`] turns it into the second one and back.

mod changes;
mod course;
mod cut;
mod cuts;
mod folder;
mod guard;
mod hidden;
mod limit;
mod listed;
mod millis;
mod order;
mod said;
mod sample;
mod state;
mod steps;
mod timeline;
mod trail;
mod unfinished;
mod unknown;
mod which;
mod words;

use crate::preset::{self, Way};
use crate::screen::Place;
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub use changes::{Camera, CameraForm, CameraSize, Changes, Loudness, NextId};
pub use course::Course;
pub use cut::{By, Cut, CutKind, CutState};
pub use cuts::{Cuts, Span};
pub use folder::{NotOpened, Recorded, Recording, Tracks};
pub use guard::{
    Allowed, Check, Guard, Kept, must_be_hidden, must_be_hidden_alone, must_be_silent,
};
pub use hidden::{Hidden, Placed};
pub use limit::{
    LEFT_ALONE, LONGEST, LONGEST_PAUSE, RESERVE, WARN_BEFORE, Warned, has_to_end, minutes_left,
};
pub use millis::{BLINK, Millis, Part};
pub use order::{Back, During, Format, GIF_WIDE, Grow, Moment, Order, Size, Speed, Stretch, Use};
pub use said::{
    EndsAnd, EndsBefore, Said, Seen, Wanted, answer, during, ends_and, ends_before,
    is_only_for_a_video, makes_silent, names_the_recording, read, request, understand, wanted,
    wanted_with_its_end,
};
pub(crate) use said::{named_sources, records_sounds_alone, sounds_alone};
pub use sample::{RATE, frames, time};
pub use state::{End, Note, Over, Phase, State, Warning};
pub use steps::Steps;
pub use timeline::{Pause, Piece, Timeline};
pub use trail::{Button, Event, Pointed, Shape, Trail, TrailFile};
pub use unfinished::{Making, Unfinished};
pub use unknown::{List, Unclear};
pub use which::{Choice, windows_called};

/// What the person wants to record, and what happens with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub what: What,
    pub with: With,
    /// So long it counts down before it begins.
    pub wait: Duration,
    pub then: Then,
}

/// Who wants a recording. It hears and sees everything, so only the person gets one. Whoever does not know for sure who it was says
/// that it was somebody else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    /// By their own word or their own click, just now.
    Person,
    SavedTask,
    /// The AI that carries out what the person said.
    Ai,
    /// One that works openctrl from outside.
    CodingAgent,
}

/// The countdown, if the person says nothing about it.
pub const COUNTDOWN: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// The window in front. It stays this one, also if another one comes to the front or if it moves.
    Front,
    /// The window of an app, by the name of the app.
    App(String),
    /// This very one, by its [`number`](crate::taking::ShownWindow::number). The person has chosen it on the screen just now, or among
    /// several with the same name.
    Window(u64),
    /// The display with the window in front. Both systems give the pictures of each display by themselves, and two of them in one
    /// video would be too small to read.
    Screen,
    /// One of them, in the order of [`Shown::displays`](crate::taking::Shown::displays). The first one is 1.
    Display(usize),
    /// On one display. What lies beyond its edge is not recorded.
    Area(Place),
    /// The person draws it, so the UI asks for it first. Then it is a [`What::Area`].
    AreaByHand,
    /// No picture at all, only the sounds that are chosen.
    OnlySound,
}

/// What is recorded besides the picture of the screen. Each is a track of its own and can be changed or left out afterwards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct With {
    pub my_voice: bool,
    /// Everything that the computer plays, except for openctrl itself.
    pub computer: bool,
    pub camera: bool,
    /// The pointer and the clicks.
    pub pointer: bool,
}

impl Default for With {
    /// What the computer shows and plays. The microphone and the camera show the person themselves, so they are only on if the
    /// person says so.
    fn default() -> With {
        With {
            my_voice: false,
            computer: true,
            camera: false,
            pointer: true,
        }
    }
}

impl With {
    /// Whether this is recorded, too. The screen is not in here, because [`What`] says that.
    pub fn has(&self, source: Source) -> bool {
        match source {
            Source::Screen => false,
            Source::Voice => self.my_voice,
            Source::Computer => self.computer,
            Source::Camera => self.camera,
            Source::Pointer => self.pointer,
        }
    }

    pub fn set(&mut self, source: Source, is_on: bool) {
        match source {
            Source::Screen => {}
            Source::Voice => self.my_voice = is_on,
            Source::Computer => self.computer = is_on,
            Source::Camera => self.camera = is_on,
            Source::Pointer => self.pointer = is_on,
        }
    }
}

/// What happens after the end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Then {
    /// It is kept, and the sign offers to open and to copy it.
    #[default]
    Keep,
    /// The window for cutting opens.
    Edit,
    /// It becomes an MP4 at once, as it is.
    Save,
    Copy,
}

/// Where something that is recorded comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Screen,
    /// My voice.
    Voice,
    /// The sound of the computer.
    Computer,
    Camera,
    Pointer,
}

/// The two sounds. They stay apart until the video is saved, so each has its own loudness.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Track {
    /// My voice.
    Voice,
    /// Of the computer.
    Computer,
}

/// What kind of thing was recorded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Window,
    #[default]
    Screen,
    Area,
    /// Only sound. Its video shows nothing but black.
    Sound,
}

impl Record {
    /// This with everything else as usual.
    pub fn of(what: What) -> Record {
        Record {
            what,
            with: With::default(),
            wait: COUNTDOWN,
            then: Then::default(),
        }
    }

    /// From a way that the person has kept under a name, such as "my lesson video". Nothing if it is one for pictures.
    pub fn in_this_way(way: &Way) -> Option<Record> {
        let what = match way.what {
            preset::What::VideoOfArea => What::AreaByHand,
            preset::What::VideoOfWindow => What::Front,
            preset::What::VideoOfScreen => What::Screen,
            preset::What::OnlySound => What::OnlySound,
            _ => return None,
        };
        // Whoever writes only this into the settings wants to hear something.
        let both = what == What::OnlySound && !way.my_voice && !way.computer_sound;
        Some(Record {
            what,
            with: With {
                my_voice: way.my_voice || both,
                computer: way.computer_sound || both,
                camera: way.camera,
                pointer: way.pointer,
            },
            wait: COUNTDOWN.max(Duration::from_secs(way.wait_seconds.into())),
            then: match way.then {
                preset::Then::Keep => Then::Keep,
                preset::Then::Edit => Then::Edit,
                preset::Then::Copy => Then::Copy,
                preset::Then::Save => Then::Save,
            },
        })
    }

    /// The other way round, to give this one a name. Nothing if it shows something that is there only this once.
    pub fn way(&self) -> Option<Way> {
        let what = match self.what {
            What::Area(_) | What::AreaByHand => preset::What::VideoOfArea,
            What::Front => preset::What::VideoOfWindow,
            What::Screen => preset::What::VideoOfScreen,
            What::OnlySound => preset::What::OnlySound,
            What::App(_) | What::Window(_) | What::Display(_) => return None,
        };
        let has_picture = self.what != What::OnlySound;
        let seconds = match self.wait {
            wait if wait <= COUNTDOWN => 0,
            wait => wait.as_secs().try_into().unwrap_or(u32::MAX),
        };
        Some(Way {
            what,
            pointer: has_picture && self.with.pointer,
            wait_seconds: seconds,
            then: match self.then {
                Then::Keep => preset::Then::Keep,
                Then::Edit => preset::Then::Edit,
                Then::Copy => preset::Then::Copy,
                Then::Save => preset::Then::Save,
            },
            saved_as: None,
            my_voice: self.with.my_voice,
            computer_sound: self.with.computer,
            camera: has_picture && self.with.camera,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neither_microphone_nor_camera_is_on_without_being_asked_for() {
        let record = Record::of(What::Front);
        assert!(!record.with.my_voice && !record.with.camera);
        assert_eq!(record.wait, Duration::from_secs(3));
    }

    #[test]
    fn a_kept_way_of_recording_is_used_and_one_for_pictures_is_not() {
        let way = Way {
            what: preset::What::VideoOfWindow,
            my_voice: true,
            pointer: true,
            wait_seconds: 10,
            then: preset::Then::Save,
            ..Way::default()
        };
        let record = Record::in_this_way(&way).unwrap();
        assert_eq!(record.what, What::Front);
        assert_eq!(
            record.with,
            With {
                my_voice: true,
                computer: false,
                camera: false,
                pointer: true
            }
        );
        assert_eq!((record.wait.as_secs(), record.then), (10, Then::Save));
        assert_eq!(Record::in_this_way(&Way::default()), None);
        // And back, so that what was recorded can get a name.
        assert_eq!(record.way(), Some(way));
        let simple = Record::of(What::Screen);
        let way = simple.way().unwrap();
        assert_eq!((way.wait_seconds, way.then), (0, preset::Then::Keep));
        assert_eq!(Record::in_this_way(&way), Some(simple));
        assert_eq!(Record::of(What::App("Notes".into())).way(), None);
    }

    /// It has neither camera nor pointer, whatever the switches said before.
    #[test]
    fn a_way_to_record_only_sound_is_kept_and_used() {
        let note = Record {
            with: With {
                my_voice: true,
                computer: false,
                camera: false,
                pointer: false,
            },
            ..Record::of(What::OnlySound)
        };
        let way = note.way().unwrap();
        assert_eq!(way.what, preset::What::OnlySound);
        assert!(way.what.is_video(), "it stands among those for videos");
        assert_eq!(Record::in_this_way(&way), Some(note.clone()));
        let with_more = Record {
            with: With {
                camera: true,
                pointer: true,
                ..note.with
            },
            ..note
        };
        assert_eq!(with_more.way(), Some(way.clone()));
        // Somebody has written it into the settings themselves, and named no sound.
        let bare = Way {
            my_voice: false,
            ..way
        };
        let with = Record::in_this_way(&bare).unwrap().with;
        assert!(with.my_voice && with.computer, "never a silent hour");
    }
}
