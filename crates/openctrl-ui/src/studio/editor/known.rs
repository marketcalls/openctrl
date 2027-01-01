//! What the editor shows of the library, and the styles and pictures that the person keeps for it. The window asks for all of that on
//! the UI thread, so it is fetched before, in the background.

use super::Studio;
use crate::day;
use crate::photo::{Fonts, KeptStyle, LastPicture, OwnPicture};
use crate::studio::{Card, NEWER_STYLES, Pictures};
use futures::FutureExt;
use futures::future::Shared;
use gpui::{Context, Task};
use openctrl_core::album::{Id, Kind, Search, Time};
use openctrl_picture::{NotRead, Pixmap, read_styles};
use std::collections::HashMap;
use std::sync::Arc;

/// So many fit into the row below the picture.
const LAST: usize = 12;
const NOT_READ_YET: &str = "Your styles are still being read. Keep this one again in a moment.";

#[derive(Default)]
pub struct Known {
    last: Vec<(Card, Arc<Pixmap>)>,
    /// Each picture keeps its place in here, so that a press means the one that stood there.
    numbers: Vec<Id>,
    /// These look different by now, and the next look at the library brings how.
    changed: Vec<Id>,
    pub own: Own,
}

/// What belongs to the person, and to no picture.
#[derive(Clone)]
pub struct Own {
    pub pictures: Vec<OwnPicture>,
    pub styles: Vec<KeptStyle>,
    /// They are not read yet, or could not be read. Then none may be kept either, because that would replace the others.
    pub no_styles: Option<String>,
}

/// Before anything is read.
impl Default for Own {
    fn default() -> Own {
        Own::without(NOT_READ_YET.into())
    }
}

impl Own {
    fn without(why: String) -> Own {
        Own {
            pictures: Vec::new(),
            styles: Vec::new(),
            no_styles: Some(why),
        }
    }

    /// For the background.
    pub fn read(pictures: &dyn Pictures) -> Own {
        let styles = pictures.own_styles().and_then(|text| match text.trim() {
            "" => Ok(Vec::new()),
            _ => match read_styles(&text) {
                Err(NotRead::Newer) => Err(NEWER_STYLES.into()),
                // `Pictures::keep_own_styles` puts them aside, so there is room for new ones.
                styles => Ok(styles.unwrap_or_default()),
            },
        });
        let names = pictures.own_pictures().into_iter();
        let own = names.filter_map(|name| {
            let picture = pictures.own_picture(&name)?;
            Some(OwnPicture { name, picture })
        });
        let (styles, no_styles) = match styles {
            Ok(styles) => (styles, None),
            Err(why) => (Vec::new(), Some(why)),
        };
        Own {
            pictures: own.collect(),
            styles,
            no_styles,
        }
    }
}

impl Known {
    /// For the row below the picture. `open` is the one on the desk.
    pub fn last_pictures(&self, open: Option<&Id>, now: &Time) -> Vec<LastPicture> {
        let last = self.last.iter().filter_map(|(card, small)| {
            let number = self.numbers.iter().position(|id| *id == card.id)?;
            Some(LastPicture {
                number: u64::try_from(number).ok()?,
                name: card.name.clone(),
                when: day::with_time(&card.taken, now),
                length: None,
                small: small.clone(),
                open: open == Some(&card.id),
            })
        });
        last.collect()
    }

    pub fn id(&self, number: u64) -> Option<Id> {
        self.numbers.get(usize::try_from(number).ok()?).cloned()
    }

    fn learn(&mut self, last: Vec<(Card, Arc<Pixmap>)>) {
        for (card, _) in &last {
            if !self.numbers.contains(&card.id) {
                self.numbers.push(card.id.clone());
            }
        }
        self.last = last;
        self.changed.clear();
    }

    /// The small pictures that need not come from the disk once more. `open` is the one on the desk, which changes again and again.
    fn same(&self, open: Option<&Id>) -> HashMap<Id, Arc<Pixmap>> {
        let last = self.last.iter();
        let same =
            last.filter(|(card, _)| open != Some(&card.id) && !self.changed.contains(&card.id));
        same.map(|(card, small)| (card.id.clone(), small.clone()))
            .collect()
    }
}

/// The newest ones, and how they look. For the background.
fn last_of(
    pictures: &dyn Pictures,
    known: &HashMap<Id, Arc<Pixmap>>,
) -> Result<Vec<(Card, Arc<Pixmap>)>, String> {
    let cards = pictures.search(&Search {
        kind: Some(Kind::Picture),
        most: Some(LAST),
        ..Search::default()
    })?;
    let last = cards.into_iter().filter_map(|card| {
        let small = known.get(&card.id).cloned();
        let small = small.or_else(|| pictures.small(&card.id))?;
        Some((card, small))
    });
    Ok(last.collect())
}

impl Studio {
    /// The fonts, and what belongs to the person. No order is carried out before, or a text would get a wrong size and a style of
    /// the person would not be known. Loaded with the first picture, and let go with the last window.
    pub(super) fn gets_ready(&mut self, cx: &mut Context<Self>) -> Shared<Task<()>> {
        if let Some(ready) = &self.editor.ready {
            return ready.clone();
        }
        let fonts: Fonts = self.letters(cx);
        let own = self.ask(|pictures| Ok(Own::read(pictures)), cx);
        let ready = cx.spawn(async move |this, cx| {
            let (letters, own) = (fonts.await, own.await);
            let _ = this.update(cx, |this, cx| {
                this.editor.known.borrow_mut().own = own.unwrap_or_else(Own::without);
                this.in_window(cx, |photo, _, cx| {
                    photo.use_letters(letters, cx);
                    photo.look_again(cx);
                });
            });
        });
        let ready = ready.shared();
        self.editor.ready = Some(ready.clone());
        ready
    }

    /// Another one is in the library, or is open, or `changed` looks different now.
    pub(in crate::studio) fn editor_looks_again(
        &mut self,
        changed: Option<&Id>,
        cx: &mut Context<Self>,
    ) {
        if !self.editor.is_open() {
            return;
        }
        let open = self.editor.desk.as_ref().and_then(|desk| desk.id());
        let same = {
            let mut known = self.editor.known.borrow_mut();
            known.changed.extend(changed.cloned());
            known.same(open.as_ref())
        };
        self.editor.looks += 1;
        let look = self.editor.looks;
        let last = self.ask(move |pictures| last_of(pictures, &same), cx);
        cx.spawn(async move |this, cx| {
            // Without it only the row below is empty, and the library itself says why.
            let Ok(last) = last.await else { return };
            let _ = this.update(cx, |this, cx| {
                // An older one can come later, and knows less.
                if this.editor.is_open() && look == this.editor.looks {
                    this.editor.known.borrow_mut().learn(last);
                    this.in_window(cx, |photo, _, cx| photo.look_again(cx));
                }
            });
        })
        .detach();
    }

    /// A style was added, changed or forgotten. The window shows that already.
    pub(super) fn keeps_styles(&mut self, text: String, cx: &mut Context<Self>) {
        let pictures = self.pictures.clone();
        let kept = self.in_turn(async move { pictures.keep_own_styles(&text) }, cx);
        cx.spawn(async move |this, cx| {
            let Ok(kept) = kept.await else { return };
            let _ = this.update(cx, |this, cx| match kept {
                Ok(Some(told)) => this.says(told),
                Ok(None) => {}
                Err(why) => this.regrets("I could not keep your styles", why, cx),
            });
        })
        .detach();
    }

    /// The person chooses a file, which is then there for symbols and watermarks.
    pub(super) fn adds_own_picture(&mut self, cx: &mut Context<Self>) {
        let file = Self::chooses_file("Add", cx);
        cx.spawn(async move |this, cx| {
            let Some(file) = file.await else {
                return; // they chose none
            };
            let added = this.update(cx, |this, cx| {
                let add = move |pictures: &dyn Pictures| {
                    pictures.add_own_picture(&file)?;
                    Ok(Own::read(pictures))
                };
                this.ask(add, cx)
            });
            let Ok(added) = added else { return };
            let added = added.await;
            let _ = this.update(cx, |this, cx| match added {
                Ok(own) => {
                    this.editor.known.borrow_mut().own.pictures = own.pictures;
                    this.in_window(cx, |photo, _, cx| photo.look_again(cx));
                }
                Err(why) => this.regrets("I could not add this picture", why, cx),
            });
        })
        .detach();
    }
}
