//! Forgetting the original of a picture, which nobody can take back.
//!
//! The library does it. But the window still knows what was behind the picture, and could bring it back with "undo" or keep it once
//! more. So whatever is left of it from now on is forgotten as well, and then the window starts again with the picture as it looks.

use super::Studio;
use super::keep::{OnDesk, Place};
use crate::photo::{ToWorkOn, is_the_same};
use crate::studio::A_FAULT;
use gpui::Context;
use openctrl_core::album::Id;
use openctrl_picture::Sheet;
use std::rc::Rc;

const NOT_FORGOTTEN: &str = "I could not forget its original";
const IS_A_FILE: &str =
    "This picture is a file of yours, and I keep no original of it. The file stays as it is.";

impl Studio {
    /// Of the picture in the window.
    pub(super) fn editor_forgets_original(&mut self, cx: &mut Context<Self>) {
        let Some((desk, sheet)) = self.on_desk(cx) else {
            return;
        };
        if desk.is_file() {
            return self.says(IS_A_FILE, cx);
        }
        // A new one may be on its way into the library, and has no id before.
        let left = self.leaves(&desk, sheet, cx);
        cx.spawn(async move |this, cx| {
            let left = left.await;
            let _ = this.update(cx, |this, cx| match (left, desk.id()) {
                (Ok(_), Some(id)) => this.forgets_original(id, cx),
                (Ok(_), None) => this.regrets(NOT_FORGOTTEN, A_FAULT.into(), cx),
                (Err(why), _) => this.regrets(NOT_FORGOTTEN, why, cx),
            });
        })
        .detach();
    }

    /// Of any picture in the library, whether or not it is open.
    pub(in crate::studio) fn forgets_original(&mut self, id: Id, cx: &mut Context<Self>) {
        let which = id.clone();
        let told = self.ask_as_left(move |library| library.forget_original(&which), cx);
        let desk = self.in_memory(&id, cx).map(|(desk, _)| desk);
        if let Some(desk) = &desk {
            desk.forgets(true);
        }
        cx.spawn(async move |this, cx| {
            let told = told.await;
            let _ = this.update(cx, |this, cx| {
                match told {
                    Ok(told) => this.says(told, cx),
                    Err(why) => {
                        if let Some(desk) = &desk {
                            desk.forgets(false);
                        }
                        return this.regrets(NOT_FORGOTTEN, why, cx);
                    }
                }
                this.pictures_have_changed(Some(&id), cx);
                if let Some(desk) = desk {
                    this.starts_again(desk, id, cx);
                }
            });
        })
        .detach();
    }

    /// With the picture as it is in the library now, if it is still in the window.
    fn starts_again(&mut self, desk: Rc<OnDesk>, id: Id, cx: &mut Context<Self>) {
        let pictures = self.pictures.clone();
        cx.spawn(async move |this, cx| {
            loop {
                let (pictures, id) = (pictures.clone(), id.clone());
                let opens = async move {
                    let sheet = pictures.open(&id)?;
                    let original = pictures.original(&id).ok().flatten();
                    Ok(ToWorkOn { sheet, original })
                };
                // First everything of it that is on its way, and then how it is.
                let opened = this.update(cx, |this, cx| {
                    let (_, now) = this.on_desk(cx).filter(|(now, _)| Rc::ptr_eq(now, &desk))?;
                    let left = this.leaves(&desk, now.clone(), cx);
                    Some((now, left, this.in_turn(opens, cx)))
                });
                let Ok(Some((before, left, opened))) = opened else {
                    return; // it is closed, or another one is there
                };
                if left.await.is_err() {
                    return; // what was done last is only here, and goes with the next try
                }
                let opened = opened.await.unwrap_or_else(|_| Err(A_FAULT.into()));
                let is_over =
                    this.update(cx, |this, cx| this.shows_flat(&desk, &before, opened, cx));
                if is_over.unwrap_or(true) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Whether nothing is left to do. If somebody has gone on with the picture meanwhile, it has to be forgotten once more.
    fn shows_flat(
        &mut self,
        desk: &Rc<OnDesk>,
        before: &Sheet,
        flat: Result<ToWorkOn, String>,
        cx: &mut Context<Self>,
    ) -> bool {
        let now = self.on_desk(cx).filter(|(now, _)| Rc::ptr_eq(now, desk));
        let (Some((_, now)), Some(id)) = (now, desk.id()) else {
            return true;
        };
        let flat = match flat {
            Ok(flat) => flat,
            Err(why) => {
                // Nothing may go on with what is forgotten.
                self.in_window(cx, |_, window, _| window.remove_window());
                self.regrets(super::NOT_OPENED, why, cx);
                return true;
            }
        };
        if !is_the_same(before, &now) {
            return false;
        }
        let new = Rc::new(OnDesk::new(Place::Kept(id)));
        new.is_like(flat.sheet.clone());
        let host = self.host_of(&new, cx);
        self.editor.desk = Some(new);
        self.editor.asked = None; // the marks that it knows are gone
        self.in_window(cx, |photo, window, cx| photo.show(flat, host, window, cx));
        self.last_look_again(None, cx);
        true
    }
}
