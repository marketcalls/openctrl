//! Brings the bar and the windows for pictures together.

use super::{Overlay, Slot, State};
use crate::bar::Bar;
use crate::place::{self, Display};
use crate::studio::{InFront, SaysBeside, Studio};
use crate::voice::{Aside, Asks, AtWork, Moment};
use futures::StreamExt;
use gpui::{App, Context, Entity, Pixels, Point};
use openctrl_core::album::{Does, Find, Search};
use openctrl_core::film::{self, Record};
use openctrl_core::taking::{Take, What};
use openctrl_core::{ForStudio, Scene};
use std::time::Instant;

impl Overlay {
    /// Once, before the person can do anything.
    pub fn works_with(&mut self, studio: Entity<Studio>, cx: &mut Context<Self>) {
        cx.subscribe(&studio, |this, _, _: &InFront, cx| {
            this.settings_are_in_front(cx);
            // Whoever speaks without a key keeps the bar, and the dark window would lie over it.
            if let Some(corner) = this.corner_over_area(cx) {
                this.place_after(move |this, _, _| this.corner = corner, cx);
            }
        })
        .detach();
        cx.subscribe(&studio, |this, _, told: &SaysBeside, cx| {
            if let Slot::Open { window, .. } = this.slot {
                let _ = window.update(cx, |bar, _, cx| bar.is_told(told.0.clone(), cx));
            }
        })
        .detach();
        self.studio = Some(studio);
        self.tell_bar_about_studio(cx);
    }

    pub(super) fn tell_bar_about_studio(&mut self, cx: &mut Context<Self>) {
        if let (Slot::Open { window, .. }, Some(studio)) = (&self.slot, self.studio.clone()) {
            // Not before, or what it has to say at the start would find nobody who looks.
            if let Some(lines) = studio.update(cx, |studio, _| studio.lines()) {
                self.show_lines(lines, cx);
            }
            let _ = window.update(cx, |bar, _, _| bar.works_with(studio.clone()));
            if let Ok(bar) = window.entity(cx) {
                lets_studio_wait_for(&bar, &studio, cx);
            }
        }
        self.goes_on_after_recording(cx);
    }

    /// Nobody may end openctrl by itself meanwhile, or a video would be cut short.
    pub fn records_or_saves(&self, cx: &App) -> bool {
        let studio = self.studio.as_ref();
        studio.is_some_and(|studio| studio.read(cx).is_at_work())
    }

    /// A recording can end while the bar is closed, and what they want with the video needs no bar. For anything else it comes.
    pub(super) fn studio_hears_aside(&mut self, moment: &Moment, cx: &mut Context<Self>) {
        let (Moment::Aside(Aside::EndsAnd(wish)), Some(studio)) = (moment, &self.studio) else {
            return;
        };
        if studio.update(cx, |it, cx| it.ends_recording_and(wish.clone(), cx)) {
            return;
        }
        self.after_recording = Some(wish.clone());
        if self.wanted == State::Hidden {
            self.want(State::Watching, cx);
        }
        self.goes_on_after_recording(cx);
    }

    /// As soon as there is a bar.
    fn goes_on_after_recording(&mut self, cx: &mut Context<Self>) {
        let Slot::Open { window, .. } = self.slot else {
            return;
        };
        if let Some(wish) = self.after_recording.take() {
            let _ = window.update(cx, |bar, window, cx| {
                bar.hear(Moment::Over(wish), window, cx);
            });
        }
    }

    /// For the ears. The question which app to open comes before any task.
    pub fn at_work(&self, cx: &App) -> AtWork {
        let shown = match self.slot {
            Slot::Open { window, .. } => window.read(cx).ok().and_then(Bar::scene),
            _ => None,
        };
        let asks = match shown {
            Some(Scene::Question {
                choices,
                by_voice,
                write: false,
                ..
            }) => Some(Asks {
                choices: choices.clone(),
                by_voice: *by_voice,
            }),
            _ => None,
        };
        let studio = self.studio.as_ref();
        AtWork {
            task: self.is_working() || matches!(shown, Some(Scene::Question { .. })),
            other: studio.is_some_and(|studio| studio.read(cx).can_stop(cx)),
            asks,
        }
    }

    fn corner_over_area(&self, cx: &App) -> Option<Point<Pixels>> {
        self.studio.as_ref()?.read(cx).corner_of_bar(cx)
    }

    /// Where the bar comes: where it always does, or above the bar for taking while an area is chosen.
    pub(super) fn opens_at(
        &self,
        displays: &[Display],
        pointer: Point<Pixels>,
        cx: &App,
    ) -> Point<Pixels> {
        let over_area = self.corner_over_area(cx);
        over_area.unwrap_or_else(|| place::open_at(displays, pointer, self.moved))
    }

    /// The bar stays until its window is in front. Otherwise the app from before would come back in front of it.
    pub(super) fn opens_in_studio(&mut self, what: ForStudio, cx: &mut Context<Self>) {
        if let Some(studio) = self.studio.clone() {
            self.asked_for_settings = true;
            studio.update(cx, |studio, cx| studio.opens(what, cx));
        }
    }

    /// The way with the mouse, so it also chooses with the mouse what will be in it.
    pub fn takes_picture(&mut self, cx: &mut Context<Self>) {
        if let Some(studio) = &self.studio {
            studio.update(cx, |studio, _| {
                studio.takes(&Take::of(What::AreaByHand), "");
            });
        }
    }

    pub fn takes_video(&mut self, cx: &mut Context<Self>) {
        let record = Record::of(film::What::AreaByHand);
        self.opens_in_studio(ForStudio::ChooseAreaOfVideo(record), cx);
    }

    /// Somebody called openctrl then, and a video that plays would only disturb them.
    pub(super) fn hushes_player(&self, since: Instant, cx: &mut Context<Self>) {
        if let Some(studio) = self.studio.clone() {
            studio.update(cx, |studio, cx| studio.is_made_silent(since, cx));
        }
    }

    pub fn stops_recording(&self, cx: &App) {
        if let Some(studio) = &self.studio {
            studio.read(cx).stops_recording();
        }
    }

    pub fn shows_pictures(&mut self, cx: &mut Context<Self>) {
        let all = Find {
            does: Does::Show(Search::default()),
            only_here: false,
        };
        self.opens_in_studio(ForStudio::Find(all), cx);
    }

    /// As for a coding agent: the bar comes by itself as soon as there is a scene.
    fn show_lines(&self, mut lines: crate::studio::Lines, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            while let Some(scenes) = lines.next().await {
                let window = this.update(cx, |this, _| {
                    this.asked_for_settings = false; // a line came instead of a window
                    match this.slot {
                        Slot::Open { window, .. } => Some(window),
                        _ => None,
                    }
                });
                if let Ok(Some(window)) = window {
                    let _ = window.update(cx, |bar, window, cx| {
                        bar.follow_studio(scenes, window, cx);
                    });
                }
            }
        })
        .detach();
    }
}

/// What a task shows stays there until it is read, whatever the studio has to say meanwhile.
fn lets_studio_wait_for(bar: &Entity<Bar>, studio: &Entity<Studio>, cx: &mut Context<Overlay>) {
    let tells = studio.clone();
    cx.observe(bar, move |_, bar, cx| {
        let shows = bar.read(cx).shows_of_task();
        tells.update(cx, |studio, _| studio.task_shows(shows));
    })
    .detach();
    let tells = studio.clone();
    cx.observe_release(bar, move |_, _, cx| {
        tells.update(cx, |studio, _| studio.task_shows(None));
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::State;
    use crate::overlay::reading::DONE_STAYS;
    use crate::studio::tests::Desk;
    use crate::voice::NoService;
    use gpui::TestAppContext;
    use openctrl_core::Scene;

    /// Then the bar makes room. The app from before must not come back in front of the window.
    #[gpui::test]
    fn the_bar_leaves_for_a_window_that_was_asked_for(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let wanted = |cx: &TestAppContext| desk.overlay.read_with(cx, |it, _| it.wanted);
        let comes_to_the_front = |cx: &mut TestAppContext| {
            desk.studio.update(cx, |_, cx| cx.emit(InFront));
            cx.run_until_parked();
        };
        desk.says("what the AI says", cx);
        let orders = Scene::Studio(ForStudio::Orders("nothing".into()));
        desk.engine_shows(orders, cx);
        // Only a line came of it.
        assert_eq!(wanted(cx), State::Watching);
        comes_to_the_front(cx);
        assert_eq!(wanted(cx), State::Watching, "they still read it");
        desk.overlay
            .update(cx, |it, _| it.asked_for_settings = true);
        comes_to_the_front(cx);
        assert_eq!(wanted(cx), State::Hidden);
    }

    /// "Open my pictures", said with the keys held. The reason comes right after the words, the window a moment later, and nobody says
    /// it a second time.
    #[gpui::test]
    fn whoever_opens_a_window_can_read_that_the_service_does_not_work(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let wanted = |cx: &TestAppContext| desk.overlay.read_with(cx, |it, _| it.wanted);
        desk.says("open my pictures", cx);
        let orders = Scene::Studio(ForStudio::Orders("nothing".into()));
        desk.engine_shows(orders, cx);
        let refused = Moment::Instead(NoService::KeyRefused);
        assert!(desk.overlay.update(cx, |it, cx| it.hear(refused, cx)));
        desk.overlay
            .update(cx, |it, _| it.asked_for_settings = true);
        desk.studio.update(cx, |_, cx| cx.emit(InFront));
        cx.run_until_parked();
        assert_eq!(wanted(cx), State::Watching);
        cx.executor().advance_clock(DONE_STAYS);
        cx.run_until_parked();
        assert_eq!(wanted(cx), State::Watching, "it is a long line");
        cx.executor().advance_clock(DONE_STAYS * 2);
        cx.run_until_parked();
        assert_eq!(wanted(cx), State::Hidden);
    }
}
