//! What the marks lie on, in the size of the output, and kept as long as it does not change.
//!
//! What is blacked out is taken out of the ground before anything else is done with it. Otherwise a pixel beside the black would have
//! something of it after the picture was made smaller or sharper, and a spotlight that shows its place bigger would push it out from
//! below the black.

use super::hidden::cover;
use super::layer::{self, Region};
use super::letters::Letters;
use super::marks::{self, Paper};
use super::{fit, scaled, under};
use crate::mark::Mark;
use crate::sheet::{Filter, Light, Replaced, Sheet, Spotlight};
use openctrl_core::editor::Area;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::Pixmap;

pub struct Ground {
    source: Arc<Pixmap>,
    scale: f32,
    zoom: f32,
    effects: Effects,
    /// What was taken out of `safe`.
    hidden: Vec<Arc<Mark>>,
    safe: Arc<Pixmap>,
    /// In the size of the output.
    pub picture: Pixmap,
    /// With the effects in its own size, for whoever looks closer. Made when somebody does.
    full: OnceCell<Arc<Pixmap>>,
}

/// Everything that changes the ground itself.
#[derive(Clone, Debug, PartialEq)]
struct Effects {
    light: Option<Light>,
    filter: Option<Filter>,
    replaced: Option<Replaced>,
    spotlight: Option<Spotlight>,
}

impl Effects {
    fn of(sheet: &Sheet) -> Effects {
        let whole = &sheet.whole;
        Effects {
            light: whole.light,
            filter: whole.filter,
            replaced: whole.replaced,
            spotlight: whole.spotlight,
        }
    }

    fn are_none(&self) -> bool {
        let Effects {
            light,
            filter,
            replaced,
            spotlight,
        } = self;
        light.is_none() && filter.is_none() && replaced.is_none() && spotlight.is_none()
    }

    /// Blurred words are also pushed out from below their blur when their place is shown bigger.
    fn moves_things(&self) -> bool {
        self.spotlight
            .is_some_and(|spotlight| spotlight.bigger != 1.0)
    }
}

impl Ground {
    pub fn new(sheet: &Sheet, zoom: f32, letters: &Letters) -> Ground {
        let effects = Effects::of(sheet);
        let hidden = hidden(sheet, effects.moves_things());
        let safe = covered(sheet, &hidden, letters);
        let picture = if effects.are_none() {
            scaled(&safe, zoom)
        } else {
            under::ground(&with_ground(sheet, safe.clone()), zoom)
        };
        Ground {
            source: sheet.ground.clone(),
            scale: sheet.scale,
            zoom,
            effects,
            hidden,
            safe,
            picture,
            full: OnceCell::new(),
        }
    }

    /// Brings it up to date and says which part of the output is another one now. Nothing if it has to be made anew.
    pub fn follow(&mut self, sheet: &Sheet, zoom: f32, letters: &Letters) -> Option<Region> {
        let effects = Effects::of(sheet);
        let same = Arc::ptr_eq(&self.source, &sheet.ground)
            && self.scale == sheet.scale
            && self.zoom == zoom
            && self.effects == effects;
        if !same {
            return None;
        }
        let hidden = hidden(sheet, effects.moves_things());
        let all = Region::new(self.safe.width(), self.safe.height());
        let own = HashMap::new();
        let paper = paper(sheet, letters, &own, all);
        let changed = changes(&self.hidden, &hidden, &paper);
        self.hidden = hidden;
        if changed.is_empty() {
            return Some(Region::default());
        }
        if !self.effects.are_none() {
            return None;
        }
        let changed = changed.shared(&all);
        let mut part = layer::copied(&self.source, all, changed)?;
        cover(&mut part, changed, &self.hidden, &paper);
        layer::copy(&part, changed, Arc::make_mut(&mut self.safe), all, changed);
        self.full = OnceCell::new();

        let output = Region::new(self.picture.width(), self.picture.height());
        let region = Region::touched(changed.area(zoom))
            .grown(fit::around(zoom))
            .shared(&output);
        if let Some(part) = fit::part(&self.safe, output.area(1.0), region) {
            layer::copy(&part, region, &mut self.picture, output, region);
        }
        Some(region)
    }

    /// A part of it at another zoom, out of all pixels that there are.
    pub fn closer(&self, sheet: &Sheet, region: Region, zoom: f32) -> Option<Pixmap> {
        let full = self.full.get_or_init(|| {
            if self.effects.are_none() {
                self.safe.clone()
            } else {
                Arc::new(under::ground(&with_ground(sheet, self.safe.clone()), 1.0))
            }
        });
        let area = Area {
            x: 0.0,
            y: 0.0,
            width: full.width() as f32 * zoom,
            height: full.height() as f32 * zoom,
        };
        fit::part(full, area, region)
    }
}

/// The picture in its own size, where everything that a mark hides is hidden. For whoever takes colors or parts out of it.
pub fn as_it_may_be_seen(sheet: &Sheet, letters: &Letters) -> Arc<Pixmap> {
    covered(sheet, &hidden(sheet, true), letters)
}

fn covered(sheet: &Sheet, hidden: &[Arc<Mark>], letters: &Letters) -> Arc<Pixmap> {
    let mut safe = sheet.ground.clone();
    if !hidden.is_empty() {
        let all = Region::new(safe.width(), safe.height());
        let own = HashMap::new();
        let paper = paper(sheet, letters, &own, all);
        cover(Arc::make_mut(&mut safe), all, hidden, &paper);
    }
    safe
}

/// What must not be in the ground any more, in the order in which it lies there: what is black, or `all` that hides something.
fn hidden(sheet: &Sheet, all: bool) -> Vec<Arc<Mark>> {
    let marks = sheet.marks.iter();
    marks
        .filter(|mark| marks::blacks_out(mark) || all && marks::covers(mark))
        .cloned()
        .collect()
}

/// Which pixels of the picture are covered in another way than before.
fn changes(old: &[Arc<Mark>], new: &[Arc<Mark>], paper: &Paper) -> Region {
    let same = |one: &Arc<Mark>, other: &Arc<Mark>| Arc::ptr_eq(one, other) || one == other;
    let lacks = |list: &[Arc<Mark>], mark: &Arc<Mark>| !list.iter().any(|other| same(mark, other));
    let gone = old.iter().filter(|mark| lacks(new, mark));
    let came = new.iter().filter(|mark| lacks(old, mark));
    let regions = gone.chain(came).map(|mark| marks::reach(mark, paper));
    let changed = regions.fold(Region::default(), |all, one| all.with(&one));
    if changed.is_empty()
        && !old
            .iter()
            .map(|mark| mark.id)
            .eq(new.iter().map(|mark| mark.id))
    {
        // Only their order. Where two lie over each other, another one is on top now.
        let regions = new.iter().map(|mark| marks::reach(mark, paper));
        return regions.fold(Region::default(), |all, one| all.with(&one));
    }
    changed
}

fn paper<'a>(
    sheet: &Sheet,
    letters: &'a Letters,
    own: &'a HashMap<String, Arc<Pixmap>>,
    limit: Region,
) -> Paper<'a> {
    Paper {
        zoom: 1.0,
        scale: super::part::sound_scale(sheet.scale),
        letters,
        own,
        limit,
    }
}

/// The sheet without its marks, which lie above and do not change the ground.
fn with_ground(sheet: &Sheet, ground: Arc<Pixmap>) -> Sheet {
    Sheet {
        ground,
        scale: sheet.scale,
        things: sheet.things.clone(),
        marks: Vec::new(),
        whole: sheet.whole.clone(),
        about: sheet.about.clone(),
    }
}
