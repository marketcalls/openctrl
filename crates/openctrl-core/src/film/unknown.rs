//! What a newer openctrl wrote into the text files of a recording and this one does not know. It is kept as it is and written back, so
//! nothing is lost if somebody opens a video with an older version.
//!
//! But it may hide something, and this version would show that without a word. So as long as nobody can tell, the video can be opened
//! and cut here, and no file, no copy and no small picture is made of it: see [`Unclear`]. For every version that comes:
//!
//! - What hides or silences something gets a name of its own in `changes.json`, and is only written if there is something in it. So no
//!   older version passes over it, and none is disturbed by something empty.
//! - What hides nothing is named under [`MAY_BE_IGNORED`]. A cut and a hidden area have that themselves. For everything else it stands
//!   at the top of the file, with the whole way of what lies further down: `"may_be_ignored": ["words", "camera.turned"]`.
//! - If an older version would take something that it knows for something else, the number of the file goes up. Then it does not open
//!   the recording at all.

use serde::de::{DeserializeOwned, Deserializer};
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;
use std::ops::{Deref, DerefMut};

/// Under this name stands which fields an older openctrl may pass over, because they hide nothing.
const MAY_BE_IGNORED: &str = "may_be_ignored";

/// A newer openctrl has changed the video in a way that this one does not know, so something in it may have to stay hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unclear;

impl fmt::Display for Unclear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            "A newer openctrl changed this video, and this one does not know everything that was changed. Something in it may have to \
             stay hidden, so I only play it here, and do not cut, save or copy it. Say “update openctrl”, and open it then",
        )
    }
}

impl std::error::Error for Unclear {}

/// Whether all of this hides nothing, as far as whoever wrote it says so.
pub(super) fn can_be_ignored(unknown: &Map<String, Value>) -> bool {
    let named = unknown.get(MAY_BE_IGNORED).and_then(Value::as_array);
    let is_named = |name: &str| {
        let mut named = named.into_iter().flatten();
        named.any(|it| it.as_str() == Some(name))
    };
    let mut names = unknown.keys();
    names.all(|name| name == MAY_BE_IGNORED || is_named(name))
}

/// A list in one of the files. What this version cannot read of it stays in it, and is written back behind the rest.
#[derive(Clone, Debug, PartialEq)]
pub struct List<T> {
    known: Vec<T>,
    unknown: Vec<Value>,
}

impl<T> List<T> {
    /// What could not be read.
    pub(super) fn unknown(&self) -> &[Value] {
        &self.unknown
    }

    pub(super) fn keep_unknown_of(&mut self, other: &List<T>) {
        self.unknown.clone_from(&other.unknown);
    }
}

impl<T> Default for List<T> {
    fn default() -> List<T> {
        Vec::new().into()
    }
}

impl<T> From<Vec<T>> for List<T> {
    fn from(known: Vec<T>) -> List<T> {
        List {
            known,
            unknown: Vec::new(),
        }
    }
}

impl<T> Deref for List<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Vec<T> {
        &self.known
    }
}

impl<T> DerefMut for List<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.known
    }
}

impl<T: Serialize> Serialize for List<T> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let known = self.known.iter().map(Entry::Known);
        to.collect_seq(known.chain(self.unknown.iter().map(Entry::Unknown)))
    }
}

#[derive(Serialize)]
#[serde(untagged)]
enum Entry<'a, T> {
    Known(&'a T),
    Unknown(&'a Value),
}

impl<'de, T: Serialize + DeserializeOwned> Deserialize<'de> for List<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<List<T>, D::Error> {
        let mut list = List::default();
        for entry in Vec::<Value>::deserialize(from)? {
            // If a part of it would be lost, this version does not know what it says.
            let known = T::deserialize(&entry).ok();
            let known =
                known.filter(|it| serde_json::to_value(it).is_ok_and(|it| has_all(&it, &entry)));
            match known {
                Some(known) => list.known.push(known),
                None => list.unknown.push(entry),
            }
        }
        Ok(list)
    }
}

/// Whether every name and every entry of the second one is also in the first one.
fn has_all(known: &Value, written: &Value) -> bool {
    match (known, written) {
        (Value::Object(known), Value::Object(written)) => written
            .iter()
            .all(|(name, it)| known.get(name).is_some_and(|known| has_all(known, it))),
        (Value::Array(known), Value::Array(written)) => {
            let mut both = known.iter().zip(written);
            known.len() == written.len() && both.all(|(known, it)| has_all(known, it))
        }
        _ => true,
    }
}

/// What stands in the file and not in what was read of it, each with its whole way: "camera.turned". A [`List`] keeps its own.
pub(super) fn left_over(
    written: &Map<String, Value>,
    known: &Map<String, Value>,
) -> Map<String, Value> {
    let mut left = Map::new();
    for (name, it) in written {
        match (known.get(name), it) {
            (None, it) => {
                left.insert(name.clone(), it.clone());
            }
            (Some(Value::Object(known)), Value::Object(it)) => {
                let deeper = left_over(it, known).into_iter();
                left.extend(deeper.map(|(deeper, it)| (format!("{name}.{deeper}"), it)));
            }
            _ => {}
        }
    }
    left
}

/// Puts everything back where [`left_over`] found it. What is there already stays.
pub(super) fn put_back(into: &mut Map<String, Value>, left: &Map<String, Value>) {
    for (way, it) in left {
        put_at(into, way, it);
    }
}

fn put_at(into: &mut Map<String, Value>, way: &str, it: &Value) {
    if let Some((first, rest)) = way.split_once('.')
        && let Some(Value::Object(deeper)) = into.get_mut(first)
    {
        return put_at(deeper, rest, it);
    }
    into.entry(way).or_insert_with(|| it.clone());
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn object(it: Value) -> Map<String, Value> {
        match it {
            Value::Object(it) => it,
            other => panic!("{other}"),
        }
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Thing {
        at: u32,
        places: Vec<Inner>,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Inner {
        x: f32,
    }

    #[test]
    fn nothing_of_a_list_is_lost() {
        let written = json!([
            { "at": 1, "places": [{ "x": 0.1 }] },
            { "at": "noon", "places": [] },
            { "at": 2, "places": [], "how": "loud" },
            { "at": 3, "places": [{ "x": 1 }, { "x": 2, "y": 3 }] },
            7,
            { "at": 4, "places": [{ "x": 5 }] },
        ]);
        let list: List<Thing> = serde_json::from_value(written.clone()).unwrap();
        assert_eq!(list.iter().map(|it| it.at).collect::<Vec<_>>(), [1, 4]);
        assert_eq!(list.unknown(), &written.as_array().unwrap()[1..5]);
        let again = serde_json::to_value(&list).unwrap();
        let again = again.as_array().unwrap();
        assert_eq!(again.len(), 6);
        assert_eq!(again[2..], written.as_array().unwrap()[1..5]);
    }

    #[test]
    fn what_is_left_over_comes_back_to_its_place() {
        let written = object(json!({
            "start": 5,
            "camera": { "is_on": true, "turned": { "by": 90 } },
            "zoom.in": [1],
            "voice": { "is_on": false },
        }));
        let known = object(
            json!({ "start": 5, "camera": { "is_on": true, "size": "small" }, "voice": { "is_on": false } }),
        );
        let left = left_over(&written, &known);
        assert_eq!(
            Value::Object(left.clone()),
            json!({ "camera.turned": { "by": 90 }, "zoom.in": [1] })
        );
        let mut now = object(
            json!({ "start": 7, "camera": { "is_on": false, "size": "small" }, "voice": { "is_on": true } }),
        );
        put_back(&mut now, &left);
        assert_eq!(
            Value::Object(now),
            json!({
                "start": 7,
                "camera": { "is_on": false, "size": "small", "turned": { "by": 90 } },
                "voice": { "is_on": true },
                "zoom.in": [1],
            })
        );
    }

    #[test]
    fn only_what_is_named_can_be_ignored() {
        for (unknown, can) in [
            (json!({}), true),
            (json!({ "words": [] }), false),
            (json!({ "words": null }), false),
            (json!({ "may_be_ignored": ["words"], "words": [1] }), true),
            (
                json!({ "may_be_ignored": ["words"], "words": [1], "silent": [2] }),
                false,
            ),
            (json!({ "may_be_ignored": true, "words": [1] }), false),
            (
                json!({ "may_be_ignored": ["camera.turned"], "camera.turned": 1 }),
                true,
            ),
            (json!({ "may_be_ignored": [] }), true),
        ] {
            assert_eq!(can_be_ignored(&object(unknown.clone())), can, "{unknown}");
        }
    }
}
