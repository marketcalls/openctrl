//! What is different if the area is for a video: what can be recorded with it, and that nothing begins before the system has the
//! person's word for it.
//!
//! What this part may rely on: [`Studio::chooses_area_of_video`] gets the [`Record`] with everything that was said already. With a
//! [`What::Area`](openctrl_core::film::What::Area) in it, it goes to [`Studio::records`], as soon as no window of this part is on the
//! screen any more, or the dark screen would be in the video. [`Films::there`](crate::studio::Films::there) says what can be recorded,
//! and [`Films::ask_for`](crate::studio::Films::ask_for) lets the system ask for what it does not allow yet.
//!
//! What the others rely on: as for a picture, the screen is never dark for longer than somebody chooses. Nothing is recorded before the
//! person says "start" or presses it.

use super::devices::Next;
use super::{LONGEST_LOOK, Wanted, leaves_screen_for_now};
use crate::studio::Studio;
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use futures::future::{Either, select};
use gpui::{AsyncApp, Context, WeakEntity};
use openctrl_core::film::{Record, Source};

impl Studio {
    /// The person shows the area for this recording, and can change what is recorded with it.
    pub(in crate::studio) fn chooses_area_of_video(
        &mut self,
        record: Record,
        cx: &mut Context<Self>,
    ) {
        let shown = self.ask(|pictures| pictures.shown(), cx);
        self.area_opens_with(shown, Wanted::Video(record), String::new(), cx);
    }

    /// Records as soon as it is known what is there, which is at once most of the time.
    pub(super) fn area_starts(&mut self, time: usize, cx: &mut Context<Self>) {
        let Some(chooser) = self.area.chooser(time) else {
            return;
        };
        chooser.update(cx, |chooser, _| {
            chooser.devices.starts = true;
            let with = chooser.choice.with();
            chooser.devices.names_all(with);
        });
        self.area_looks(time, cx);
    }

    /// Finds out in the background what can be recorded, and lets the system ask for what the person wants of it. Who looks already
    /// sees to what came meanwhile.
    pub(super) fn area_looks(&mut self, time: usize, cx: &mut Context<Self>) {
        let Some(chooser) = self.area.chooser(time) else {
            return;
        };
        let is_looking = |chooser: &mut super::Chooser, _: &mut Context<_>| {
            std::mem::replace(&mut chooser.devices.is_looking, true)
        };
        if chooser.update(cx, is_looking) {
            return;
        }
        cx.spawn(async move |this, cx| {
            loop {
                let limit = cx.background_executor().timer(LONGEST_LOOK);
                let there =
                    this.update(cx, |this, cx| this.ask_films(|films| Ok(films.there()), cx));
                let Ok(there) = there else { return };
                let there = match select(there, limit).await {
                    Either::Left((there, _)) => there.ok(),
                    Either::Right(_) => None,
                };
                let next = this.update(cx, |this, cx| {
                    let chooser = this.area.chooser(time)?;
                    Some(chooser.update(cx, |chooser, _| {
                        let with = chooser.choice.with();
                        chooser.devices.looked(there, with)
                    }))
                });
                match next {
                    Ok(Some(Next::Ask(source))) => Self::area_asks(&this, time, source, cx).await,
                    Ok(Some(Next::Known(why))) => {
                        let is_over = this.update(cx, |this, cx| this.area_knows(time, why, cx));
                        if is_over.unwrap_or(true) {
                            return;
                        }
                    }
                    Ok(None) | Err(_) => return,
                }
            }
        })
        .detach();
    }

    /// The question of the system may come below the dark windows, and then nobody can answer it. So they are away meanwhile.
    async fn area_asks(this: &WeakEntity<Self>, time: usize, source: Source, cx: &mut AsyncApp) {
        let asks = |is_asking: bool, cx: &mut AsyncApp| {
            let windows = this.update(cx, |this, cx| {
                let chooser = this.area.chooser(time)?;
                chooser.update(cx, |it, _| it.devices.is_asking = is_asking);
                this.area.at(time).map(|open| open.windows.clone())
            });
            windows.ok().flatten().unwrap_or_default()
        };
        for window in asks(true, cx) {
            leaves_screen_for_now(window, cx);
        }
        let (answered, mut answer) = unbounded();
        let asked = this.update(cx, |this, cx| {
            let answered = Box::new(move || {
                let _ = answered.unbounded_send(()); // whoever has left hears nothing of it
            });
            this.ask_films(
                move |films| {
                    films.ask_for(source, answered);
                    Ok(())
                },
                cx,
            )
        });
        if let Ok(asked) = asked {
            let _ = asked.await;
            let _ = answer.next().await; // nothing also if nobody asks any more
        }
        asks(false, cx);
        Self::area_covers(this, time, cx);
    }

    /// Whether that was all. Not if the person has named something else meanwhile.
    fn area_knows(&mut self, time: usize, why: Option<String>, cx: &mut Context<Self>) -> bool {
        let Some(chooser) = self.area.chooser(time) else {
            return true;
        };
        let (is_over, starts) = chooser.update(cx, |chooser, cx| {
            cx.notify();
            let devices = &mut chooser.devices;
            let is_over = !devices.has_new_names();
            devices.is_looking = !is_over;
            let starts = is_over && std::mem::take(&mut devices.starts);
            (is_over, starts)
        });
        let screen = chooser.read(cx).devices.refusal(Source::Screen);
        let screen = screen.map(str::to_owned);
        match (starts, screen, chooser.read(cx).wanted()) {
            (true, Some(why), _) | (true, None, Err(why)) => self.says(why, cx),
            // What does not work then stands on the sign.
            (true, None, Ok(wanted)) => self.area_closes(Some(wanted), cx),
            (false, ..) => {
                if let Some(why) = why {
                    self.says(why, cx);
                }
            }
        }
        is_over
    }
}
