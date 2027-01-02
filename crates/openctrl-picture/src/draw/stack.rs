//! All marks over the ground, and how little of that has to be drawn again after a change.
//!
//! Every mark keeps its pixels. When one is moved, the place where it was and the place where it is now are put together anew out of
//! the ground and the pixels of all marks there, and everything else stays. A mark that looks at what is below it, such as a
//! magnifier, is drawn again only when something has changed at the place where it looks.

use super::damage::Damage;
use super::ground::Ground;
use super::hidden::{Shown, cover};
use super::layer::{self, Kept, Region};
use super::marks::{self, Below, Paper};
use super::{fit, part};
use crate::mark::{Kind, Mark, MarkId};
use crate::sheet::Sheet;
use std::collections::HashMap;
use std::sync::Arc;
use tiny_skia::Pixmap;

/// Nobody looks at a larger piece through a magnifier, and it would not fit into the memory.
const LARGEST: u64 = 60_000_000;

pub struct Stack {
    drawn: Vec<Drawn>,
    picture: Pixmap,
    zoom: f32,
    scale: f32,
}

struct Drawn {
    mark: Arc<Mark>,
    layers: Vec<Kept>,
    region: Region,
    looks_at: Option<Region>,
}

/// Which mark of before is which one now.
struct Match {
    /// So many at the back and at the front are the same ones in the same order.
    back: usize,
    front: usize,
    between: HashMap<MarkId, usize>,
}

impl Stack {
    pub fn new(sheet: &Sheet, paper: &Paper, ground: &Ground) -> Stack {
        let mut stack = Stack {
            drawn: Vec::new(),
            picture: ground.picture.clone(),
            zoom: paper.zoom,
            scale: paper.scale,
        };
        stack.follow(sheet, paper, ground, Region::default());
        stack
    }

    pub fn fits(&self, paper: &Paper) -> bool {
        let size = Region::new(self.picture.width(), self.picture.height());
        self.zoom == paper.zoom && self.scale == paper.scale && size == paper.limit
    }

    pub fn picture(&self) -> &Pixmap {
        &self.picture
    }

    /// `changed` is where the ground is another one than before.
    pub fn follow(&mut self, sheet: &Sheet, paper: &Paper, ground: &Ground, changed: Region) {
        let found = Match::new(&self.drawn, &sheet.marks);
        let mut old: Vec<Option<Drawn>> = std::mem::take(&mut self.drawn)
            .into_iter()
            .map(Some)
            .collect();
        let count = (old.len(), sheet.marks.len());
        let covers = found.covers(&old, &sheet.marks, paper);
        let mut damage = Damage::new(paper.limit);
        damage.add(&changed);
        for (at, drawn) in old.iter().enumerate() {
            if let Some(drawn) = drawn.as_ref().filter(|_| found.is_between(at, count.0)) {
                damage.add_layers(&drawn.layers);
            }
        }
        let mut new: Vec<Drawn> = Vec::with_capacity(sheet.marks.len());
        for (at, mark) in sheet.marks.iter().enumerate() {
            let before = found.before(at, count, mark.id);
            let before = before.and_then(|at| old[at].take());
            let stays = before.as_ref().is_some_and(|before| {
                let looks = before.looks_at.unwrap_or_default();
                same(&before.mark, mark) && !looks.touches(&covers) && !damage.touches(&looks)
            });
            // What goes away, and what comes. A mark that stays as it is can still lie above others now that were above it before.
            if !stays || found.is_between(at, count.1) {
                let before = before.as_ref().map(|before| before.layers.as_slice());
                damage.add_layers(before.unwrap_or_default());
            }
            let drawn = before.filter(|_| stays).unwrap_or_else(|| {
                let below = Under {
                    sheet,
                    ground,
                    drawn: &new,
                    later: &sheet.marks[at + 1..],
                    paper,
                };
                let drawn = Drawn::new(mark, paper, &below);
                damage.add_layers(&drawn.layers);
                drawn
            });
            new.push(drawn);
        }
        self.drawn = new;
        for region in damage.regions() {
            self.put_together(ground, region, paper.limit);
        }
    }

    fn put_together(&mut self, ground: &Ground, damage: Region, all: Region) {
        layer::copy(&ground.picture, all, &mut self.picture, all, damage);
        for layer in self.drawn.iter().flat_map(|drawn| &drawn.layers) {
            layer.onto(&mut self.picture, all, damage);
        }
    }
}

fn same(one: &Arc<Mark>, other: &Arc<Mark>) -> bool {
    Arc::ptr_eq(one, other) || one == other
}

impl Drawn {
    fn new(mark: &Arc<Mark>, paper: &Paper, below: &dyn Below) -> Drawn {
        let layers = marks::layers(mark, paper, below);
        let layers: Vec<Kept> = layers.iter().map(layer::Layer::kept).collect();
        let regions = layers.iter().map(|layer| layer.region);
        Drawn {
            mark: mark.clone(),
            region: regions.fold(Region::default(), |all, one| all.with(&one)),
            looks_at: marks::looks_at(mark, paper),
            layers,
        }
    }
}

impl Match {
    fn new(old: &[Drawn], new: &[Arc<Mark>]) -> Match {
        let ids = |(one, other): &(&Drawn, &Arc<Mark>)| one.mark.id == other.id;
        let back = old.iter().zip(new).take_while(ids).count();
        let rest = old[back..].iter().rev().zip(new[back..].iter().rev());
        let front = rest.take_while(ids).count();
        let between = (back..old.len() - front).map(|at| (old[at].mark.id, at));
        Match {
            back,
            front,
            between: between.collect(),
        }
    }

    /// Whether the mark at this place came, went, or has another place among the others now.
    fn is_between(&self, at: usize, count: usize) -> bool {
        (self.back..count - self.front).contains(&at)
    }

    /// The place it had. `count` is how many there were and are.
    fn before(&self, at: usize, count: (usize, usize), id: MarkId) -> Option<usize> {
        if !self.is_between(at, count.1) {
            return Some(if at < self.back {
                at
            } else {
                at + count.0 - count.1
            });
        }
        self.between.get(&id).copied()
    }

    /// Where something is covered in another way than before. That matters also to marks below the cover.
    fn covers(&self, old: &[Option<Drawn>], new: &[Arc<Mark>], paper: &Paper) -> Region {
        let count = (old.len(), new.len());
        let mut all = Region::default();
        for (at, drawn) in old.iter().enumerate() {
            let gone = self.is_between(at, count.0);
            if let Some(drawn) = drawn
                .as_ref()
                .filter(|drawn| gone && marks::covers(&drawn.mark))
            {
                all = all.with(&drawn.region);
            }
        }
        for (at, mark) in new.iter().enumerate() {
            let before = self
                .before(at, count, mark.id)
                .and_then(|at| old[at].as_ref());
            let stays = !self.is_between(at, count.1);
            let unchanged = before.is_some_and(|before| stays && same(&before.mark, mark));
            if unchanged {
                continue;
            }
            if let Some(before) = before.filter(|before| marks::covers(&before.mark)) {
                all = all.with(&before.region);
            }
            if marks::covers(mark) {
                all = all.with(&marks::reach(mark, paper));
            }
        }
        all
    }
}

/// What lies below one mark of the stack.
struct Under<'a> {
    sheet: &'a Sheet,
    ground: &'a Ground,
    drawn: &'a [Drawn],
    later: &'a [Arc<Mark>],
    paper: &'a Paper<'a>,
}

impl Below for Under<'_> {
    fn seen(&self, region: Region, zoom: f32) -> Option<Pixmap> {
        let mut picture = if zoom == self.paper.zoom {
            self.here(region)?
        } else {
            self.closer(region, zoom)?
        };
        let paper = Paper {
            zoom,
            limit: region,
            ..*self.paper
        };
        cover(&mut picture, region, self.later, &paper);
        Some(picture)
    }
}

impl Under<'_> {
    fn here(&self, region: Region) -> Option<Pixmap> {
        let mut picture = layer::empty(region)?;
        let all = self.paper.limit;
        layer::copy(&self.ground.picture, all, &mut picture, region, region);
        for layer in self.drawn.iter().flat_map(|drawn| &drawn.layers) {
            layer.onto(&mut picture, region, region);
        }
        Some(picture)
    }

    /// Everything is drawn again at this zoom. Only a magnifier in a magnifier is pulled wide, or there would be no end to it.
    fn closer(&self, region: Region, zoom: f32) -> Option<Pixmap> {
        if u64::from(region.width()) * u64::from(region.height()) > LARGEST {
            return None;
        }
        let mut picture = self
            .ground
            .closer(self.sheet, region, zoom)
            .or_else(|| layer::empty(region))?;
        let paper = Paper {
            zoom,
            limit: region,
            ..*self.paper
        };
        let bigger = zoom / self.paper.zoom;
        for (at, drawn) in self.drawn.iter().enumerate() {
            let place = Region::around(drawn.region.area(bigger)).grown(fit::around(bigger));
            // A magnifier also looks over the edge of the picture. What lies there covered has its cover only there, too.
            let is_out_of_view = drawn.region.is_empty() || !place.touches(&region);
            if is_out_of_view && !marks::covers(&drawn.mark) {
                continue;
            }
            if matches!(drawn.mark.kind, Kind::Magnify { .. }) {
                for layer in drawn.layers.iter().filter_map(Kept::layer) {
                    let area = layer.region.area(bigger);
                    if let Some(wide) = fit::into_area(&layer.pixels, area, region) {
                        wide.onto(&mut picture, region, region);
                    }
                }
                continue;
            }
            let shown = Shown {
                pixels: &picture,
                region,
                later: &self.sheet.marks[at + 1..],
                paper: &paper,
            };
            for layer in marks::layers(&drawn.mark, &paper, &shown) {
                layer.onto(&mut picture, region, region);
            }
        }
        Some(picture)
    }
}

/// The zoom at which a picture of this size can be drawn. Nobody has the memory for more.
pub fn sound_zoom(width: u32, height: u32, zoom: f32) -> f32 {
    const MOST_PIXELS: f32 = 120_000_000.0;
    const LONGEST: f32 = 30_000.0;
    // Closer, one pixel alone would fill a button.
    const CLOSEST: f32 = 64.0;
    let (width, height) = (width as f32, height as f32);
    let most = (MOST_PIXELS / (width * height)).sqrt();
    let most = most.min(LONGEST / width.max(height));
    let zoom = if zoom.is_finite() && zoom > 0.0 {
        zoom
    } else {
        1.0
    };
    // A picture that is larger in itself is still saved as it is.
    part::size(zoom, 0.001, most.clamp(1.0, CLOSEST))
}
