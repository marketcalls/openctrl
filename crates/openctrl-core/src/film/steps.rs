//! What "undo" and "do it again" go back to, also after the window was closed or openctrl was updated. Without it, a "back to the
//! original" that was heard wrongly would cost the work of an hour.
//!
//! It lies beside the changes, as `steps.json`. Each step is the whole list of changes as it was then, in the same form as in
//! `changes.json`. If the file is lost or damaged, nobody can go back any more, and nothing else is missing.

use super::folder::{Unread, from_text, into_text};
use super::{Changes, Recorded};
use serde_json::{Map, Value};
use std::path::Path;
use std::{fs, io};

/// In bytes, for each way. The newest step is kept in any case.
const ROOM: usize = 1 << 20;
const BEFORE: &str = "before";
const AFTER: &str = "after";

/// The states of a video before and after the one that one sees now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steps {
    /// The last one is the newest.
    pub before: Vec<Changes>,
    /// The last one is the next to come again.
    pub after: Vec<Changes>,
}

impl Steps {
    /// So many are kept for each of both ways.
    pub const MOST: usize = 50;

    /// The steps that fit to `now`. What a newer openctrl changed in a way that nobody here knows is never taken back: it may hide
    /// something.
    pub(super) fn read(file: &Path, now: &Changes, recorded: &Recorded) -> Steps {
        let bytes = fs::read(file).unwrap_or_default();
        let all: Map<String, Value> = serde_json::from_slice(&bytes).unwrap_or_default();
        if now.understood(recorded).is_err() {
            return Steps::default();
        }
        let way = |name: &str| {
            let all = all.get(name).and_then(Value::as_array);
            let newest_first = all.into_iter().flatten().rev();
            let known = newest_first.map_while(|it| {
                let step: Result<Changes, Unread> = from_text(it.as_object()?.clone());
                step.ok().filter(|it| it.understood(recorded).is_ok())
            });
            // The computer stopped after the steps were written, and before the changes were.
            let mut way: Vec<Changes> = known.skip_while(|it| it == now).collect();
            way.reverse();
            way
        };
        Steps {
            before: way(BEFORE),
            after: way(AFTER),
        }
    }

    /// Only the newest ones, so that the file stays small however long somebody works.
    pub(super) fn to_bytes(&self) -> io::Result<Vec<u8>> {
        let way = |all: &[Changes]| -> io::Result<Value> {
            let mut room = ROOM;
            let mut kept = Vec::new();
            for step in all.iter().rev().take(Steps::MOST) {
                let step = Value::from(into_text(step)?);
                let size = step.to_string().len();
                if size > room && !kept.is_empty() {
                    break;
                }
                room = room.saturating_sub(size);
                kept.push(step);
            }
            kept.reverse();
            Ok(kept.into())
        };
        let all = [(BEFORE, way(&self.before)?), (AFTER, way(&self.after)?)];
        let all: Map<String, Value> = all
            .map(|(name, way)| (name.into(), way))
            .into_iter()
            .collect();
        serde_json::to_vec(&all).map_err(io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::folder::tests::Place;
    use crate::film::{Millis, NotOpened, Part, Recording};
    use serde_json::json;

    /// The video begins at this second.
    fn begins(second: u64) -> Changes {
        Changes {
            start: Millis::of_seconds(second),
            ..Changes::default()
        }
    }

    fn steps(before: &[u64], after: &[u64]) -> Steps {
        let all = |seconds: &[u64]| seconds.iter().map(|it| begins(*it)).collect();
        Steps {
            before: all(before),
            after: all(after),
        }
    }

    #[test]
    fn the_steps_come_back_with_the_changes() {
        let place = Place::new();
        let recording = Recording::create(&place.0, Recorded::default()).unwrap();
        assert_eq!(recording.steps(&begins(3)), Steps::default());
        let kept = steps(&[1, 2], &[5, 4]);
        recording.keep_changes(&begins(3), &kept).unwrap();
        assert_eq!(recording.steps(&recording.changes().unwrap()), kept);
        // The computer stopped after the steps were written, and before the changes were.
        assert_eq!(recording.steps(&begins(2)), steps(&[1], &[5, 4]));
        assert_eq!(recording.steps(&begins(4)), steps(&[1, 2], &[5]));
    }

    /// Nobody can read what was changed, so the recording begins as it was. One step back is the work of before.
    #[test]
    fn they_are_there_if_the_changes_are_lost() {
        let place = Place::new();
        let recording = Recording::create(&place.0, Recorded::default()).unwrap();
        let kept = steps(&[1, 2], &[]);
        recording.keep_changes(&begins(3), &kept).unwrap();
        fs::write(recording.folder().join("changes.json"), "{").unwrap();
        assert_eq!(recording.changes(), Err(NotOpened::ChangesLost));
        assert_eq!(recording.steps(&Changes::default()), kept);
    }

    #[test]
    fn without_a_file_that_can_be_read_only_undo_is_lost() {
        let place = Place::new();
        let recording = Recording::create(&place.0, Recorded::default()).unwrap();
        let now = begins(3);
        recording.keep_changes(&now, &steps(&[1, 2], &[])).unwrap();
        let file = recording.folder().join("steps.json");
        let whole = fs::read(&file).unwrap();
        for length in 0..whole.len() {
            fs::write(&file, &whole[..length]).unwrap();
            assert_eq!(recording.steps(&now), Steps::default(), "{length}");
        }
        for text in ["7", "{ \"before\": 7 }", "{ \"before\": [7, {}, \"x\"] }"] {
            fs::write(&file, text).unwrap();
            assert_eq!(recording.steps(&now), Steps::default(), "{text}");
        }
        assert_eq!(recording.changes(), Ok(now));
    }

    /// It may have hidden something there, and "undo" would show that without a word.
    #[test]
    fn what_a_newer_openctrl_changed_is_not_taken_back() {
        let place = Place::new();
        let mut recording = Recording::create(&place.0, Recorded::default()).unwrap();
        let mut newer = begins(2);
        newer.unknown.insert("silent".into(), json!([7]));
        let kept = Steps {
            before: vec![begins(1), newer.clone(), begins(3)],
            after: Vec::new(),
        };
        recording.keep_changes(&begins(4), &kept).unwrap();
        assert_eq!(recording.steps(&begins(4)), steps(&[3], &[]));
        assert_eq!(recording.steps(&newer), Steps::default());
        recording.recorded.unknown.insert("smell".into(), json!(1));
        assert_eq!(recording.steps(&begins(4)), Steps::default());
    }

    #[test]
    fn the_file_stays_small_and_the_newest_steps_are_in_it() {
        let place = Place::new();
        let recording = Recording::create(&place.0, Recorded::default()).unwrap();
        let many: Vec<u64> = (100..1_000).collect();
        recording
            .keep_changes(&begins(3), &steps(&many, &[]))
            .unwrap();
        let back = recording.steps(&begins(3)).before;
        assert_eq!(back.len(), Steps::MOST);
        assert_eq!(back.last(), Some(&begins(999)));

        // More cuts than anybody makes. One step alone is larger than the room, and it may be the one before "original".
        let mut large = begins(1);
        for at in 0..8_000 {
            large.cut_out(Part::between(Millis(at * 10), Millis(at * 10 + 5)));
        }
        let mut larger = large.clone();
        larger.start = Millis(7);
        let kept = Steps {
            before: vec![begins(1), large, larger.clone()],
            after: Vec::new(),
        };
        recording.keep_changes(&begins(3), &kept).unwrap();
        assert_eq!(recording.steps(&begins(3)).before, [larger]);
    }
}
