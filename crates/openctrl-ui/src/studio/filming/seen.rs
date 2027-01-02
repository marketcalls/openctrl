//! What the sign shows of a recording, from its [`State`]. It is asked ten times a second for up to an hour, and nothing is drawn as
//! long as the answer stays the same.

use crate::studio::Became;
use openctrl_core::film::{End, Millis, Note, Phase, Source, State, Warned, Warning};
use std::time::{Duration, Instant};

/// Time enough to read two lines.
pub const NOTE_STAYS: Duration = Duration::from_secs(15);
/// The person waits for these few words.
const MARK_STAYS: Duration = Duration::from_secs(4);
/// Lines of the loudness, one for each look.
pub const LINES: usize = 10;
/// In points. Silence is a row of dots.
const SILENCE: u8 = 2;
const LOUDEST: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    GetsReady,
    Records,
    Paused,
    /// The files are completed, and nothing is to be done any more.
    Ends,
}

/// Everything that is on the sign.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub mark: Mark,
    /// The length, or how many seconds are left before it begins.
    pub time: String,
    /// How loud it was lately, each in points. The newest one last.
    pub loudness: [u8; LINES],
    /// What is recorded.
    pub line: String,
    pub told: Option<Told>,
    /// For whoever cannot see it: what has just changed.
    pub spoken: String,
}

/// One thing that the person has to know besides.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub words: String,
    /// The end is near. Otherwise something does not work, or works again.
    pub is_warning: bool,
}

/// What the sign remembers between two looks.
pub struct Sees {
    loudness: [u8; LINES],
    /// How many of the notes and of the remembered places it has taken in.
    known: (usize, usize),
    /// The ones that nobody could read yet and how long they stay, the newest last. Only that one is shown.
    notes: Vec<(Note, Duration)>,
    /// When the one that is shown came.
    since: Option<Instant>,
    warned: Warned,
    is_warned: bool,
    spoken: String,
    last: Option<Mark>,
}

impl Default for Sees {
    fn default() -> Sees {
        Sees {
            loudness: [SILENCE; LINES],
            known: (0, 0),
            notes: Vec::new(),
            since: None,
            warned: Warned::default(),
            is_warned: false,
            spoken: String::new(),
            last: None,
        }
    }
}

impl Sees {
    /// `now` is given, because tests have a clock of their own.
    pub fn look(&mut self, state: &State, now: Instant) -> Seen {
        let mark = match state.phase {
            Phase::GetsReady(_) => Mark::GetsReady,
            Phase::Records => Mark::Records,
            Phase::Paused => Mark::Paused,
            // What came of it stands in the bar, as soon as it is where it belongs.
            Phase::Ends | Phase::Over(_) => Mark::Ends,
        };
        let line = match state.phase {
            Phase::Over(_) => State {
                phase: Phase::Ends,
                ..state.clone()
            }
            .in_words(),
            _ => state.in_words(),
        };
        if self.last.replace(mark) != Some(mark) {
            self.spoken = spoken(mark, &line);
        }
        self.hears(state, mark);
        let told = self.tells(state, mark, now);
        Seen {
            mark,
            time: match state.phase {
                Phase::GetsReady(seconds) => countdown(seconds),
                _ => state.length.to_string(),
            },
            loudness: self.loudness,
            line,
            told,
            spoken: self.spoken.clone(),
        }
    }

    fn hears(&mut self, state: &State, mark: Mark) {
        if mark != Mark::Records {
            self.loudness = [SILENCE; LINES];
            return;
        }
        let level = state.voice.max(state.computer).clamp(0.0, 1.0);
        self.loudness.rotate_left(1);
        // Whole points, so that a room that is nearly silent is a sign that stands still.
        let height = f32::from(SILENCE) + level * f32::from(LOUDEST - SILENCE);
        self.loudness[LINES - 1] = height.round() as u8;
    }

    /// One thing at a time: the newest note for a while, then the ones before it, and below them how near the end is.
    fn tells(&mut self, state: &State, mark: Mark, now: Instant) -> Option<Told> {
        if mark == Mark::Ends {
            self.notes.clear();
            return None;
        }
        if let (Some(since), Some((_, stays))) = (self.since, self.notes.last())
            && now.saturating_duration_since(since) >= *stays
        {
            self.notes.pop();
            self.since = None;
        }
        for note in state.notes.iter().skip(self.known.0) {
            self.takes(note.clone(), NOTE_STAYS);
        }
        if state.marks > self.known.1 {
            self.notes.retain(|(_, stays)| *stays != MARK_STAYS); // the one before
            let note = Note {
                about: Source::Screen,
                words: format!("Place {} is remembered", state.marks),
            };
            self.takes(note, MARK_STAYS);
        }
        self.known = (state.notes.len(), state.marks);
        let warning = self.warns(state);
        if let Some((note, _)) = self.notes.last() {
            self.since.get_or_insert(now);
            return Some(Told {
                words: note.words.clone(),
                is_warning: false,
            });
        }
        warning.map(|words| Told {
            words,
            is_warning: true,
        })
    }

    fn takes(&mut self, note: Note, stays: Duration) {
        // "The camera is back" makes "the camera is gone" wrong. The screen can have several things at once.
        self.notes.retain(|(before, _)| {
            let is_over = before.about == note.about && note.about != Source::Screen;
            !is_over && before.words != note.words
        });
        self.spoken.clone_from(&note.words);
        self.notes.push((note, stays));
        self.since = None;
    }

    /// As long as it is true. It is said aloud only once.
    fn warns(&mut self, state: &State) -> Option<String> {
        let words = state.warning().map(in_words);
        if self.warned.next(state).is_some() {
            self.is_warned = true;
            self.spoken.clone_from(words.as_ref()?);
        }
        self.is_warned &= words.is_some();
        words.filter(|_| self.is_warned)
    }
}

/// What is left to say of a recording that ended by itself. Nothing if the person did it, because then they know.
pub fn of_its_end(became: &Became) -> Option<Seen> {
    let (line, length, why) = match became {
        Became::Kept { length, end, .. } if *end != End::Stopped => {
            ("Video kept", *length, end.in_words())
        }
        Became::Nothing(Some(why)) => ("Nothing was recorded", Millis(0), why.as_str()),
        _ => return None,
    };
    Some(Seen {
        mark: Mark::Ends,
        time: length.to_string(),
        loudness: [SILENCE; LINES],
        line: line.into(),
        told: Some(Told {
            words: why.into(),
            is_warning: true,
        }),
        spoken: format!("{line}. {why}"),
    })
}

/// Somebody can ask for more than a minute.
fn countdown(seconds: u32) -> String {
    match seconds {
        0..60 => seconds.to_string(),
        _ => Millis::of_seconds(seconds.into()).to_string(),
    }
}

fn spoken(mark: Mark, line: &str) -> String {
    match mark {
        Mark::GetsReady => "The recording starts in a moment".into(),
        Mark::Records => format!("It records. {line}"),
        Mark::Paused => format!("Paused. {line}"),
        Mark::Ends => format!("The recording has ended. {line}"),
    }
}

fn in_words(warning: Warning) -> String {
    let in_minutes = |minutes| match minutes {
        0 => "in less than a minute".to_owned(),
        1 => "in 1 minute".into(),
        minutes => format!("in {minutes} minutes"),
    };
    match warning {
        Warning::Time(minutes) => format!(
            "It ends {}, because no recording is longer than an hour",
            in_minutes(minutes)
        ),
        Warning::Pause(minutes) => format!(
            "It ends {}, because it was paused for so long. Say “go on”",
            in_minutes(minutes)
        ),
        Warning::Room(minutes) => format!(
            "It ends {}, because the disk is almost full. Make some room on it",
            in_minutes(minutes)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::film::{Kind, With};

    fn state(phase: Phase) -> State {
        let with = With {
            my_voice: true,
            ..With::default()
        };
        State {
            phase,
            ..State::new(Kind::Window, with, 3)
        }
    }

    fn note(about: Source, words: &str) -> Note {
        Note {
            about,
            words: words.into(),
        }
    }

    /// The words of the design, in the order in which they come.
    #[test]
    fn it_gets_ready_records_pauses_and_ends() {
        let mut sees = Sees::default();
        let now = Instant::now();
        let mut look = |phase, seconds| {
            let mut state = state(phase);
            state.length = Millis::of_seconds(seconds);
            sees.look(&state, now)
        };
        let ready = look(Phase::GetsReady(3), 0);
        assert_eq!((ready.mark, &*ready.time), (Mark::GetsReady, "3"));
        assert_eq!(ready.line, "Starts in a moment");
        let records = look(Phase::Records, 42);
        assert_eq!((records.mark, &*records.time), (Mark::Records, "0:42"));
        assert_eq!(records.line, "One window, with your voice");
        assert_eq!(records.spoken, "It records. One window, with your voice");
        let paused = look(Phase::Paused, 42);
        assert_eq!((paused.mark, &*paused.time), (Mark::Paused, "0:42"));
        assert_eq!(paused.spoken, "Paused. Nothing is recorded");
        let ends = look(Phase::Ends, 48);
        assert_eq!((ends.mark, &*ends.time), (Mark::Ends, "0:48"));
        let over = look(Phase::Over(openctrl_core::film::Over::Nothing(None)), 48);
        assert_eq!(over, ends, "the bar says what came of it");
        assert_eq!(look(Phase::GetsReady(300), 0).time, "5:00");
    }

    #[test]
    fn the_loudness_moves_on_and_rests_in_a_pause() {
        let mut sees = Sees::default();
        let now = Instant::now();
        let mut look = |phase, voice, computer| {
            let now_heard = State {
                voice,
                computer,
                ..state(phase)
            };
            sees.look(&now_heard, now).loudness
        };
        assert_eq!(look(Phase::Records, 0.0, 0.0), [2; 10], "silence");
        assert_eq!(look(Phase::Records, 1.0, 0.2)[9], 16);
        let before = look(Phase::Records, 0.0, 0.5);
        assert_eq!(before[7..], [2, 16, 9]);
        assert_eq!(look(Phase::Records, 0.02, 0.0)[9], 2, "a quiet room");
        assert_eq!(look(Phase::Records, 7.0, f32::NAN)[9], 16);
        assert_eq!(look(Phase::Paused, 0.0, 0.0), [2; 10]);
    }

    #[test]
    fn notes_come_one_at_a_time_and_the_newest_first() {
        let mut sees = Sees::default();
        let mut now = Instant::now();
        let mut state = state(Phase::Records);
        let words = |seen: Seen| seen.told.map(|told| told.words);
        assert_eq!(words(sees.look(&state, now)), None);
        state.notes.push(note(Source::Screen, "No new pictures"));
        state.notes.push(note(Source::Camera, "The camera is gone"));
        let seen = sees.look(&state, now);
        assert_eq!(seen.spoken, "The camera is gone");
        assert_eq!(words(seen).unwrap(), "The camera is gone");
        now += NOTE_STAYS / 2;
        // It is there again, so nobody has to read that it was not.
        state.notes.push(note(Source::Camera, "The camera is back"));
        assert_eq!(words(sees.look(&state, now)).unwrap(), "The camera is back");
        now += NOTE_STAYS / 2;
        assert!(words(sees.look(&state, now)).is_some(), "its own time");
        now += NOTE_STAYS / 2;
        assert_eq!(words(sees.look(&state, now)).unwrap(), "No new pictures");
        now += NOTE_STAYS;
        assert_eq!(words(sees.look(&state, now)), None);
        // The same thing once more is new again.
        state.notes.push(note(Source::Camera, "The camera is gone"));
        assert!(words(sees.look(&state, now)).is_some());
        state.phase = Phase::Ends;
        assert_eq!(words(sees.look(&state, now)), None);
    }

    /// Whoever says "remember this place" sees that it was heard, and then what stood there before.
    #[test]
    fn a_remembered_place_is_confirmed() {
        let mut sees = Sees::default();
        let mut now = Instant::now();
        let mut state = state(Phase::Records);
        let words = |seen: Seen| seen.told.map(|told| told.words);
        state.notes.push(note(Source::Camera, "The camera is gone"));
        sees.look(&state, now);
        for place in 1..3 {
            state.marks = place;
            let seen = sees.look(&state, now);
            assert!(seen.spoken.contains(&place.to_string()));
            assert_eq!(words(seen), Some(format!("Place {place} is remembered")));
        }
        now += MARK_STAYS;
        assert_eq!(words(sees.look(&state, now)).unwrap(), "The camera is gone");
    }

    /// Below a note, and as long as it is true. A guess about the disk in the first seconds would only worry people.
    #[test]
    fn a_warning_stays_and_is_spoken_once() {
        let mut sees = Sees::default();
        let mut now = Instant::now();
        let mut state = state(Phase::Records);
        state.minutes_left = Some(4);
        assert_eq!(sees.look(&state, now).told, None);
        state.minutes_left = None;
        state.length = Millis::of_seconds(50 * 60);
        let seen = sees.look(&state, now);
        let told = seen.told.unwrap();
        assert!(told.is_warning);
        assert!(told.words.starts_with("It ends in 10 minutes"));
        assert_eq!(seen.spoken, told.words);
        state
            .notes
            .push(note(Source::Voice, "The microphone is gone"));
        assert!(!sees.look(&state, now).told.unwrap().is_warning);
        now += NOTE_STAYS;
        state.length = Millis::of_seconds(59 * 60);
        let seen = sees.look(&state, now);
        assert!(seen.told.unwrap().words.starts_with("It ends in 1 minute,"));
        assert_eq!(seen.spoken, "The microphone is gone", "not every minute");
        state.length = Millis::of_seconds(60);
        (state.phase, state.paused) = (Phase::Paused, Millis::of_seconds(55 * 60));
        let pause = sees.look(&state, now).told.unwrap().words;
        assert!(pause.contains("5 minutes") && pause.contains("go on"));
        (state.phase, state.paused) = (Phase::Records, Millis(0));
        assert_eq!(sees.look(&state, now).told, None, "it goes on");
        state.minutes_left = Some(0);
        let full = sees.look(&state, now).told.unwrap().words;
        assert!(full.contains("less than a minute") && full.contains("disk"));
    }
}
