//! The last pictures and videos, for the row below the window for pictures and the one for cutting. Both show the same ones. The windows ask
//! for them on the UI thread, so they are fetched before, in the background.

use super::{Card, Pictures, Studio, library};
use crate::day;
use crate::editors::LastPicture;
use gpui::Context;
use openctrl_core::album::{Id, Kind, Search, Time};
use openctrl_picture::Pixmap;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// So many fit into the row.
const LAST: usize = 12;

/// The windows have it, too.
pub(super) type Row = Rc<RefCell<Last>>;

#[derive(Default)]
pub(super) struct Last {
    all: Vec<(Card, Arc<Pixmap>)>,
    /// Each one keeps its place in here, so that a press means the one that stood there.
    numbers: Vec<(Id, Kind)>,
    /// These look different by now, and the next look at the library brings how.
    changed: Vec<Id>,
    /// How often somebody looked, so that an answer that comes late does not count.
    looks: u64,
}

impl Last {
    /// `open` is the one in the window that asks.
    pub fn row(&self, open: Option<&Id>, now: &Time) -> Vec<LastPicture> {
        let all = self.all.iter().filter_map(|(card, small)| {
            let number = self.numbers.iter().position(|(id, _)| *id == card.id)?;
            Some(LastPicture {
                number: u64::try_from(number).ok()?,
                name: card.name.clone(),
                when: day::with_time(&card.taken, now),
                length: library::length(card),
                small: small.clone(),
                open: open == Some(&card.id),
            })
        });
        all.collect()
    }

    fn at(&self, number: u64) -> Option<(Id, Kind)> {
        self.numbers.get(usize::try_from(number).ok()?).cloned()
    }

    fn learn(&mut self, all: Vec<(Card, Arc<Pixmap>)>) {
        for (card, _) in &all {
            if !self.numbers.iter().any(|(id, _)| *id == card.id) {
                self.numbers.push((card.id.clone(), card.kind));
            }
        }
        self.all = all;
        self.changed.clear();
    }

    /// The small pictures that need not come from the disk once more. Those that are `open` change again and again.
    fn same(&self, open: &[Id]) -> HashMap<Id, Arc<Pixmap>> {
        let is_same = |id: &Id| !open.contains(id) && !self.changed.contains(id);
        let same = self.all.iter().filter(|(card, _)| is_same(&card.id));
        same.map(|(card, small)| (card.id.clone(), small.clone()))
            .collect()
    }
}

/// The newest ones, and how they look. For the background.
fn newest(
    pictures: &dyn Pictures,
    known: &HashMap<Id, Arc<Pixmap>>,
) -> Result<Vec<(Card, Arc<Pixmap>)>, String> {
    let cards = pictures.search(&Search {
        most: Some(LAST),
        ..Search::default()
    })?;
    let newest = cards.into_iter().filter_map(|card| {
        let small = known.get(&card.id).cloned();
        let small = small.or_else(|| pictures.small(&card.id))?;
        Some((card, small))
    });
    Ok(newest.collect())
}

impl Studio {
    /// Another one is in the library, or is open, or `changed` looks different now.
    pub(super) fn last_look_again(&mut self, changed: Option<&Id>, cx: &mut Context<Self>) {
        if !self.shows_last() {
            return;
        }
        let open = [self.editor.open_one(), self.cutting.open_one()];
        let open: Vec<_> = open.into_iter().flatten().collect();
        let (same, look) = {
            let mut last = self.last.borrow_mut();
            last.changed.extend(changed.cloned());
            last.looks += 1;
            (last.same(&open), last.looks)
        };
        let all = self.ask(move |pictures| newest(pictures, &same), cx);
        cx.spawn(async move |this, cx| {
            // Without it only the row is empty, and the library itself says why.
            let Ok(all) = all.await else { return };
            let _ = this.update(cx, |this, cx| {
                // An older one can come later, and knows less.
                if this.shows_last() && look == this.last.borrow().looks {
                    this.last.borrow_mut().learn(all);
                    this.editor_shows_last(cx);
                    this.cutting_shows_last(cx);
                }
            });
        })
        .detach();
    }

    /// Each opens in the window that it needs.
    pub(super) fn opens_one_of_last(&mut self, number: u64, cx: &mut Context<Self>) {
        let one = self.last.borrow().at(number);
        match one {
            Some((id, Kind::Video)) => self.cuts(id, cx),
            Some((id, _)) => self.opens_kept(id, cx),
            None => {}
        }
    }

    /// The small pictures go with the last window that shows them.
    pub(super) fn forgets_last(&mut self) {
        if !self.shows_last() {
            let looks = self.last.borrow().looks;
            *self.last.borrow_mut() = Last {
                looks,
                ..Last::default()
            };
        }
    }

    fn shows_last(&self) -> bool {
        self.editor.is_open() || self.cutting.is_open()
    }
}
