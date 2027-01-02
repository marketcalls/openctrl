//! The video that was kept or thrown away a moment ago: the line that says so, its buttons, and everything that can be said about it.

use super::{COPY, OPEN};
use crate::studio::{Deletion, Part, SaveFilm, Studio};
use gpui::Context;
use openctrl_core::Wish;
use openctrl_core::album::Id;
use openctrl_core::film::{During, during};

impl Studio {
    /// The bar belongs to a task while that runs, and nobody may miss that their video is there. So it waits.
    pub(super) fn filming_offers(&mut self, id: Id, text: String, cx: &mut Context<Self>) {
        self.when_no_task_runs(cx, move |this, _| {
            this.filming.kept = Some(id);
            this.offers_one_of(text, &[COPY, OPEN], Part::Filming);
        });
    }

    /// The same: nobody can undo what they were not told.
    pub(super) fn filming_ended_in_the_trash(
        &mut self,
        deletion: Deletion,
        cx: &mut Context<Self>,
    ) {
        self.pictures_have_changed(None, cx);
        self.when_no_task_runs(cx, move |this, _| {
            this.filming.thrown_away = Some(deletion.number);
            this.offers(deletion.told, "Undo", Part::Filming);
        });
    }

    /// What can be done with the video that the bar offers at this moment, although no button says so: "save it", "throw it away".
    pub fn offer_hears(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        if texts
            .clone()
            .any(|text| during(text) == Some(During::ThrowAway))
        {
            return self.throws_kept_away(cx);
        }
        let how = texts.find_map(|text| SaveFilm::read(text));
        let Some((id, how)) = how.and_then(|how| Some((self.takes_offered(cx)?, how))) else {
            return false;
        };
        self.saves_video(id, how, cx);
        true
    }

    /// Nothing if it is not offered any more, or if they work in a window of openctrl, because then they mean what is open there.
    fn takes_offered(&mut self, cx: &mut Context<Self>) -> Option<Id> {
        let is_offered = self.chooses == Some(Part::Filming) && self.in_use(cx).is_none();
        let kept = self.filming.kept.take_if(|_| is_offered)?;
        self.knows_that_it_is_over();
        Some(kept)
    }

    pub(super) fn throws_kept_away(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.takes_offered(cx) else {
            return false;
        };
        let deletion = self.ask(move |pictures| pictures.delete(&[id]), cx);
        cx.spawn(async move |this, cx| {
            let deletion = deletion.await;
            let _ = this.update(cx, |this, cx| match deletion {
                Ok(deletion) => this.filming_ended_in_the_trash(deletion, cx),
                Err(why) => this.regrets("I could not delete it", why, cx),
            });
        })
        .detach();
        true
    }

    /// They pressed something about the video that was kept, so what they say now is not for it any more.
    fn knows_that_it_is_over(&self) {
        if let Some(film) = self.films.running() {
            film.set_unnoticed(None);
        }
    }

    /// The button with this place in the last offer.
    pub(in crate::studio) fn filming_presses(&mut self, button: usize, cx: &mut Context<Self>) {
        self.knows_that_it_is_over();
        match (button, self.filming.kept.take()) {
            (0, Some(id)) => self.copies_video(id, cx),
            (1, Some(id)) => self.cuts(id, cx),
            _ => {}
        }
    }

    /// What was thrown away comes back into the library.
    pub(in crate::studio) fn filming_takes_back(&mut self, cx: &mut Context<Self>) {
        let Some(number) = self.filming.thrown_away.take() else {
            return;
        };
        let back = self.ask(move |pictures| pictures.bring_back(number).told, cx);
        cx.spawn(async move |this, cx| {
            let back = back.await;
            let _ = this.update(cx, |this, cx| {
                match back {
                    Ok(told) => this.says(told),
                    Err(why) => this.regrets("I could not take it back", why, cx),
                }
                this.pictures_have_changed(None, cx);
            });
        })
        .detach();
    }
}
