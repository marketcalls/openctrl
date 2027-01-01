//! The list of cuts. Every cut stays in it as it was made, also if another one lies over it or if it was brought back. Only
//! [`Changes::left_out`] makes one thing of them, for playing and saving.

use super::unknown::List;
use super::{Changes, Millis, Part};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A part that was cut out. If it is out, its picture and every sound of it are not in the video, whoever made it and why.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    /// Given once in this video and never again, see [`Changes::new_id`].
    pub id: u64,
    pub part: Part,
    pub state: CutState,
    pub by: By,
    pub kind: CutKind,
    /// What a newer version wrote.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

/// Anything else would mean something that this version does not know, so such a cut cannot be read here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutState {
    /// Not in the video.
    Out,
    /// Brought back. It stays in the list, so the numbers of the others stay, and it can go out again.
    Back,
}

/// Who changed something.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    Person,
    /// By itself.
    Openctrl,
    Ai,
    /// As a newer version calls it. It changes nothing about what the cut does.
    #[serde(untagged)]
    Other(String),
}

/// Why it was cut out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutKind {
    /// Somebody said this part, or chose it.
    Said,
    /// A sentence to openctrl itself, such as "stop".
    OwnCommand,
    /// As a newer version calls it. It changes nothing about what the cut does.
    #[serde(untagged)]
    Other(String),
}

impl Cut {
    pub fn is_out(&self) -> bool {
        self.state == CutState::Out
    }

    pub fn is_own_command(&self) -> bool {
        self.kind == CutKind::OwnCommand
    }
}

impl Changes {
    /// Cuts this out because the person said so.
    pub fn cut_out(&mut self, part: Part) {
        self.add_cut(part, By::Person, CutKind::Said);
    }

    /// Puts a cut into the list and gives back its id. An empty one is none.
    pub fn add_cut(&mut self, part: Part, by: By, kind: CutKind) -> Option<u64> {
        if part.is_empty() {
            return None;
        }
        // Who cuts out again what came back does not see the same place twice in the list.
        let is_again =
            |it: &Cut| !it.is_out() && it.part == part && it.kind == kind && it.unknown.is_empty();
        self.cuts.retain(|it| !is_again(it));
        let id = self.new_id();
        self.cuts.push(Cut {
            id,
            part,
            state: CutState::Out,
            by,
            kind,
            unknown: Map::new(),
        });
        self.sort_cuts();
        Some(id)
    }

    /// From left to right. This is the order in which they are counted.
    pub(super) fn sort_cuts(&mut self) {
        self.cuts
            .sort_by_key(|it| (it.part.from, it.part.to, it.id));
    }

    /// By its number: from left to right, from 1, and all of them count.
    pub fn cut(&self, number: usize) -> Option<&Cut> {
        self.cuts.get(number.checked_sub(1)?)
    }

    /// Its number, if it is still in the list.
    pub fn number_of(&self, id: u64) -> Option<usize> {
        let place = self.cuts.iter().position(|it| it.id == id)?;
        Some(place + 1)
    }

    /// Brings back this one, or cuts it out again. Others that lie over it stay as they are.
    pub fn set_cut(&mut self, id: u64, state: CutState) {
        if let Some(cut) = self.cuts.iter_mut().find(|it| it.id == id) {
            cut.state = state;
        }
    }

    /// Nothing of this part is cut out any more, also no sentence to openctrl. What was trimmed at the start and at the end stays away.
    /// A cut that reaches beyond it falls into pieces, and each is a new one. For those that stay out, this tells which id became which.
    pub fn bring_back(&mut self, part: Part) -> Vec<(u64, u64)> {
        let mut became = Vec::new();
        for cut in std::mem::take(&mut *self.cuts) {
            let inside = cut.part.shared_with(&part);
            if !cut.is_out() || inside.is_empty() {
                self.cuts.push(cut);
                continue;
            }
            if inside == cut.part {
                let state = CutState::Back;
                self.cuts.push(Cut { state, ..cut });
                continue;
            }
            let all = [
                (cut.part.from, inside.from, CutState::Out),
                (inside.from, inside.to, CutState::Back),
                (inside.to, cut.part.to, CutState::Out),
            ];
            for (from, to, state) in all.into_iter().filter(|it| it.0 < it.1) {
                let id = self.new_id();
                if state == CutState::Out {
                    became.push((cut.id, id));
                }
                self.cuts.push(Cut {
                    id,
                    part: Part { from, to },
                    state,
                    ..cut.clone()
                });
            }
        }
        self.sort_cuts();
        became
    }

    /// The sentences to openctrl itself, out or back.
    pub fn set_own_commands(&mut self, state: CutState) {
        let own = self.cuts.iter_mut().filter(|it| it.is_own_command());
        own.for_each(|it| it.state = state);
    }

    /// What of this part is not cut out yet. Sentences to openctrl do not count: they can come back by themselves, and then a cut of the
    /// person over one of them still has to be there.
    pub fn not_cut_yet(&self, part: Part) -> Vec<Part> {
        let cuts = self.cuts.iter();
        let cuts = cuts.filter(|it| it.is_out() && !it.is_own_command());
        let mut left = vec![part];
        for cut in cuts {
            left = left.iter().flat_map(|it| it.without(&cut.part)).collect();
            // At once and not at the end, or each cut would make the list twice as long, and thirty of them fill the memory.
            left.retain(|it| !it.is_empty());
        }
        left
    }

    /// The number of a cut that leaves out some of this.
    pub fn first_over(&self, part: Part) -> Option<usize> {
        let is_over = |it: &Cut| it.is_out() && !it.part.shared_with(&part).is_empty();
        Some(self.cuts.iter().position(is_over)? + 1)
    }
}

impl Part {
    /// What both have. Empty if they do not touch.
    fn shared_with(&self, other: &Part) -> Part {
        Part {
            from: self.from.max(other.from),
            to: self.to.min(other.to),
        }
    }

    /// What is left before and after the other one. Either can be empty.
    fn without(&self, other: &Part) -> [Part; 2] {
        let (from, to) = match self.shared_with(other) {
            shared if shared.is_empty() => (self.to, Millis(u64::MAX)),
            shared => (shared.from, shared.to),
        };
        [
            Part {
                from: self.from,
                to: from,
            },
            Part {
                from: to,
                to: self.to,
            },
        ]
    }
}

impl List<Cut> {
    /// Only the parts that are out, from left to right. They can lie over each other.
    pub fn out(&self) -> impl Iterator<Item = Part> {
        self.iter().filter(|it| it.is_out()).map(|it| it.part)
    }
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

    /// In short: its id, from where to where, and whether it is out.
    fn all(changes: &Changes) -> Vec<(u64, u64, u64, bool)> {
        let cuts = changes.cuts.iter();
        cuts.map(|it| (it.id, it.part.from.0, it.part.to.0, it.is_out()))
            .collect()
    }

    #[test]
    fn every_cut_stays_in_the_list_as_it_was_made() {
        let mut changes = Changes::default();
        for (from, to) in [(50, 60), (10, 20), (20, 25), (55, 70), (30, 30), (0, 90)] {
            changes.cut_out(part(from, to));
        }
        let cuts = [
            (5, 0, 90, true),
            (2, 10, 20, true),
            (3, 20, 25, true),
            (1, 50, 60, true),
            (4, 55, 70, true),
        ];
        assert_eq!(all(&changes), cuts);
        assert_eq!(changes.cut(3).unwrap().id, 3);
        assert_eq!(changes.number_of(4), Some(5));
        assert!(changes.cut(0).is_none() && changes.cut(6).is_none());
        changes.set_cut(3, CutState::Back);
        assert_eq!(all(&changes)[2], (3, 20, 25, false));
        assert_eq!(changes.number_of(4), Some(5), "the numbers stay");
        assert_eq!(changes.first_over(part(20, 25)), Some(1));
        changes.set_cut(5, CutState::Back);
        assert_eq!(changes.first_over(part(20, 25)), None);
        assert_eq!(changes.first_over(part(5, 65)), Some(2));
    }

    /// Somebody who cuts out every pause of an hour has hundreds of cuts, and each new one asks what is left of it.
    #[test]
    fn hundreds_of_cuts_are_no_more_work_than_one_each() {
        let mut changes = Changes::default();
        for at in 0..300 {
            let next = part(at * 100, at * 100 + 50);
            assert_eq!(changes.not_cut_yet(next), [next]);
            changes.cut_out(next);
        }
        let left = changes.not_cut_yet(part(0, 30_000));
        assert_eq!(left.len(), 300);
        assert_eq!(left[299], part(29_950, 30_000));
    }

    #[test]
    fn only_what_was_asked_for_comes_back() {
        let mut changes = Changes::default();
        changes.cut_out(part(10, 40));
        changes.cut_out(part(50, 60));
        assert_eq!(changes.bring_back(part(20, 30)), [(1, 3), (1, 5)]);
        let cuts = [
            (3, 10, 20, true),
            (4, 20, 30, false),
            (5, 30, 40, true),
            (2, 50, 60, true),
        ];
        assert_eq!(all(&changes), cuts);
        assert_eq!(changes.bring_back(part(0, 55)), [(2, 7)]);
        let out: Vec<Part> = changes.cuts.out().collect();
        assert_eq!(out, [part(55, 60)]);
        assert!(changes.bring_back(part(0, 55)).is_empty(), "it is all back");
        assert!(changes.bring_back(part(56, 56)).is_empty());
        assert_eq!(changes.cuts.len(), 5);
    }

    /// "Pause" from 20 to 30 lies in something that the person cut out.
    #[test]
    fn a_sentence_to_openctrl_comes_back_by_itself() {
        let mut changes = Changes::default();
        for it in [part(20, 30), part(70, 80)] {
            changes.add_cut(it, By::Openctrl, CutKind::OwnCommand);
        }
        assert_eq!(changes.not_cut_yet(part(10, 40)), [part(10, 40)]);
        changes.cut_out(part(10, 40));
        assert_eq!(changes.not_cut_yet(part(15, 25)), []);
        let left = [part(0, 10), part(40, 50)];
        assert_eq!(changes.not_cut_yet(part(0, 50)), left);
        changes.set_cut(3, CutState::Back);
        let out: Vec<Part> = changes.cuts.out().collect();
        assert_eq!(out, [part(20, 30), part(70, 80)]);
        changes.bring_back(part(25, 75));
        let out: Vec<Part> = changes.cuts.out().collect();
        assert_eq!(out, [part(20, 25), part(75, 80)]);
        changes.set_own_commands(CutState::Out);
        let out: Vec<Part> = changes.cuts.out().collect();
        assert_eq!(
            out,
            [(20, 25), (25, 30), (70, 75), (75, 80)].map(|it| part(it.0, it.1))
        );
        changes.set_own_commands(CutState::Back);
        assert_eq!(changes.cuts.out().count(), 0);
    }

    /// Bringing it back and cutting it out again, as often as somebody likes.
    #[test]
    fn the_same_place_is_in_the_list_only_once() {
        let mut changes = Changes::default();
        for id in 1..=3 {
            changes.cut_out(part(10, 20));
            assert_eq!(all(&changes), [(id, 10, 20, true)]);
            changes.set_cut(id, CutState::Back);
        }
        changes.add_cut(part(10, 20), By::Openctrl, CutKind::OwnCommand);
        assert_eq!(changes.cuts.len(), 2, "it came from somewhere else");
    }
}
