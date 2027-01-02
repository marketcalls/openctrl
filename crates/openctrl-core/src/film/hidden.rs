//! Areas that are black for a time, over everything else in the picture.

use super::{Changes, Millis, Part};
use crate::editor::Area;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hidden {
    /// Given once in this video and never again, see [`Changes::new_id`].
    pub id: u64,
    pub during: Part,
    /// Where it is, in the order of time. Today there is always one place. If there are several, it is on its way from each to the
    /// next, and this version hides both and everything between them.
    pub places: Vec<Placed>,
    /// What a newer version wrote.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

/// It is here at this time.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub at: Millis,
    /// In pixels of the recording.
    pub area: Area,
}

/// More than any picture has.
const EVERYWHERE: Area = Area {
    x: 0.0,
    y: 0.0,
    width: f32::INFINITY,
    height: f32::INFINITY,
};

impl Hidden {
    /// What is black at this moment. Nothing if it is not hidden then. If nobody knows where it is, it is everywhere.
    pub fn area_at(&self, time: Millis) -> Option<Area> {
        if !self.during.has(time) {
            return None;
        }
        let next = self.places.partition_point(|it| it.at <= time);
        let around = &self.places[next.saturating_sub(1)..(next + 1).min(self.places.len())];
        let areas = around.iter().map(|it| it.area);
        Some(areas.reduce(|all, it| all.with(&it)).unwrap_or(EVERYWHERE))
    }
}

impl Changes {
    /// Hides this area for a time, and gives back its id.
    pub fn hide(&mut self, area: Area, during: Part) -> u64 {
        let id = self.new_id();
        self.hidden.push(Hidden {
            id,
            during,
            places: vec![Placed {
                at: during.from,
                area,
            }],
            unknown: Map::new(),
        });
        id
    }

    /// The areas that are black at this moment.
    pub fn hidden_at(&self, time: Millis) -> impl Iterator<Item = Area> {
        self.hidden.iter().filter_map(move |it| it.area_at(time))
    }

    /// When something begins or ends to be hidden, or is somewhere else from then on. In no order.
    pub fn borders_of_hidden(&self) -> impl Iterator<Item = Millis> {
        self.hidden.iter().flat_map(|it| {
            let places = it.places.iter().map(|it| it.at);
            let places = places.filter(|at| it.during.has(*at));
            places.chain([it.during.from, it.during.to])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32) -> Area {
        Area {
            x,
            y: 5.0,
            width: 10.0,
            height: 4.0,
        }
    }

    #[test]
    fn an_area_is_black_for_its_time() {
        let mut changes = Changes::default();
        let during = Part::between(Millis(10), Millis(20));
        assert_eq!(
            (changes.hide(at(1.0), during), changes.hide(at(2.0), during)),
            (1, 2)
        );
        for (time, count) in [(9, 0), (10, 2), (19, 2), (20, 0)] {
            assert_eq!(changes.hidden_at(Millis(time)).count(), count, "{time}");
        }
        let mut borders: Vec<u64> = changes.borders_of_hidden().map(|it| it.0).collect();
        borders.dedup();
        assert_eq!(borders, [10, 20, 10, 20]);
    }

    /// Only a later version can write this. Nothing that moves may be seen on its way.
    #[test]
    fn everything_between_two_places_is_black() {
        let placed = |time: u64, x: f32| Placed {
            at: Millis(time),
            area: at(x),
        };
        let mut changes = Changes::default();
        changes.hide(at(0.0), Part::between(Millis(0), Millis(100)));
        changes.hidden[0].places = vec![placed(10, 0.0), placed(20, 50.0), placed(40, 30.0)];
        for (time, from, to) in [
            (0, 0.0, 10.0),
            (10, 0.0, 60.0),
            (19, 0.0, 60.0),
            (20, 30.0, 60.0),
            (40, 30.0, 40.0),
            (99, 30.0, 40.0),
        ] {
            let area = changes.hidden_at(Millis(time)).next().unwrap();
            assert_eq!((area.x, area.right()), (from, to), "{time}");
            assert_eq!((area.y, area.height), (5.0, 4.0));
        }
        let borders: Vec<u64> = changes.borders_of_hidden().map(|it| it.0).collect();
        assert_eq!(borders, [10, 20, 40, 0, 100]);
    }

    #[test]
    fn what_has_no_place_hides_everything() {
        let mut changes = Changes::default();
        changes.hide(at(0.0), Part::between(Millis(0), Millis(10)));
        changes.hidden[0].places.clear();
        let all = changes.hidden_at(Millis(3)).next().unwrap();
        assert!(all.width.is_infinite() && all.height.is_infinite());
        assert_eq!(changes.hidden_at(Millis(10)).count(), 0);
    }
}
