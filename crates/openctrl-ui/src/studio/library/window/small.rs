//! The small pictures on the cards. They come in the background, those that can be seen first, and go again when they are far
//! away. So ten thousand need no more memory than a few screens of them.

use super::LibraryWindow;
use crate::editors::for_the_screen;
use crate::studio::{Card, in_background};
use gpui::{App, Context, RenderImage};
use openctrl_core::album::Id;
use std::collections::HashMap;
use std::sync::Arc;

/// So many stay at least. Each needs about a third of a megabyte.
const MOST: usize = 120;
/// From the disk in one go. More would be for nothing if the person scrolls on.
const AT_ONCE: usize = 6;

#[derive(Default)]
pub struct SmallPictures {
    there: HashMap<Id, Small>,
    /// The ones that are needed first at the front.
    wanted: Vec<Id>,
    loads: bool,
    /// How often something may have changed.
    changes: u64,
}

struct Small {
    /// Nothing if there is none for it.
    picture: Option<Arc<RenderImage>>,
    /// It was saved, and somebody moved or deleted the file.
    has_no_file: bool,
    /// It may look different by now. Until the new one is there, this one is shown.
    is_old: bool,
}

/// What came from the disk for one of them.
struct Loaded {
    picture: Option<RenderImage>,
    has_no_file: bool,
}

/// What a card has to show.
pub enum Has {
    Picture(Arc<RenderImage>),
    /// It is on its way.
    NotYet,
    /// Its file was all that there is, and that is gone.
    Gone,
    /// There is none.
    None,
}

impl SmallPictures {
    pub fn of(&self, card: &Card) -> Has {
        match self.there.get(&card.id) {
            Some(small) if small.has_no_file && !card.has_marks => Has::Gone,
            Some(small) => small.picture.clone().map_or(Has::None, Has::Picture),
            None => Has::NotYet,
        }
    }

    pub fn may_have_changed(&mut self) {
        self.changes += 1;
        for small in self.there.values_mut() {
            small.is_old = true;
        }
    }

    fn next(&self) -> Vec<Id> {
        let is_missing = |id: &&Id| self.there.get(id).is_none_or(|small| small.is_old);
        let missing = self.wanted.iter().filter(is_missing);
        missing.take(AT_ONCE).cloned().collect()
    }

    /// `changes` is how many there were when somebody began to load it. Another one may have come in the meantime.
    fn put(&mut self, id: Id, loaded: Loaded, changes: u64, cx: &mut App) {
        let small = Small {
            picture: loaded.picture.map(Arc::new),
            has_no_file: loaded.has_no_file,
            is_old: changes != self.changes,
        };
        let before = self.there.insert(id, small);
        drop_it(before, cx);
    }

    /// Only those that nobody wants to see now, and only if there are too many.
    fn make_room(&mut self, cx: &mut App) {
        if self.there.len() <= MOST.max(2 * self.wanted.len()) {
            return;
        }
        let (stay, go): (HashMap<_, _>, HashMap<_, _>) = self
            .there
            .drain()
            .partition(|(id, _)| self.wanted.contains(id));
        self.there = stay;
        for small in go.into_values() {
            drop_it(Some(small), cx);
        }
    }

    /// Or the graphics card keeps them for as long as the app runs.
    pub fn drop_all(&mut self, cx: &mut App) {
        self.wanted.clear();
        for (_, small) in self.there.drain() {
            drop_it(Some(small), cx);
        }
    }

    #[cfg(test)]
    pub fn pictures(&self) -> Vec<Arc<RenderImage>> {
        let all = self.there.values();
        all.filter_map(|small| small.picture.clone()).collect()
    }
}

fn drop_it(small: Option<Small>, cx: &mut App) {
    if let Some(picture) = small.and_then(|small| small.picture) {
        cx.drop_image(picture, None);
    }
}

impl LibraryWindow {
    /// These can be seen now, or soon.
    pub(super) fn want_small(&mut self, wanted: Vec<Id>, cx: &mut Context<Self>) {
        self.small.wanted = wanted;
        self.load_small(cx);
    }

    fn load_small(&mut self, cx: &mut Context<Self>) {
        if self.small.loads {
            return;
        }
        let next = self.small.next();
        if next.is_empty() {
            return;
        }
        self.small.loads = true;
        let changes = self.small.changes;
        let ids = next.clone();
        let loaded = in_background(
            &self.pictures,
            move |pictures| {
                let small = |id: &Id| {
                    let small = pictures.small(id).map(Arc::unwrap_or_clone);
                    Loaded {
                        picture: small.and_then(for_the_screen),
                        has_no_file: pictures.is_gone(id),
                    }
                };
                Ok(ids.iter().map(small).collect::<Vec<_>>())
            },
            cx,
        );
        cx.spawn(async move |this, cx| {
            // After a fault they have none, or it would be tried for ever.
            let none = || {
                let nothing = next.iter().map(|_| Loaded {
                    picture: None,
                    has_no_file: false,
                });
                nothing.collect()
            };
            let loaded = loaded.await.unwrap_or_else(|_| none());
            let _ = this.update(cx, |this, cx| {
                this.small.loads = false;
                for (id, loaded) in next.into_iter().zip(loaded) {
                    this.small.put(id, loaded, changes, cx);
                }
                this.small.make_room(cx);
                this.load_small(cx);
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Somebody hid something while it came from the disk, so it shows what is hidden by now.
    #[gpui::test]
    fn one_that_changed_on_its_way_is_loaded_again(cx: &mut gpui::TestAppContext) {
        let id = Id::read("20270101-104207").unwrap();
        let nothing = || Loaded {
            picture: None,
            has_no_file: false,
        };
        let mut small = SmallPictures {
            wanted: vec![id.clone()],
            ..SmallPictures::default()
        };
        let begins = small.changes;
        small.may_have_changed();
        cx.update(|cx| small.put(id.clone(), nothing(), begins, cx));
        assert_eq!(small.next(), std::slice::from_ref(&id));
        let begins = small.changes;
        cx.update(|cx| small.put(id, nothing(), begins, cx));
        assert!(small.next().is_empty());
    }
}
