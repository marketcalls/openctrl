//! How a person cut a recording. Only data: `openctrl-picture` changes it by orders and draws what it says, and the desktop crates
//! play and save with it. The recording itself stays as it was, so everything can be changed again.

use super::cut::{By, Cut, CutKind};
use super::folder::TextFile;
use super::hidden::Hidden;
use super::unknown::{List, Unclear, can_be_ignored};
use super::{Cuts, Millis, Part, Recorded, Track};
use crate::editor::Corner;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::ops::Range;
use std::time::Duration;

/// All times are those of the recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Changes {
    /// Nothing before it is in the video.
    pub start: Millis,
    /// Nothing after it is in the video. Nothing for the end of the recording.
    pub end: Option<Millis>,
    /// From left to right, also those that were brought back. They can lie over each other.
    pub cuts: List<Cut>,
    pub voice: Loudness,
    pub computer: Loudness,
    pub camera: Camera,
    /// Whether the pointer and the clicks are drawn in.
    pub pointer: bool,
    /// In the order in which they were made.
    pub hidden: List<Hidden>,
    pub next_id: NextId,
    /// What a newer version wrote, each with its whole way, such as "camera.turned".
    #[serde(skip)]
    pub unknown: Map<String, Value>,
}

/// The id of the next cut or hidden area. It only goes up, so what somebody was told about number 7 is never true for something else.
/// It says nothing about the video, so two videos that differ only in this are the same.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NextId(pub u64);

impl PartialEq for NextId {
    fn eq(&self, _: &NextId) -> bool {
        true
    }
}

/// Of one sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Loudness {
    /// 100 is as it was recorded.
    pub percent: u16,
    /// Without it nothing is heard, and the number stays for later.
    pub is_on: bool,
}

impl Loudness {
    /// Louder than this, and everything would be at its limit.
    pub const MOST: u16 = 400;

    /// What every sample is multiplied with.
    pub fn factor(self) -> f32 {
        match self.is_on {
            true => f32::from(self.percent.min(Loudness::MOST)) / 100.0,
            false => 0.0,
        }
    }
}

impl Default for Loudness {
    fn default() -> Loudness {
        Loudness {
            percent: 100,
            is_on: true,
        }
    }
}

/// The picture of the camera in the finished video. Only of use if the camera was recorded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Camera {
    pub is_on: bool,
    pub corner: Corner,
    pub size: CameraSize,
    pub form: CameraForm,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraSize {
    #[default]
    Small,
    Medium,
    Big,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraForm {
    #[default]
    Round,
    /// With round corners, and as wide as the camera shows it.
    Box,
}

impl CameraSize {
    /// One step further, or the same if there is none.
    pub fn bigger(self) -> CameraSize {
        match self {
            CameraSize::Small => CameraSize::Medium,
            CameraSize::Medium | CameraSize::Big => CameraSize::Big,
        }
    }

    pub fn smaller(self) -> CameraSize {
        match self {
            CameraSize::Small | CameraSize::Medium => CameraSize::Small,
            CameraSize::Big => CameraSize::Medium,
        }
    }
}

impl Default for Camera {
    /// As the design shows it.
    fn default() -> Camera {
        Camera {
            is_on: true,
            corner: Corner::TopRight,
            size: CameraSize::Small,
            form: CameraForm::Round,
        }
    }
}

impl Default for Changes {
    fn default() -> Changes {
        Changes {
            start: Millis(0),
            end: None,
            cuts: List::default(),
            voice: Loudness::default(),
            computer: Loudness::default(),
            camera: Camera::default(),
            pointer: true,
            hidden: List::default(),
            next_id: NextId(1),
            unknown: Map::new(),
        }
    }
}

impl TextFile for Changes {
    const VERSION: u32 = 1;

    fn unknown(&self) -> &Map<String, Value> {
        &self.unknown
    }

    fn keep_unknown(&mut self, unknown: Map<String, Value>) {
        self.unknown = unknown;
    }

    /// Whoever wrote it may have had another order in mind, or have given out ids without counting them here.
    fn put_right(&mut self) {
        for cut in &mut **self.cuts {
            cut.part = Part::between(cut.part.from, cut.part.to);
        }
        for hidden in &mut **self.hidden {
            hidden.during = Part::between(hidden.during.from, hidden.during.to);
            hidden.places.sort_by_key(|it| it.at);
        }
        self.sort_cuts();
        let unread = self.cuts.unknown().iter().chain(self.hidden.unknown());
        let unread = unread.filter_map(|it| it.get("id")?.as_u64());
        let ids = self.cuts.iter().map(|it| it.id);
        let ids = ids.chain(self.hidden.iter().map(|it| it.id)).chain(unread);
        if let Some(last) = ids.max() {
            self.next_id.0 = self.next_id.0.max(last.saturating_add(1));
        }
    }
}

impl Changes {
    /// What one sees when a recording is opened for the first time: all of it, without the sentences to openctrl.
    pub fn first(recorded: &Recorded) -> Changes {
        let mut changes = Changes::default();
        for command in recorded.own_commands.iter() {
            changes.add_cut(*command, By::Openctrl, CutKind::OwnCommand);
        }
        changes
    }

    /// Given to one thing only, also after that is gone again.
    pub fn new_id(&mut self) -> u64 {
        let id = self.next_id.0;
        self.next_id.0 = id.saturating_add(1);
        id
    }

    /// Takes over what a newer version wrote there.
    pub fn keep_unknown_of(&mut self, other: &Changes) {
        self.unknown.clone_from(&other.unknown);
        self.cuts.keep_unknown_of(&other.cuts);
        self.hidden.keep_unknown_of(&other.hidden);
    }

    /// Whether a file, a copy or a small picture may be made of it: only if this version knows everything that is hidden.
    pub fn understood(&self, recorded: &Recorded) -> Result<(), Unclear> {
        let cuts = self.cuts.iter().map(|it| &it.unknown);
        let hidden = self.hidden.iter().map(|it| &it.unknown);
        let mut all = [&self.unknown, &recorded.unknown]
            .into_iter()
            .chain(cuts)
            .chain(hidden);
        let is_read = [
            self.cuts.unknown(),
            self.hidden.unknown(),
            recorded.own_commands.unknown(),
            recorded.pauses.unknown(),
            recorded.marks.unknown(),
        ]
        .iter()
        .all(|it| it.is_empty());
        match is_read && all.all(can_be_ignored) {
            true => Ok(()),
            false => Err(Unclear),
        }
    }

    /// Everything that is not in the video, also before its start and after its end. This is what a player wants. The parts can lie
    /// over each other.
    pub fn left_out(&self, recorded: &Recorded) -> Vec<Range<Duration>> {
        let length = recorded.length;
        let start = Part {
            from: Millis(0),
            to: self.start,
        };
        let end = Part {
            from: self.end.unwrap_or(length),
            to: length,
        };
        let all = self.cuts.out().chain([start, end]);
        let all = all.filter(|it| !it.is_empty());
        all.map(|it| it.from.into()..it.to.into()).collect()
    }

    /// What is left, and how the time of the finished video fits to that of the recording.
    pub fn cuts(&self, recorded: &Recorded) -> Cuts {
        Cuts::new(recorded.length.into(), &self.left_out(recorded))
    }

    pub fn loudness(&self, track: Track) -> Loudness {
        match track {
            Track::Voice => self.voice,
            Track::Computer => self.computer,
        }
    }

    pub fn loudness_mut(&mut self, track: Track) -> &mut Loudness {
        match track {
            Track::Voice => &mut self.voice,
            Track::Computer => &mut self.computer,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn part(from: u64, to: u64) -> Part {
        Part {
            from: Millis(from),
            to: Millis(to),
        }
    }

    #[test]
    fn the_finished_video_is_shorter_by_what_is_left_out() {
        let recorded = Recorded {
            length: Millis(48_000),
            own_commands: vec![part(47_000, 48_000)].into(),
            ..Recorded::default()
        };
        let mut changes = Changes::first(&recorded);
        let stop = changes.cut(1).unwrap();
        assert_eq!((stop.part, &stop.by), (part(47_000, 48_000), &By::Openctrl));
        // Side by side and over each other, they count once.
        for (from, to) in [(12_000, 15_000), (14_000, 17_000), (17_000, 18_000)] {
            changes.cut_out(part(from, to));
        }
        changes.start = Millis(2_000);
        changes.end = Some(Millis(40_000));
        let cuts = changes.cuts(&recorded);
        assert_eq!(cuts.length(), Duration::from_secs(32));
        assert_eq!(cuts.parts().len(), 2);
        assert_eq!(cuts.in_file(Duration::ZERO), Duration::from_secs(2));
        assert_eq!(
            cuts.seen_at(Duration::from_secs(20)),
            Duration::from_secs(12)
        );
        changes.end = Some(Millis(90_000));
        assert_eq!(changes.cuts(&recorded).length(), Duration::from_secs(39));
    }

    #[test]
    fn a_sound_that_is_off_keeps_its_loudness() {
        let mut changes = Changes::default();
        changes.loudness_mut(Track::Computer).percent = 40;
        assert_eq!(changes.loudness(Track::Computer).factor(), 0.4);
        changes.computer.is_on = false;
        assert_eq!(changes.loudness(Track::Computer).factor(), 0.0);
        assert_eq!(changes.computer.percent, 40);
        assert_eq!(changes.loudness(Track::Voice).factor(), 1.0);
    }

    /// In a file that somebody else wrote, an id can be higher than the number that comes next.
    #[test]
    fn no_id_is_given_twice() {
        let mut changes: Changes = serde_json::from_value(json!({
            "cuts": [
                { "id": 9, "part": { "from": 8, "to": 5 }, "state": "out", "by": "person", "kind": "said" },
                { "id": 4, "part": { "from": 1, "to": 2 }, "state": "out", "by": "a robot", "kind": "pause" },
                { "id": 30, "part": "the middle" },
            ],
            "hidden": [{ "id": 12, "during": { "from": 1, "to": 2 }, "places": [] }],
            "next_id": 3,
        }))
        .unwrap();
        changes.put_right();
        assert_eq!(changes.cut(1).unwrap().kind, CutKind::Other("pause".into()));
        assert_eq!(changes.cut(2).unwrap().part, part(5, 8));
        assert_eq!(changes.new_id(), 31);
        assert_eq!(changes.new_id(), 32);
        changes.put_right();
        assert_eq!(changes.new_id(), 33);
    }

    #[test]
    fn what_nobody_here_understands_is_not_passed_on() {
        let read = |it: Value| {
            let mut changes: Changes = serde_json::from_value(it.clone()).unwrap();
            let known = serde_json::to_value(&changes).unwrap();
            let (written, known) = (it.as_object().unwrap(), known.as_object().unwrap());
            changes.unknown = super::super::unknown::left_over(written, known);
            changes
        };
        let cut = |more: Value| {
            let mut cut = json!({ "id": 1, "part": { "from": 1, "to": 2 }, "state": "out", "by": "ai", "kind": "pause" });
            let more = more.as_object().unwrap().clone();
            cut.as_object_mut().unwrap().extend(more);
            json!({ "cuts": [cut] })
        };
        let recorded = Recorded::default();
        for it in [
            json!({}),
            // Another reason for a cut is still a cut.
            cut(json!({})),
            cut(json!({ "why": "silence", "may_be_ignored": ["why"] })),
            json!({ "words": [1], "may_be_ignored": ["words"] }),
        ] {
            assert_eq!(read(it.clone()).understood(&recorded), Ok(()), "{it}");
        }
        for it in [
            cut(json!({ "state": "only its sound" })),
            cut(json!({ "track": "voice" })),
            json!({ "cuts": [[1, 2]] }),
            json!({ "hidden": [{ "id": 1, "word": "Price" }] }),
            json!({ "silent": [1, 2] }),
            json!({ "voice": { "percent": 100, "is_on": true, "silent": [1, 2] } }),
        ] {
            assert_eq!(read(it.clone()).understood(&recorded), Err(Unclear), "{it}");
        }
        let recorded = Recorded {
            unknown: json!({ "secret": [3, 4] }).as_object().unwrap().clone(),
            ..Recorded::default()
        };
        let why = Changes::default().understood(&recorded).unwrap_err();
        assert!(why.to_string().contains("Update openctrl"));
    }
}
