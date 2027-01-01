//! Which areas of a video are meant by "the top right corner", "the price" or "the mail address".

use crate::Thing;
use crate::editor::find::{Found, named};
use crate::editor::private::{all, kind_called};
use crate::editor::put::OVER_A_WORD;
use crate::editor::room::ninth;
use crate::editor::target::beyond;
use openctrl_core::editor::{Area, At};

/// The picture that the person sees.
pub struct Seen<'a> {
    /// What can be read in it, if somebody has looked.
    pub things: &'a [Thing],
    /// All of it, in pixels of the recording.
    pub whole: Area,
    /// Pixels for one point.
    pub scale: f32,
}

const DRAW_IT: &str =
    "Draw the area that is to be hidden, or say where it is, such as \u{201c}top right\u{201d}.";

impl Seen<'_> {
    /// At least one area. If a name stands at several places, it is all of them: too much that is hidden can be seen and taken back.
    pub fn places(&self, at: &At) -> Result<Vec<Area>, String> {
        let one = |area: Option<Area>| area.map(|it| vec![it]).ok_or_else(|| DRAW_IT.into());
        match at {
            At::Everything => one(Some(self.whole)),
            At::Spot(spot) => one(Some(ninth(*spot, &self.whole))),
            At::Area(area) => one(area.shared_with(&self.whole)),
            At::Each(all) => {
                let all: Result<Vec<_>, String> = all.iter().map(|at| self.places(at)).collect();
                Ok(all?.concat()).and_then(|all| match all.is_empty() {
                    true => Err(DRAW_IT.into()),
                    false => Ok(all),
                })
            }
            At::Beyond(at, side) => {
                let of = self.places(at)?.into_iter();
                let of = of.reduce(|one, other| one.with(&other));
                one(of.and_then(|of| beyond(&of, *side, &self.whole).shared_with(&self.whole)))
            }
            At::Named(_) | At::Private if self.things.is_empty() => Err(DRAW_IT.into()),
            At::Named(name) => match self.called(name) {
                found if found.is_empty() => {
                    Err(format!("I do not see {name} in this picture. {DRAW_IT}"))
                }
                found => Ok(self.covers(&found)),
            },
            At::Private => match all(self.things, &self.whole, None) {
                found if found.is_empty() => {
                    Err(format!("I see nothing here that looks private. {DRAW_IT}"))
                }
                found => Ok(self.covers(&found)),
            },
            _ => Err(DRAW_IT.into()),
        }
    }

    /// Whoever hides "the mail address" means the address, and not the words in front of it.
    fn called(&self, name: &str) -> Vec<Found> {
        let kind = kind_called(name);
        let private = kind.map(|_| all(self.things, &self.whole, kind));
        let private = private.filter(|it| !it.is_empty());
        private.unwrap_or_else(|| named(name, self.things, &self.whole))
    }

    /// A little more around it, because letters can reach over their line.
    fn covers(&self, found: &[Found]) -> Vec<Area> {
        let more = OVER_A_WORD * self.scale.max(1.0);
        let lines = found.iter().flat_map(Found::cover);
        let all = lines.filter_map(|it| it.grown(more).shared_with(&self.whole));
        all.collect()
    }
}
