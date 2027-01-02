//! A recording from its countdown to its end: when it runs, when it pauses, what the person marked, and which sentences belong to
//! openctrl and not in the video. Knows no clock and no disk, so whoever asks says what time it is.

use super::{
    During, End, LEFT_ALONE, LONGEST_PAUSE, Millis, Part, Pause, Phase, Piece, Timeline, has_to_end,
};
use std::time::Duration;

/// All times are those of one clock that never stops, also not in a pause.
#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    /// The end of the countdown.
    begins: Duration,
    timeline: Timeline,
    own_commands: Vec<Part>,
    marks: Vec<Millis>,
    is_unwanted: bool,
    /// Why and when.
    end: Option<(End, Duration)>,
}

impl Course {
    pub fn new(begins: Duration) -> Course {
        Course {
            begins,
            timeline: Timeline::default(),
            own_commands: Vec::new(),
            marks: Vec::new(),
            is_unwanted: false,
            end: None,
        }
    }

    /// Never [`Phase::Over`], because that depends on the files.
    pub fn phase(&self, now: Duration) -> Phase {
        match () {
            () if self.end.is_some() => Phase::Ends,
            () if !self.timeline.has_begun() => {
                let left = self.begins.saturating_sub(now).as_millis();
                Phase::GetsReady(u32::try_from(left.div_ceil(1_000)).unwrap_or(u32::MAX))
            }
            () if self.timeline.is_paused() => Phase::Paused,
            () => Phase::Records,
        }
    }

    /// Begins if the countdown is over. Like everything here that says yes or no, it says whether anything is different now.
    pub fn begin(&mut self, now: Duration) -> bool {
        let begins = now >= self.begins && matches!(self.phase(now), Phase::GetsReady(_));
        if begins {
            self.timeline.go_on(now);
        }
        begins
    }

    /// From this moment on nothing is recorded, until [`go_on`](Course::go_on).
    pub fn pause(&mut self, now: Duration) -> bool {
        let runs = self.phase(now) == Phase::Records;
        if runs {
            self.timeline.pause(now);
        }
        runs
    }

    pub fn go_on(&mut self, now: Duration) -> bool {
        let is_paused = self.phase(now) == Phase::Paused;
        if is_paused {
            self.timeline.go_on(now);
        }
        is_paused
    }

    /// Nothing that happens from now on is in it. Only the first reason counts.
    pub fn end(&mut self, why: End, now: Duration) -> bool {
        let is_new = self.end.is_none();
        if is_new {
            self.end = Some((why, now));
            self.timeline.end(now);
        }
        is_new
    }

    /// Ends it, and the person wants nothing of it. Also a moment after it has ended.
    pub fn throw_away(&mut self, now: Duration) -> bool {
        let is_new = !self.is_unwanted;
        self.is_unwanted = true;
        self.end(End::Stopped, now) || is_new
    }

    /// Notes this place, for "cut out everything up to the second mark".
    pub fn mark(&mut self, at: Duration) -> bool {
        let runs = self.phase(at) == Phase::Records;
        if runs {
            self.marks.push(self.timeline.nearest(at).into());
        }
        runs
    }

    /// What the person said from `from` to `to`, and what was understood `now`. A sentence that changes nothing, such as "go on" while it
    /// records, was said in the video and not to openctrl, so it stays there.
    pub fn said(&mut self, what: During, from: Duration, to: Duration, now: Duration) -> bool {
        // Nothing is recorded after the others, so the moment that openctrl needed to understand them goes as well. After "remember this
        // place" the person speaks on.
        let to = if what == During::Mark { to } else { now };
        let before = self.timeline.part(from, to);
        let changes = match what {
            During::Pause => self.pause(now),
            During::GoOn => self.go_on(now),
            During::Stop => self.end(End::Stopped, now),
            During::ThrowAway => self.throw_away(now),
            // The place that they mean is where they begin to speak, and the sentence after it is cut out.
            During::Mark => {
                self.phase(now) == Phase::Records && {
                    self.marks.push(before.from);
                    true
                }
            }
        };
        if changes {
            self.note_command(before);
        }
        changes
    }

    /// This was said to openctrl and does not belong in the video. It is cut out when the video is opened, and one word brings it
    /// back. Also a moment after the end, because it takes that long to understand a sentence. False if nothing of it was recorded.
    pub fn own_command(&mut self, from: Duration, to: Duration) -> bool {
        self.note_command(self.timeline.part(from, to))
    }

    fn note_command(&mut self, part: Part) -> bool {
        if !part.is_empty() {
            self.own_commands.push(part);
        }
        !part.is_empty()
    }

    /// Ends it after an hour, also after an hour in one pause, or if the disk is almost full. `room` is what the disk has left, or
    /// nothing if nobody knows.
    pub fn end_in_time(&mut self, now: Duration, room: Option<u64>) -> bool {
        let is_forgotten = self.rests(now) >= LONGEST_PAUSE;
        let why = has_to_end(self.length(now), room).or(is_forgotten.then_some(End::Forgotten));
        why.is_some_and(|why| self.end(why, now))
    }

    /// How long the pause lasts that is not over yet.
    pub fn rests(&self, now: Duration) -> Duration {
        self.timeline.rests(now)
    }

    /// Nobody seems to be there any more. See [`LEFT_ALONE`].
    pub fn is_left_alone(&self, now: Duration) -> bool {
        self.rests(now) >= LEFT_ALONE
    }

    pub fn has_begun(&self) -> bool {
        self.timeline.has_begun()
    }

    pub fn ended(&self) -> Option<(End, Duration)> {
        self.end
    }

    pub fn is_unwanted(&self) -> bool {
        self.is_unwanted
    }

    /// How long the recording is now, without its pauses.
    pub fn length(&self, now: Duration) -> Duration {
        self.timeline.length(now)
    }

    /// Where in the recording that begins which is recorded now: at its beginning, or after the last pause. Nothing if nothing is
    /// recorded now.
    pub fn since(&self) -> Option<Millis> {
        let runs = self.timeline.has_begun() && !self.timeline.is_paused();
        runs.then(|| self.pauses().last().map_or(Millis(0), |it| it.at))
    }

    /// Where this moment is in the recording. Nothing if it was not recorded.
    pub fn recorded(&self, moment: Duration) -> Option<Duration> {
        self.timeline.recorded(moment)
    }

    /// Which pieces of something that went on for a while are in the recording.
    pub fn pieces(&self, from: Duration, to: Duration) -> Vec<Piece> {
        self.timeline.pieces(from, to)
    }

    /// Those that are over.
    pub fn pauses(&self) -> Vec<Pause> {
        self.timeline.pauses()
    }

    pub fn own_commands(&self) -> &[Part] {
        &self.own_commands
    }

    pub fn marks(&self) -> &[Millis] {
        &self.marks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::{LONGEST, RESERVE};

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    /// Counts down three seconds.
    fn begun() -> Course {
        let mut course = Course::new(MILLI(3_000));
        assert!(course.begin(MILLI(3_000)));
        course
    }

    fn part(from: u64, to: u64) -> Part {
        Part::between(Millis(from), Millis(to))
    }

    #[test]
    fn it_counts_down_records_pauses_and_ends() {
        let mut course = Course::new(MILLI(3_000));
        for (now, seconds) in [(0, 3), (1, 3), (1_001, 2), (2_999, 1), (3_000, 0)] {
            assert_eq!(course.phase(MILLI(now)), Phase::GetsReady(seconds), "{now}");
        }
        assert!(!course.begin(MILLI(2_999)), "not yet");
        assert!(!course.pause(MILLI(2_999)) && !course.mark(MILLI(2_999)));
        assert!(course.begin(MILLI(3_010)));
        assert!(!course.begin(MILLI(3_020)), "only once");
        assert_eq!(course.since(), Some(Millis(0)));
        assert_eq!(course.phase(MILLI(4_000)), Phase::Records);
        assert!(course.pause(MILLI(5_010)) && !course.pause(MILLI(5_020)));
        assert_eq!(course.phase(MILLI(6_000)), Phase::Paused);
        assert_eq!(course.length(MILLI(9_000)), MILLI(2_000));
        assert_eq!(course.since(), None);
        assert!(!course.mark(MILLI(6_000)), "there is nothing to mark");
        assert!(course.go_on(MILLI(10_010)) && !course.go_on(MILLI(10_020)));
        assert_eq!(course.since(), Some(Millis(2_000)));
        assert!(course.mark(MILLI(10_510)));
        assert!(course.end(End::Gone, MILLI(11_010)));
        assert!(!course.end(End::Stopped, MILLI(12_000)));
        assert_eq!(course.ended(), Some((End::Gone, MILLI(11_010))));
        assert_eq!(course.phase(MILLI(12_000)), Phase::Ends);
        assert_eq!(course.length(MILLI(12_000)), MILLI(3_000));
        assert_eq!(course.since(), None);
        assert_eq!(course.marks(), [Millis(2_500)]);
        assert!(!course.go_on(MILLI(12_000)) && !course.begin(MILLI(12_000)));
    }

    /// Nobody finds a second of something that they stopped before it began.
    #[test]
    fn what_is_stopped_in_the_countdown_never_begins() {
        let mut course = Course::new(MILLI(3_000));
        assert!(course.said(During::Stop, MILLI(500), MILLI(1_000), MILLI(1_000)));
        assert!(!course.begin(MILLI(4_000)) && !course.has_begun());
        assert_eq!(course.length(MILLI(9_000)), Duration::ZERO);
        assert!(course.own_commands().is_empty());
    }

    /// "Pause" from 5 s to 6 s, "go on" in the pause, and "stop" from 14 s on, all by the clock. Each but the first was understood a
    /// moment after its end.
    #[test]
    fn what_was_said_to_openctrl_is_noted_from_its_first_sound_on() {
        let mut course = begun();
        assert!(course.said(During::Pause, MILLI(5_000), MILLI(6_000), MILLI(6_000)));
        assert!(course.said(During::GoOn, MILLI(8_000), MILLI(9_000), MILLI(9_000)));
        assert!(
            !course.said(During::GoOn, MILLI(10_000), MILLI(11_000), MILLI(11_000)),
            "it goes on already, so this is a part of the video"
        );
        assert!(course.said(During::Mark, MILLI(12_000), MILLI(13_000), MILLI(13_400)));
        assert!(course.said(During::Stop, MILLI(14_000), MILLI(14_500), MILLI(15_000)));
        assert!(!course.said(During::Stop, MILLI(15_500), MILLI(16_000), MILLI(16_000)));
        // The recording is 9 s long: from 3 s to 6 s, and from 9 s to 15 s.
        assert_eq!(course.length(MILLI(99_000)), MILLI(9_000));
        assert_eq!(
            course.own_commands(),
            [part(2_000, 3_000), part(6_000, 7_000), part(8_000, 9_000)]
        );
        assert_eq!(course.marks(), [Millis(6_000)]);
        assert!(!course.is_unwanted());
    }

    /// Begun before the pause, and understood in it.
    #[test]
    fn a_sentence_across_a_pause_counts_only_where_it_was_recorded() {
        let mut course = begun();
        course.pause(MILLI(5_000));
        assert!(course.said(During::GoOn, MILLI(4_500), MILLI(6_000), MILLI(6_000)));
        assert!(!course.own_command(MILLI(1_000), MILLI(2_000)));
        assert_eq!(course.own_commands(), [part(1_500, 2_000)]);
        // Begun before the end, and understood after it.
        course.end(End::Gone, MILLI(8_000));
        assert!(course.own_command(MILLI(7_000), MILLI(9_000)));
        assert!(!course.own_command(MILLI(8_100), MILLI(9_000)));
        assert_eq!(course.own_commands()[1], part(3_000, 4_000));
    }

    #[test]
    fn it_can_be_thrown_away_also_after_its_end() {
        let mut course = begun();
        assert!(course.end(End::TimeUp, MILLI(4_000)));
        assert!(course.throw_away(MILLI(4_500)) && !course.throw_away(MILLI(5_000)));
        assert!(course.is_unwanted());
        assert_eq!(course.ended(), Some((End::TimeUp, MILLI(4_000))));
        let mut course = begun();
        assert!(course.said(During::ThrowAway, MILLI(4_000), MILLI(5_000), MILLI(5_000)));
        assert!(course.is_unwanted() && course.ended().is_some());
    }

    /// The microphone would listen and the computer would never lock itself until somebody finds it the next day.
    #[test]
    fn a_pause_that_was_forgotten_ends_it() {
        let mut course = begun();
        course.pause(MILLI(5_000));
        let hour = LONGEST_PAUSE + MILLI(5_000);
        for (now, is_left_alone) in [
            (MILLI(4_000), false),
            (MILLI(5_001), false),
            (MILLI(5_000) + LEFT_ALONE, true),
            (hour - MILLI(1), true),
        ] {
            assert!(!course.end_in_time(now, Some(RESERVE * 9)));
            assert_eq!(course.is_left_alone(now), is_left_alone, "{now:?}");
        }
        assert!(course.end_in_time(hour, Some(RESERVE * 9)));
        assert_eq!(course.ended(), Some((End::Forgotten, hour)));
        assert!(!course.is_left_alone(hour), "it is over");
        assert_eq!(course.length(hour), MILLI(2_000), "and that is kept");
    }

    #[test]
    fn it_ends_by_itself_after_an_hour_without_its_pauses() {
        let mut course = begun();
        let hour = LONGEST + MILLI(3_000);
        course.pause(MILLI(4_000));
        course.go_on(MILLI(10_000));
        assert!(!course.end_in_time(hour, Some(RESERVE * 9)));
        assert!(course.end_in_time(hour + MILLI(6_000), None));
        assert_eq!(course.ended().map(|it| it.0), Some(End::TimeUp));
        let mut course = begun();
        assert!(course.end_in_time(MILLI(4_000), Some(RESERVE)));
        assert!(!course.end_in_time(MILLI(4_050), Some(RESERVE)), "once");
        assert_eq!(course.ended().map(|it| it.0), Some(End::NoRoom));
    }
}
