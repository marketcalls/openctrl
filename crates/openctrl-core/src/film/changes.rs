//! How a person cut a recording. Only data: `openctrl-picture` changes it by orders and draws what it says, and the desktop crates
//! play and save with it. The recording itself stays as it was, so everything can be changed again.

use super::folder::VERSION;
use super::{Cuts, Millis, Part, Recorded, Track};
use crate::editor::{Area, Corner};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::ops::Range;
use std::time::Duration;

/// All times are those of the recording.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Changes {
    pub version: u32,
    /// Nothing before it is in the video.
    pub start: Millis,
    /// Nothing after it is in the video. Nothing for the end of the recording.
    pub end: Option<Millis>,
    /// In the order of time, and none touches another one. [`Changes::cut_out`] and [`Changes::bring_back`] keep it so.
    pub cuts: Vec<Part>,
    /// The sentences to openctrl that are left out. By themselves, because they come back by themselves: a cut of the person that lies
    /// over one of them stays a cut.
    pub own_commands: Vec<Part>,
    pub voice: Loudness,
    pub computer: Loudness,
    pub camera: Camera,
    /// Whether the pointer and the clicks are drawn in.
    pub pointer: bool,
    pub hidden: Vec<Hidden>,
    /// What a newer version wrote.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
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

/// An area that is black for a time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hidden {
    /// In pixels of the recording.
    pub area: Area,
    pub during: Part,
}

impl Default for Changes {
    fn default() -> Changes {
        Changes {
            version: VERSION,
            start: Millis(0),
            end: None,
            cuts: Vec::new(),
            own_commands: Vec::new(),
            voice: Loudness::default(),
            computer: Loudness::default(),
            camera: Camera::default(),
            pointer: true,
            hidden: Vec::new(),
            unknown: Map::new(),
        }
    }
}

impl Changes {
    /// What one sees when a recording is opened for the first time: all of it, without the sentences to openctrl.
    pub fn first(recorded: &Recorded) -> Changes {
        Changes {
            own_commands: recorded.own_commands.clone(),
            ..Changes::default()
        }
    }

    /// Takes this out as well.
    pub fn cut_out(&mut self, part: Part) {
        if part.is_empty() {
            return;
        }
        let touches = |it: &Part| it.from <= part.to && part.from <= it.to;
        let (touched, mut apart): (Vec<Part>, Vec<Part>) =
            self.cuts.iter().partition(|it| touches(it));
        let all = touched.into_iter().fold(part, |all, it| Part {
            from: all.from.min(it.from),
            to: all.to.max(it.to),
        });
        apart.push(all);
        apart.sort_by_key(|it| it.from);
        self.cuts = apart;
    }

    /// Nothing of this is cut out any more, also no sentence to openctrl. What was trimmed at the start and at the end stays away.
    pub fn bring_back(&mut self, part: Part) {
        self.take_back_cut(part);
        self.own_commands = without(&self.own_commands, part);
    }

    /// Takes back a cut of the person. Sentences to openctrl in it stay left out.
    pub fn take_back_cut(&mut self, part: Part) {
        self.cuts = without(&self.cuts, part);
    }

    /// What of this part no cut of the person has taken out yet.
    pub fn not_cut_yet(&self, part: Part) -> Vec<Part> {
        let left = self
            .cuts
            .iter()
            .fold(vec![part], |left, cut| without(&left, *cut));
        left.into_iter().filter(|it| !it.is_empty()).collect()
    }

    /// Everything that is not in the video, also before its start and after its end. This is what a player wants.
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
        let all = self.cuts.iter().chain(&self.own_commands);
        let all = all.copied().chain([start, end]);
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

    /// The areas that are black at this moment.
    pub fn hidden_at(&self, time: Millis) -> impl Iterator<Item = &Area> {
        let hidden = self.hidden.iter().filter(move |it| it.during.has(time));
        hidden.map(|it| &it.area)
    }
}

/// What is left of these when this one is taken out of them.
fn without(parts: &[Part], out: Part) -> Vec<Part> {
    if out.is_empty() {
        return parts.to_vec();
    }
    let around = |it: &Part| {
        let before = Part {
            from: it.from,
            to: it.to.min(out.from),
        };
        let after = Part {
            from: it.from.max(out.to),
            to: it.to,
        };
        [before, after].into_iter().filter(|it| !it.is_empty())
    };
    parts.iter().flat_map(around).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(from: u64, to: u64) -> Part {
        Part {
            from: Millis(from),
            to: Millis(to),
        }
    }

    #[test]
    fn cuts_stay_in_order_and_become_one_if_they_touch() {
        let mut changes = Changes::default();
        for (from, to) in [(50, 60), (10, 20), (20, 25), (55, 70), (30, 30)] {
            changes.cut_out(part(from, to));
        }
        assert_eq!(changes.cuts, [part(10, 25), part(50, 70)]);
        changes.cut_out(part(0, 100));
        assert_eq!(changes.cuts, [part(0, 100)]);
    }

    #[test]
    fn only_what_was_asked_for_comes_back() {
        let mut changes = Changes::default();
        changes.cut_out(part(10, 40));
        changes.cut_out(part(50, 60));
        changes.bring_back(part(20, 30));
        assert_eq!(changes.cuts, [part(10, 20), part(30, 40), part(50, 60)]);
        changes.bring_back(part(0, 55));
        assert_eq!(changes.cuts, [part(55, 60)]);
    }

    /// "Pause" from 20 to 30 lies in something that the person cut out.
    #[test]
    fn a_sentence_to_openctrl_comes_back_by_itself() {
        let mut changes = Changes {
            own_commands: vec![part(20, 30), part(70, 80)],
            ..Changes::default()
        };
        assert_eq!(changes.not_cut_yet(part(10, 40)), [part(10, 40)]);
        changes.cut_out(part(10, 40));
        assert_eq!(changes.not_cut_yet(part(15, 25)), []);
        assert_eq!(
            changes.not_cut_yet(part(0, 50)),
            [part(0, 10), part(40, 50)]
        );
        changes.take_back_cut(part(10, 40));
        assert_eq!(changes.cuts, []);
        assert_eq!(changes.own_commands.len(), 2);
        changes.bring_back(part(25, 75));
        assert_eq!(changes.own_commands, [part(20, 25), part(75, 80)]);
    }

    #[test]
    fn the_finished_video_is_shorter_by_what_is_left_out() {
        let recorded = Recorded {
            length: Millis(48_000),
            own_commands: vec![part(47_000, 48_000)],
            ..Recorded::default()
        };
        let mut changes = Changes::first(&recorded);
        assert_eq!(changes.own_commands, [part(47_000, 48_000)]);
        changes.cut_out(part(12_000, 18_000));
        changes.start = Millis(2_000);
        changes.end = Some(Millis(40_000));
        let cuts = changes.cuts(&recorded);
        assert_eq!(cuts.length(), Duration::from_secs(32));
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
}
