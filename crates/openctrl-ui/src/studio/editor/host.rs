//! What the window of the editor asks the app for. It does so in the middle of its own work, so everything goes through a channel, and
//! the studio does it a moment later.

use super::Studio;
use super::keep::OnDesk;
use super::known::Known;
use crate::on_its_way::{Leaving, OnItsWay};
use crate::photo::{Another, Answer, Brought, Host, KeptStyle, LastPicture, OwnPicture};
use crate::studio::{AsLeft, Finished, Pictures, SaveAs, Told};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{AppContext, Context, Task};
use openctrl_core::album::{Does, Find, Kind, Search};
use openctrl_core::editor::{Order, Use};
use openctrl_core::taking::{Take, What};
use openctrl_core::{ForStudio, Wish};
use openctrl_picture::{Done, Pixmap, Sheet, write_styles};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

const NO_SUCH_PICTURE: &str =
    "There is no such picture in your pictures. Say “my pictures” to see all of them.";
const ONLY_PICTURES: &str =
    "That is a video, and only a picture can be put into another one. Say the number of a picture.";

/// Everything that takes a moment or concerns the rest of openctrl.
enum Asks {
    Use(Use, Sheet, Arc<Pixmap>, OnItsWay, Answer),
    Send(Wish, Sheet, Arc<Pixmap>, OnItsWay),
    CopyWords(String),
    Open(u64),
    Library,
    Another,
    KeepStyles(String),
    AddOwnPicture,
    Bring(Another, Brought),
    WentOn(Vec<Done>),
    Tell(String),
    Closed(Sheet),
}

/// One for each picture that is shown.
struct Link {
    asks: UnboundedSender<Asks>,
    desk: Rc<OnDesk>,
    known: Rc<RefCell<Known>>,
    leaving: Leaving,
    pictures: Arc<dyn Pictures>,
}

impl Link {
    fn ask(&self, what: Asks) {
        let _ = self.asks.unbounded_send(what); // without a studio, openctrl has ended
    }
}

impl Host for Link {
    fn begins_to_leave(&self) -> OnItsWay {
        self.leaving.begins()
    }

    fn use_it(&self, what: Use, sheet: Sheet, picture: Arc<Pixmap>, way: OnItsWay, answer: Answer) {
        self.ask(Asks::Use(what, sheet, picture, way, answer));
    }

    fn send(&self, wish: Wish, sheet: Sheet, picture: Arc<Pixmap>, way: OnItsWay) {
        self.ask(Asks::Send(wish, sheet, picture, way));
    }

    fn copy_words(&self, words: String, _: Answer) {
        self.ask(Asks::CopyWords(words));
    }

    fn last_pictures(&self) -> Vec<LastPicture> {
        let (open, now) = (self.desk.id(), self.now());
        self.known.borrow().last_pictures(open.as_ref(), &now)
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

    fn own_styles(&self) -> Vec<KeptStyle> {
        self.known.borrow().own.styles.clone()
    }

    fn keep_styles(&self, styles: &[KeptStyle]) -> Result<(), String> {
        let own = &mut self.known.borrow_mut().own;
        if let Some(why) = &own.no_styles {
            return Err(why.clone());
        }
        own.styles = styles.to_vec();
        self.ask(Asks::KeepStyles(write_styles(styles)));
        Ok(())
    }

    fn own_pictures(&self) -> Vec<OwnPicture> {
        self.known.borrow().own.pictures.clone()
    }

    fn add_own_picture(&self) {
        self.ask(Asks::AddOwnPicture);
    }

    fn bring_picture(&self, which: Another, answer: Brought) {
        self.ask(Asks::Bring(which, answer));
    }

    fn went_on(&self, done: Vec<Done>) {
        self.ask(Asks::WentOn(done));
    }

    fn now(&self) -> [i32; 6] {
        self.pictures.now()
    }

    fn tell(&self, words: &str) {
        self.ask(Asks::Tell(words.into()));
    }

    fn closed(&self, sheet: Sheet) {
        self.ask(Asks::Closed(sheet));
    }
}

fn finished(sheet: &Sheet, picture: Arc<Pixmap>) -> Finished {
    Finished {
        picture,
        scale: sheet.scale,
        about: sheet.about.clone(),
    }
}

impl Studio {
    pub(super) fn host_of(&self, desk: &Rc<OnDesk>, cx: &mut Context<Self>) -> Rc<dyn Host> {
        let (asks, mut asked) = unbounded();
        let on_desk = desk.clone();
        cx.spawn(async move |this, cx| {
            while let Some(what) = asked.next().await {
                let done = this.update(cx, |this, cx| this.does_for_window(&on_desk, what, cx));
                if done.is_err() {
                    return;
                }
            }
        })
        .detach();
        Rc::new(Link {
            asks,
            desk: desk.clone(),
            known: self.editor.known.clone(),
            leaving: self.leaving.clone(),
            pictures: self.pictures.clone(),
        })
    }

    fn does_for_window(&mut self, desk: &Rc<OnDesk>, what: Asks, cx: &mut Context<Self>) {
        match what {
            // The person heard "Stopped" already.
            Asks::Use(.., way, _) | Asks::Send(.., way) if way.is_stopped() => {}
            Asks::Use(Use::Print, sheet, picture, way, _) => {
                self.prints(finished(&sheet, picture), way, cx);
            }
            Asks::Use(what, sheet, picture, _, answer) => {
                let finished = finished(&sheet, picture);
                self.uses(desk, what, sheet, finished, answer, cx);
            }
            Asks::Send(wish, sheet, picture, _) => {
                let finished = finished(&sheet, picture);
                let show = self.show();
                self.engine.send(&wish, &finished, show);
            }
            Asks::CopyWords(words) => {
                let told = self.ask(move |pictures| pictures.copy_words(&words), cx);
                self.tells("I could not copy the words", told, cx);
            }
            Asks::Open(number) => {
                let id = self.editor.known.borrow().id(number);
                if let Some(id) = id {
                    self.opens_kept(id, cx);
                }
            }
            Asks::Library => {
                let find = Find {
                    does: Does::Show(Search::default()),
                    only_here: false,
                };
                self.opens(ForStudio::Find(find), cx);
            }
            Asks::Another => self.takes(&Take::of(What::AreaByHand), ""),
            Asks::KeepStyles(text) => self.keeps_styles(text, cx),
            Asks::AddOwnPicture => self.adds_own_picture(cx),
            Asks::Bring(Another::File, answer) => self.brings_file(answer, cx),
            Asks::Bring(Another::Last, answer) => self.brings(desk, None, answer, cx),
            Asks::Bring(Another::Number(number), answer) => {
                self.brings(desk, Some(number), answer, cx);
            }
            Asks::WentOn(done) => {
                self.came_of(&done, &[]);
                self.hears_what_waits(cx); // the next sentence may have waited for that
            }
            Asks::Tell(words) => self.says(words),
            Asks::Closed(sheet) => self.window_closed(desk, sheet, cx),
        }
    }

    /// What was asked for with the finished picture. Each ends with one line.
    fn uses(
        &mut self,
        desk: &Rc<OnDesk>,
        what: Use,
        sheet: Sheet,
        finished: Finished,
        answer: Answer,
        cx: &mut Context<Self>,
    ) {
        match what {
            Use::Copy => {
                let told = self.ask(move |pictures| pictures.copy(&finished), cx);
                self.tells("I could not copy the picture", told, cx);
            }
            Use::Save(format) => {
                let how = SaveAs { name: None, format };
                self.saves(desk, sheet, finished, how, answer, cx);
            }
            Use::SaveAs(name, format) => {
                let how = SaveAs {
                    name: Some(name),
                    format,
                };
                self.saves(desk, sheet, finished, how, answer, cx);
            }
            Use::Insert => {
                (self.editor.inserted, self.inserted) = (Rc::downgrade(desk), desk.id());
                let show = self.show();
                self.engine.insert(&finished, show);
            }
            // The printer has its own way, and the others need no picture, so the window does not send them here.
            Use::Print | Use::CopyWords | Use::Close => {}
        }
    }

    /// Whether the picture that went to another app last is still open, and goes there once more.
    pub(in crate::studio) fn editor_inserts_again(&mut self, cx: &mut Context<Self>) -> bool {
        let desk = self.editor.inserted.upgrade();
        // One of the library may have gone there since.
        let is_last = |desk: &OnDesk| self.inserted.is_none() || desk.id() == self.inserted;
        let is_it = |desk: &Rc<OnDesk>| self.is_on_desk(desk) && is_last(desk);
        if !desk.as_ref().is_some_and(is_it) {
            return false;
        }
        let insert = vec![Order::Use(Use::Insert)];
        let done = self.in_window(cx, |photo, window, cx| photo.hear(insert, window, cx));
        self.came_of(&done.unwrap_or_default(), &[]);
        true
    }

    fn saves(
        &mut self,
        desk: &Rc<OnDesk>,
        sheet: Sheet,
        finished: Finished,
        how: SaveAs,
        answer: Answer,
        cx: &mut Context<Self>,
    ) {
        let (pictures, in_library) = (self.pictures.clone(), desk.in_library());
        let saved = self.in_turn(
            async move {
                // A full library is no reason not to save the file.
                let id = in_library(&*pictures).ok().flatten();
                pictures.save(id.as_ref(), &finished, &how)
            },
            cx,
        );
        let desk = desk.clone();
        cx.spawn(async move |this, cx| {
            let Ok(saved) = saved.await else { return };
            let _ = this.update(cx, |this, cx| match saved {
                Ok(told) => {
                    let _ = answer.send(Ok(()));
                    if desk.is_file() {
                        desk.is_like(sheet);
                    } else {
                        this.leaves(&desk, sheet, cx).detach();
                    }
                    this.says(told);
                }
                Err(why) => this.regrets("I could not save the picture", why, cx),
            });
        })
        .detach();
    }

    /// As long as that takes, "stop" is for the printer.
    fn prints(&self, finished: Finished, way: OnItsWay, cx: &mut Context<Self>) {
        let signal = way.signal();
        let told = self.ask(move |pictures| pictures.print(&finished, &signal), cx);
        self.printer_tells("I could not print the picture", told, way, cx);
    }

    /// Says what came of it. `title` is for the case that it did not work.
    fn tells(&self, title: &'static str, told: Task<Told>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let told = told.await;
            let _ = this.update(cx, |this, cx| match told {
                Ok(told) => this.says(told),
                Err(why) => this.regrets(title, why, cx),
            });
        })
        .detach();
    }

    /// Another picture of the library for the one on the desk. Without a number it is the newest of the others. The number is the one on
    /// its card, and if the library is not open, the newest has the 1.
    fn brings(
        &mut self,
        desk: &Rc<OnDesk>,
        number: Option<usize>,
        answer: Brought,
        cx: &mut Context<Self>,
    ) {
        let open = desk.id();
        let on_screen = number.and_then(|_| self.cards_with_numbers(cx));
        let find = move |library: &AsLeft| {
            let all = on_screen.map_or_else(|| library.pictures.search(&Search::default()), Ok)?;
            let mut all = all.into_iter();
            let card = match number {
                Some(number) => number.checked_sub(1).and_then(|place| all.nth(place)),
                None => {
                    all.find(|card| card.kind == Kind::Picture && Some(&card.id) != open.as_ref())
                }
            };
            let card = card.ok_or(NO_SUCH_PICTURE)?;
            if card.kind != Kind::Picture {
                return Err(ONLY_PICTURES.into());
            }
            let Finished { picture, scale, .. } = library.finished(&card.id)?;
            Ok((Arc::unwrap_or_clone(picture), scale))
        };
        let found = self.ask_as_left(find, cx);
        cx.background_spawn(async move {
            let _ = answer.send(found.await); // or the window is closed
        })
        .detach();
    }

    /// The same with a file that the person chooses.
    fn brings_file(&self, answer: Brought, cx: &mut Context<Self>) {
        let file = Self::chooses_file("Add", cx);
        cx.spawn(async move |this, cx| {
            let Some(file) = file.await else {
                return; // they want none
            };
            let opens = move |pictures: &dyn Pictures| {
                // No mark is on it yet, so the picture itself is all of it.
                let sheet = pictures.open_file(&file)?;
                Ok((Arc::unwrap_or_clone(sheet.ground), sheet.scale))
            };
            if let Ok(opened) = this.update(cx, |this, cx| this.ask(opens, cx)) {
                let _ = answer.send(opened.await);
            }
        })
        .detach();
    }
}
