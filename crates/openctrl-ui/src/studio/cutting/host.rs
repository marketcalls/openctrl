//! What the window for cutting asks the app for. It does so in the middle of its own work, so everything goes through a channel, and the
//! studio does it a moment later. Only the last changes are here at once, see `cutting/keep.rs`.

use super::keep::NotKept;
use crate::editors::{Answer, LastPicture};
use crate::film::{Files, Host, HowLarge, Read};
use crate::studio::last::Row;
use crate::studio::{Films, Pictures, SaveFilm, Studio};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{AppContext, Context};
use openctrl_core::ForStudio;
use openctrl_core::album::{Does, Find, Id, Search};
use openctrl_core::film::{Changes, Format, Millis, Record, Size, Steps, Use, What};
use std::rc::Rc;
use std::sync::Arc;

enum Asks {
    Keep,
    Use(Use, Answer),
    AsPicture(Millis, Answer),
    Read(Millis, Changes, Read),
    Open(u64),
    HowLarge(Format, Size, HowLarge),
    Library,
    Another,
    Tell(String),
    Closed(Files),
}

/// One for each video that is shown.
struct Link {
    id: Id,
    not_kept: NotKept,
    asks: UnboundedSender<Asks>,
    pictures: Arc<dyn Pictures>,
    last: Row,
}

impl Link {
    fn ask(&self, what: Asks) {
        let _ = self.asks.unbounded_send(what); // without a studio, openctrl has ended
    }
}

impl Host for Link {
    fn keep(&self, changes: Changes, steps: Steps) {
        self.not_kept.add(&self.id, changes, steps);
        self.ask(Asks::Keep);
    }

    fn use_it(&self, what: Use, answer: Answer) {
        self.ask(Asks::Use(what, answer));
    }

    fn as_picture(&self, at: Millis, answer: Answer) {
        self.ask(Asks::AsPicture(at, answer));
    }

    fn read(&self, at: Millis, changes: Changes, answer: Read) {
        self.ask(Asks::Read(at, changes, answer));
    }

    fn how_large(&self, format: Format, size: Size, answer: HowLarge) {
        self.ask(Asks::HowLarge(format, size, answer));
    }

    fn last_pictures(&self) -> Vec<LastPicture> {
        self.last.borrow().row(Some(&self.id), &self.pictures.now())
    }

    fn open_picture(&self, number: u64) {
        self.ask(Asks::Open(number));
    }

    fn show_library(&self) {
        self.ask(Asks::Library);
    }

    fn take_another(&self) {
        self.ask(Asks::Another);
    }

    fn now(&self) -> [i32; 6] {
        self.pictures.now()
    }

    fn tell(&self, words: &str) {
        self.ask(Asks::Tell(words.into()));
    }

    fn closed(&self, files: Files) {
        self.ask(Asks::Closed(files));
    }
}

impl Studio {
    /// `time` says which opening of this video it is for.
    pub(super) fn host_of_video(
        &self,
        id: &Id,
        time: usize,
        cx: &mut Context<Self>,
    ) -> Rc<dyn Host> {
        let (asks, mut asked) = unbounded();
        let of = id.clone();
        cx.spawn(async move |this, cx| {
            while let Some(what) = asked.next().await {
                let does = |this: &mut Studio, cx: &mut Context<Studio>| {
                    this.does_for_video(&of, time, what, cx);
                };
                if this.update(cx, does).is_err() {
                    return;
                }
            }
        })
        .detach();
        Rc::new(Link {
            id: id.clone(),
            not_kept: self.cutting.not_kept.clone(),
            asks,
            pictures: self.pictures.clone(),
            last: self.last.clone(),
        })
    }

    fn does_for_video(&mut self, id: &Id, time: usize, what: Asks, cx: &mut Context<Self>) {
        match what {
            Asks::Keep => {
                let kept = self.keeps_video(id, cx);
                cx.spawn(async move |this, cx| {
                    if let Err(why) = kept.await {
                        let _ = this.update(cx, |this, cx| this.tells_not_kept(&why, cx));
                    }
                })
                .detach();
            }
            Asks::Use(what, answer) => {
                self.uses_video(id, what, cx);
                let _ = answer.send(Ok(()));
            }
            Asks::AsPicture(at, answer) => {
                let of = id.clone();
                let picture =
                    self.ask_films_as_left(id, move |films| films.as_picture(&of, at), cx);
                cx.spawn(async move |this, cx| {
                    let picture = picture.await;
                    let _ = answer.send(picture.as_ref().map(drop).map_err(Clone::clone));
                    if let Ok(picture) = picture {
                        let _ = this.update(cx, |this, cx| this.opens_kept(picture, cx));
                    }
                })
                .detach();
            }
            Asks::Read(at, changes, answer) => {
                let (of, one_by_one) = (id.clone(), self.cutting.reading.clone());
                cx.spawn(async move |this, cx| {
                    let _others_wait = one_by_one.lock().await;
                    if answer.is_canceled() {
                        return; // the window shows another moment by now
                    }
                    let read = move |films: &dyn Films| films.read(&of, &changes, at);
                    let read = this.update(cx, |this, cx| this.ask_films(read, cx));
                    if let Ok(read) = read
                        && let Ok(things) = read.await
                    {
                        let _ = answer.send(things);
                    }
                })
                .detach();
            }
            Asks::HowLarge(_, _, answer) if answer.is_canceled() => {}
            Asks::HowLarge(format, size, answer) => {
                let (of, how) = (
                    id.clone(),
                    SaveFilm {
                        name: None,
                        format,
                        size,
                    },
                );
                let large = self.ask_films(move |films| films.how_large(&of, &how), cx);
                cx.background_spawn(async move {
                    if let Ok(large) = large.await {
                        let _ = answer.send(large);
                    }
                })
                .detach();
            }
            Asks::Open(number) => self.opens_one_of_last(number, cx),
            Asks::Library => {
                let find = Find {
                    does: Does::Show(Search::default()),
                    only_here: false,
                };
                self.opens(ForStudio::Find(find), cx);
            }
            Asks::Another => {
                self.opens(
                    ForStudio::ChooseAreaOfVideo(Record::of(What::AreaByHand)),
                    cx,
                );
            }
            Asks::Tell(words) => self.says(words, cx),
            Asks::Closed(files) => self.cutting_left(id, time, files, cx),
        }
    }

    pub(in crate::studio) fn uses_video(&mut self, id: &Id, what: Use, cx: &mut Context<Self>) {
        let id = id.clone();
        let how = |name, format, size| SaveFilm { name, format, size };
        match what {
            Use::Copy => self.copies_video(id, cx),
            Use::Save(format, size) => self.saves_video(id, how(None, format, size), cx),
            Use::SaveAs(name, format, size) => {
                self.saves_video(id, how(Some(name), format, size), cx);
            }
            Use::Insert => self.hands_over_video(None, id, cx),
            Use::Close => {} // the window does that by itself
        }
    }
}
