//! What the sign on the screen shows while it records. It is small, so the UI can ask for it with every picture that it draws.

use super::{Kind, Millis, Source, With};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub phase: Phase,
    pub kind: Kind,
    /// What is really recorded. Less than what was wanted if something broke, and then a note says so.
    pub with: With,
    /// How long the video is so far, without the pauses.
    pub length: Millis,
    /// How long it pauses already. Nothing if it does not.
    pub paused: Millis,
    /// From 0, which is silence, to 1, which is very loud. Nothing while it pauses, and 0 for a sound that is not recorded.
    pub voice: f32,
    pub computer: f32,
    /// For so many minutes the disk has room. Nothing as long as nobody knows.
    pub minutes_left: Option<u32>,
    /// What went wrong although it goes on. The newest one last.
    pub notes: Vec<Note>,
    /// So many places the person wanted to find again. They have to see that openctrl heard it.
    pub marks: usize,
    /// So many pictures are not in the video, because the computer was too slow or because something was on them that must be in no
    /// video.
    pub left_out: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// So many seconds until it begins. Nothing is recorded yet. 0 if something is not ready although the time is up.
    GetsReady(u32),
    Records,
    Paused,
    /// The files are completed. That takes a moment.
    Ends,
    Over(Over),
}

/// What came of it.
#[derive(Clone, Debug, PartialEq)]
pub enum Over {
    /// It is in this folder, and [`super::Recording::open`] opens it.
    Kept(PathBuf, End),
    /// The person wants nothing of it. The folder is complete, and the app puts it into the trash of the system.
    ThrownAway(PathBuf),
    /// Nothing was recorded, and no folder is there. Why, in words for the person, or nothing if they stopped it before it began.
    Nothing(Option<String>),
}

/// Why a recording ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum End {
    /// The person said so, pressed the button, or pressed Esc twice.
    Stopped,
    /// After an hour.
    TimeUp,
    /// After an hour in one pause.
    Forgotten,
    /// The disk is almost full.
    NoRoom,
    /// What was recorded is not there any more, such as a window that was closed.
    Gone,
    /// The system does not go on.
    Broken,
    /// openctrl or the computer ended in the middle. This was noticed when it was opened again.
    Crashed,
}

/// Something that went wrong, for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub about: Source,
    pub words: String,
}

/// The end is near, and the person can still do something about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// It ends by itself after so many minutes.
    Time(u32),
    /// The same, because of a pause that lasts so long already. It does not if the person goes on.
    Pause(u32),
    /// The disk has room for so many minutes.
    Room(u32),
}

impl State {
    /// Before the first second.
    pub fn new(kind: Kind, with: With, countdown: u32) -> State {
        State {
            phase: Phase::GetsReady(countdown),
            kind,
            with,
            length: Millis(0),
            paused: Millis(0),
            voice: 0.0,
            computer: 0.0,
            minutes_left: None,
            notes: Vec::new(),
            marks: 0,
            left_out: 0,
        }
    }

    /// Whether it records or will in a moment. As long as this is so, the sign stands on the screen.
    pub fn is_running(&self) -> bool {
        !matches!(self.phase, Phase::Over(_))
    }

    /// What ends it first, from ten minutes before.
    pub fn warning(&self) -> Option<Warning> {
        if !matches!(self.phase, Phase::Records | Phase::Paused) {
            return None;
        }
        let (longest, before) = (
            Millis::from(super::LONGEST).0,
            Millis::from(super::WARN_BEFORE).0,
        );
        let minutes = |millis: u64| u32::try_from(millis.div_ceil(60_000)).unwrap_or(u32::MAX);
        let time = minutes(longest.saturating_sub(self.length.0));
        let before = minutes(before);
        let pause = Millis::from(super::LONGEST_PAUSE).0;
        let pause = minutes(pause.saturating_sub(self.paused.0));
        // Meanwhile the hour comes no nearer, but others can fill the disk.
        let ends_first = pause <= before && self.minutes_left.is_none_or(|room| pause < room);
        if self.phase == Phase::Paused && ends_first {
            return Some(Warning::Pause(pause));
        }
        match self.minutes_left {
            Some(room) if room < before && room < time => Some(Warning::Room(room)),
            _ if time <= before => Some(Warning::Time(time)),
            _ => None,
        }
    }

    /// The line beside the length, such as "One window, with your voice".
    pub fn in_words(&self) -> String {
        match &self.phase {
            Phase::GetsReady(_) => "Starts in a moment".into(),
            Phase::Records => self.what_it_records(),
            Phase::Paused => "Nothing is recorded".into(),
            Phase::Ends => "It is kept in a moment".into(),
            Phase::Over(Over::Kept(_, End::Stopped)) => format!("Video kept, {}", self.length),
            Phase::Over(Over::Kept(_, end)) => {
                format!("Video kept, {}. {}", self.length, end.in_words())
            }
            Phase::Over(Over::ThrownAway(_)) => "Thrown away".into(),
            Phase::Over(Over::Nothing(Some(why))) => why.clone(),
            Phase::Over(Over::Nothing(None)) => "Nothing was recorded".into(),
        }
    }

    fn what_it_records(&self) -> String {
        let is_sound = self.kind == Kind::Sound;
        let parts = [
            (self.with.my_voice, "your voice"),
            (self.with.camera, "the camera"),
            (self.with.computer && is_sound, "the sound of the computer"),
        ];
        let parts: Vec<&str> = parts.iter().filter(|it| it.0).map(|it| it.1).collect();
        let parts = parts.join(" and ");
        let what = match self.kind {
            Kind::Window => "One window",
            Kind::Screen => "The whole screen",
            Kind::Area => "An area",
            Kind::Sound if parts.is_empty() => "Only sound",
            // Short enough for the sign, which has two lines for it beside its buttons.
            Kind::Sound => return format!("Only {parts}"),
        };
        match parts.is_empty() {
            true => what.into(),
            false => format!("{what}, with {parts}"),
        }
    }
}

impl End {
    pub fn in_words(self) -> &'static str {
        match self {
            End::Stopped => "You ended it.",
            End::TimeUp => "It ended after an hour, because no recording is longer.",
            End::Forgotten => "It ended because it was paused for an hour.",
            End::NoRoom => "It ended because the disk is almost full.",
            End::Gone => "It ended because what it recorded was closed.",
            End::Broken => "It ended because the system did not go on.",
            End::Crashed => "It ended in the middle, and this is what was kept.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> State {
        let with = With {
            my_voice: true,
            ..With::default()
        };
        State {
            phase: Phase::Records,
            ..State::new(Kind::Window, with, 3)
        }
    }

    #[test]
    fn the_sign_says_what_is_recorded() {
        let mut state = state();
        assert_eq!(state.in_words(), "One window, with your voice");
        state.with.camera = true;
        assert_eq!(
            state.in_words(),
            "One window, with your voice and the camera"
        );
        for (with, words) in [
            ((true, false), "Only your voice"),
            ((false, true), "Only the sound of the computer"),
            (
                (true, true),
                "Only your voice and the sound of the computer",
            ),
            ((false, false), "Only sound"), // both devices are gone
        ] {
            let with = With {
                my_voice: with.0,
                computer: with.1,
                ..With::default()
            };
            let sound = State {
                phase: Phase::Records,
                ..State::new(Kind::Sound, with, 3)
            };
            assert_eq!(sound.in_words(), words);
        }
        state.phase = Phase::Paused;
        assert_eq!(state.in_words(), "Nothing is recorded");
        state.length = Millis::of_seconds(48);
        state.phase = Phase::Over(Over::Kept("here".into(), End::Stopped));
        assert_eq!(state.in_words(), "Video kept, 0:48");
        assert!(!state.is_running());
        state.phase = Phase::Over(Over::Kept("here".into(), End::NoRoom));
        assert!(state.in_words().contains("disk"));
    }

    #[test]
    fn the_end_is_announced_ten_minutes_before() {
        let mut state = state();
        let minute = Millis::of_seconds(60).0;
        for (length, room, warning) in [
            (1, None, None),
            (49, Some(500), None),
            (50, Some(500), Some(Warning::Time(10))),
            (58, None, Some(Warning::Time(2))),
            (1, Some(9), Some(Warning::Room(9))),
            // What comes first
            (58, Some(5), Some(Warning::Time(2))),
            (55, Some(3), Some(Warning::Room(3))),
        ] {
            state.length = Millis(length * minute);
            state.minutes_left = room;
            assert_eq!(state.warning(), warning, "{length} {room:?}");
        }
        state.phase = Phase::Paused;
        for (paused, room, warning) in [
            (1, Some(500), Warning::Time(5)),
            (52, Some(500), Warning::Pause(8)),
            (52, Some(3), Warning::Room(3)),
        ] {
            (state.paused, state.minutes_left) = (Millis(paused * minute), room);
            assert_eq!(state.warning(), Some(warning), "{paused}");
        }
        state.phase = Phase::GetsReady(3);
        assert_eq!(state.warning(), None);
    }
}
