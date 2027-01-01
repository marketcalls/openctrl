//! What the window for cutting asks the app for. It does so in the middle of its own work, so everything goes through a channel, and the
//! studio does it a moment later, one after the other. So nothing is made of a video before its last changes are kept.

use crate::editors::{Answer, LastPicture};
use crate::engine::AboutVideo;
use crate::film::{Files, Host, HowLarge, Read};
use crate::studio::{Films, Pictures, SaveFilm, Studio};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{AppContext, Context};
use openctrl_core::ForStudio;
use openctrl_core::album::{Does, Find, Id, Search};
use openctrl_core::film::{Changes, Format, Millis, Record, Size, Steps, Use, What};
use std::rc::Rc;
use std::sync::Arc;

const NOT_KEPT: &str = "I could not keep what you did with this video";

enum Asks {
    Keep(Changes, Steps),
    Use(Use, Answer),
    AsPicture(Millis, Answer),
    Read(Millis, Changes, Read),
    #[expect(dead_code, reason = "the settings of “Save” are not drawn yet")]
    HowLarge(Format, Size, HowLarge),
    Library,
    Another,
    Tell(String),
    Closed(Files),
}

/// One for each video that is shown.
struct Link {
    asks: UnboundedSender<Asks>,
    pictures: Arc<dyn Pictures>,
}

impl Link {
    fn ask(&self, what: Asks) {
        let _ = self.asks.unbounded_send(what); // without a studio, openctrl has ended
    }
}

impl Host for Link {
    fn keep(&self, changes: Changes, steps: Steps) {
        self.ask(Asks::Keep(changes, steps));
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

    /// Not there yet: the editor for pictures knows them already, see `editor/known.rs`.
    fn last_pictures(&self) -> Vec<LastPicture> {
        Vec::new()
    }

    fn open_picture(&self, _: u64) {}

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
    pub(super) fn host_of_video(&self, id: &Id, cx: &mut Context<Self>) -> Rc<dyn Host> {
        let (asks, mut asked) = unbounded();
        let id = id.clone();
        cx.spawn(async move |this, cx| {
            // Why the last change is not kept.
            let mut behind = None;
            while let Some(what) = asked.next().await {
                let Asks::Keep(changes, steps) = what else {
                    let why = behind.clone();
                    let does = |this: &mut Studio, cx: &mut Context<Studio>| {
                        this.does_for_video(&id, what, why, cx);
                    };
                    if this.update(cx, does).is_err() {
                        return;
                    }
                    continue;
                };
                let kept = id.clone();
                let keeps = move |films: &dyn Films| films.keep_changes(&kept, &changes, &steps);
                let Ok(keeps) = this.update(cx, |this, cx| this.ask_films(keeps, cx)) else {
                    return;
                };
                behind = keeps.await.err();
                let _ = this.update(cx, |this, cx| match &behind {
                    Some(why) => this.regrets(NOT_KEPT, why.clone(), cx),
                    None => this.pictures_have_changed(Some(&id), cx),
                });
            }
        })
        .detach();
        Rc::new(Link {
            asks,
            pictures: self.pictures.clone(),
        })
    }

    /// `behind` says why its last change is not kept. Then nothing is made of it, because it could show what was hidden a moment ago.
    fn does_for_video(
        &mut self,
        id: &Id,
        what: Asks,
        behind: Option<String>,
        cx: &mut Context<Self>,
    ) {
        match (what, behind) {
            (Asks::Use(_, answer) | Asks::AsPicture(_, answer), Some(why)) => {
                let _ = answer.send(Err(why));
            }
            (Asks::Use(what, answer), None) => {
                self.uses_video(id, what, cx);
                let _ = answer.send(Ok(()));
            }
            (Asks::AsPicture(at, answer), None) => {
                let of = id.clone();
                let picture = self.ask_films(move |films| films.as_picture(&of, at), cx);
                cx.spawn(async move |this, cx| {
                    let picture = picture.await;
                    let _ = answer.send(picture.as_ref().map(drop).map_err(Clone::clone));
                    if let Ok(picture) = picture {
                        let _ = this.update(cx, |this, cx| this.opens_kept(picture, cx));
                    }
                })
                .detach();
            }
            (Asks::Read(at, changes, answer), _) => {
                let of = id.clone();
                let read = self.ask_films(move |films| films.read(&of, &changes, at), cx);
                cx.background_spawn(async move {
                    if let Ok(things) = read.await {
                        let _ = answer.send(things);
                    }
                })
                .detach();
            }
            (Asks::HowLarge(format, size, answer), _) => {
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
            (Asks::Library, _) => {
                let find = Find {
                    does: Does::Show(Search::default()),
                    only_here: false,
                };
                self.opens(ForStudio::Find(find), cx);
            }
            (Asks::Another, _) => {
                self.opens(
                    ForStudio::ChooseAreaOfVideo(Record::of(What::AreaByHand)),
                    cx,
                );
            }
            (Asks::Tell(words), _) => self.says(words),
            (Asks::Closed(files), _) => self.cutting_left(id, files, cx),
            (Asks::Keep(..), _) => {} // the loop has done it
        }
    }

    fn uses_video(&mut self, id: &Id, what: Use, cx: &mut Context<Self>) {
        let id = id.clone();
        let how = |name, format, size| SaveFilm { name, format, size };
        match what {
            Use::Copy => self.copies_video(id, cx),
            Use::Save(format, size) => self.saves_video(id, how(None, format, size), cx),
            Use::SaveAs(name, format, size) => {
                self.saves_video(id, how(Some(name), format, size), cx);
            }
            Use::Insert => {
                let show = self.show();
                self.engine.video(AboutVideo::Insert(id), show);
            }
            Use::Close => {} // the window does that by itself
        }
    }
}
