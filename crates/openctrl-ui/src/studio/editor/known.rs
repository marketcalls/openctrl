//! What the editor shows of the library, and the styles and pictures that the person keeps for it. The window asks for all of that on
//! the UI thread, so it is fetched before, in the background.

use super::Studio;
use crate::photo::{self, Fonts, KeptStyle, LastPicture, OwnPicture};
use crate::studio::{Card, Pictures};
use futures::FutureExt;
use futures::future::Shared;
use gpui::{Context, Task};
use openctrl_core::album::{Id, Kind, Search, Time};
use openctrl_picture::{OwnStyle, Pixmap, own_styles_as_text, read_own_styles};
use std::collections::HashMap;
use std::sync::Arc;

/// So many fit into the row below the picture.
const LAST: usize = 12;
/// Of the styles that were kept without one.
const FIRST_SET: &str = "My styles";

#[derive(Default)]
pub struct Known {
    last: Vec<(Card, Arc<Pixmap>)>,
    /// Each picture keeps its place in here, so that a press means the one that stood there.
    numbers: Vec<Id>,
    pub own: Own,
}

/// What belongs to the person, and to no picture.
#[derive(Clone, Default)]
pub struct Own {
    pub pictures: Vec<OwnPicture>,
    pub styles: Vec<KeptStyle>,
    /// They could not be read. Then none may be kept either, because that would replace the others.
    pub no_styles: Option<String>,
}

impl Own {
    /// For the background.
    pub fn read(pictures: &dyn Pictures) -> Own {
        let styles = pictures.own_styles().and_then(|text| match text.trim() {
            "" => Ok(Vec::new()),
            _ => read_own_styles(&text),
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
            styles: styles.into_iter().map(KeptStyle::from).collect(),
            no_styles,
        }
    }
}

impl From<OwnStyle> for KeptStyle {
    fn from(own: OwnStyle) -> KeptStyle {
        let has_set = !own.set.trim().is_empty();
        KeptStyle {
            name: own.name,
            set: if has_set { own.set } else { FIRST_SET.into() },
            tool: own.tool,
            style: own.style,
        }
    }
}

/// As the library keeps them.
pub fn as_text(styles: &[KeptStyle]) -> String {
    let own = styles.iter().cloned().map(|kept| OwnStyle {
        name: kept.name,
        set: kept.set,
        tool: kept.tool,
        style: kept.style,
    });
    own_styles_as_text(&own.collect::<Vec<_>>())
}

impl Known {
    /// For the row below the picture. `open` is the one on the desk.
    pub fn last_pictures(&self, open: Option<&Id>, now: &Time) -> Vec<LastPicture> {
        let last = self.last.iter().filter_map(|(card, small)| {
            let number = self.numbers.iter().position(|id| *id == card.id)?;
            Some(LastPicture {
                number: u64::try_from(number).ok()?,
                name: card.name.clone(),
                when: photo::day_and_time(&card.taken, now),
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
                if let Ok(own) = own {
                    this.editor.known.borrow_mut().own = own;
                }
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

    /// Another one is in it, or one looks different now.
    pub(super) fn library_has_changed(&mut self, cx: &mut Context<Self>) {
        // The one on the desk is the one that changes.
        let open = self.editor.desk.as_ref().and_then(|desk| desk.id());
        let known: HashMap<Id, Arc<Pixmap>> = {
            let known = self.editor.known.borrow();
            let same = known
                .last
                .iter()
                .filter(|(card, _)| Some(&card.id) != open.as_ref());
            same.map(|(card, small)| (card.id.clone(), small.clone()))
                .collect()
        };
        let last = self.ask(move |pictures| last_of(pictures, &known), cx);
        cx.spawn(async move |this, cx| {
            // Without it only the row below is empty, and the library itself says why.
            let Ok(last) = last.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.editor.window.is_some() || this.editor.opening {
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
            if let Ok(Err(why)) = kept.await {
                let _ = this.update(cx, |this, cx| {
                    this.regrets("I could not keep your styles", why, cx);
                });
            }
        })
        .detach();
    }

    /// The person chooses a file, which is then there for symbols and watermarks.
    pub(super) fn adds_own_picture(&mut self, cx: &mut Context<Self>) {
        let files = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Add".into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(files))) = files.await else {
                return; // they chose none
            };
            let Some(file) = files.into_iter().next() else {
                return;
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
