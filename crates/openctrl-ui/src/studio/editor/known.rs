//! The styles and pictures that the person keeps for the editor. The window asks for them on the UI thread, so they are fetched before, in
//! the background.

use super::Studio;
use crate::photo::{Fonts, KeptStyle, OwnPicture};
use crate::studio::{NEWER_STYLES, Pictures};
use futures::FutureExt;
use futures::future::Shared;
use gpui::{Context, Task};
use openctrl_picture::{NotRead, read_styles};

const NOT_READ_YET: &str = "Your styles are still being read. Keep this one again in a moment.";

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
                *this.editor.own.borrow_mut() = own.unwrap_or_else(Own::without);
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

    /// A style was added, changed or forgotten. The window shows that already.
    pub(super) fn keeps_styles(&mut self, text: String, cx: &mut Context<Self>) {
        let pictures = self.pictures.clone();
        let kept = self.in_turn(async move { pictures.keep_own_styles(&text) }, cx);
        cx.spawn(async move |this, cx| {
            let Ok(kept) = kept.await else { return };
            let _ = this.update(cx, |this, cx| match kept {
                Ok(Some(told)) => this.says(told, cx),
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
                    this.editor.own.borrow_mut().pictures = own.pictures;
                    this.in_window(cx, |photo, _, cx| photo.look_again(cx));
                }
                Err(why) => this.regrets("I could not add this picture", why, cx),
            });
        })
        .detach();
    }
}
