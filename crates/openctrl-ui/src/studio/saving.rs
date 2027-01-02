//! Files that are made of videos, for the sign, the window for cutting and the library. It takes seconds or minutes, so the person goes
//! on meanwhile. The bar says how far it is as long as nothing else stands there, and at the end what came of it, whatever is open then.
//!
//! What is made shows the changes that were written down last, see `cutting/keep.rs`.

#[cfg(test)]
mod tests;

use super::{Films, Made, Part, STOPPED, SaveFilm, Saving, Studio, Told};
use crate::engine::Show;
use crate::studio::library::came_of;
use gpui::{AsyncApp, Context, WeakEntity};
use openctrl_core::album::{Id, Kind};
use openctrl_core::short::Short;
use openctrl_core::{Progress, Scene, Wish};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

const LOOK_AGAIN: Duration = Duration::from_millis(200);
const STOP: &str = "Stop";
const COPYING: &str = "Copying";
const COPIES_LATER: &str = "I copy the video as soon as this is done";

/// Those that go on.
#[derive(Default)]
pub(super) struct Savings {
    all: Vec<Rc<Going>>,
    /// Where the bar says how far it is, and what it says there. Nothing if something else stands there by now.
    line: Option<(Show, String)>,
}

impl Savings {
    /// Whether the bar says how far one of them is.
    pub(super) fn are_shown(&self) -> bool {
        self.line.is_some()
    }
}

/// What the person wanted with one word. It can be about several videos, and those are made one after the other.
struct Going {
    /// "Saving" or "Copying".
    verb: &'static str,
    count: usize,
    /// Which one it is now, from 1.
    number: Cell<usize>,
    now: RefCell<Option<Arc<dyn Saving>>>,
    is_stopped: Cell<bool>,
    /// It gets onto the clipboard at the end, as soon as no task needs that.
    is_copy: bool,
    /// What the person has to know besides, such as why the recording ended. It stands above everything that is told about the file.
    first: Option<String>,
}

impl Savings {
    pub fn is_any(&self) -> bool {
        !self.all.is_empty()
    }
}

impl Going {
    fn new(verb: &'static str, count: usize, first: Option<String>) -> Rc<Going> {
        Rc::new(Going {
            verb,
            count,
            number: Cell::new(1),
            now: RefCell::default(),
            is_stopped: Cell::default(),
            is_copy: verb == COPYING,
            first,
        })
    }

    fn with_first(&self, words: String) -> String {
        match &self.first {
            Some(first) => format!("{first}\n{words}"),
            None => words,
        }
    }

    fn stops(&self) {
        self.is_stopped.set(true);
        if let Some(now) = &*self.now.borrow() {
            now.stop();
        }
    }

    /// "Saving, 40 percent".
    fn in_words(&self) -> String {
        let mut words = self.verb.to_owned();
        if self.count > 1 {
            words += &format!(" {} of {}", self.number.get(), self.count);
        }
        let progress = self.now.borrow().as_ref().map(|it| it.progress());
        if let Some(progress) = progress {
            // Not all of it before it is over, and a mistake in it becomes 0 here.
            let percent = (progress * 100.0).clamp(0.0, 99.0) as u32;
            words += &format!(", {percent} percent");
        }
        self.with_first(words)
    }
}

type Begins = Arc<dyn Fn(&dyn Films, &Id) -> Result<Arc<dyn Saving>, String> + Send + Sync>;

impl Studio {
    pub(super) fn saves_video(&mut self, id: Id, how: SaveFilm, cx: &mut Context<Self>) {
        self.saves_videos(one(id), how, cx);
    }

    /// Each with its name, for what did not work.
    pub(super) fn saves_videos(
        &mut self,
        videos: Vec<(Id, String)>,
        how: SaveFilm,
        cx: &mut Context<Self>,
    ) {
        let failed = match videos.len() {
            1 => "I could not save the video",
            _ => "I could not save the videos",
        };
        let begins = Arc::new(move |films: &dyn Films, id: &Id| films.save(id, &how));
        let going = Going::new("Saving", videos.len(), None);
        self.makes(videos, going, failed, begins, cx);
    }

    pub(super) fn copies_video(&mut self, id: Id, cx: &mut Context<Self>) {
        self.copies_recording(id, None, cx);
    }

    /// As soon as it is over, because the person wanted that. `first` is told besides.
    pub(super) fn saves_recording(
        &mut self,
        id: Id,
        first: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let begins = Arc::new(|films: &dyn Films, id: &Id| films.save(id, &SaveFilm::default()));
        let going = Going::new("Saving", 1, first);
        self.makes(one(id), going, "I could not save the video", begins, cx);
    }

    pub(super) fn copies_recording(
        &mut self,
        id: Id,
        first: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.engine.is_working() {
            self.says_beside_task(COPIES_LATER, cx);
        }
        let begins = Arc::new(|films: &dyn Films, id: &Id| films.for_an_app(id));
        let going = Going::new(COPYING, 1, first);
        self.makes(one(id), going, "I could not copy the video", begins, cx);
    }

    fn makes(
        &mut self,
        videos: Vec<(Id, String)>,
        going: Rc<Going>,
        failed: &'static str,
        begins: Begins,
        cx: &mut Context<Self>,
    ) {
        self.savings.all.push(going.clone());
        self.says_how_far(&going);
        cx.spawn(async move |this, cx| {
            let came = makes_all(&this, &videos, &begins, &going, cx).await;
            let _ = this.update(cx, |this, cx| {
                this.savings.all.retain(|it| !Rc::ptr_eq(it, &going));
                this.savings.line = None;
                match came {
                    None => this.says(STOPPED, cx),
                    Some(Ok(told)) => {
                        this.says_surely(going.with_first(told), cx);
                    }
                    Some(Err(why)) => this.regrets(failed, going.with_first(why), cx),
                }
                this.pictures_have_changed(None, cx);
            });
        })
        .detach();
    }

    /// Below it stands "Stop". While a task runs, the bar belongs to that.
    fn says_how_far(&mut self, going: &Going) {
        if self.engine.is_working() {
            self.savings.line = None;
            return;
        }
        let words = going.in_words();
        let show = self.show();
        show.scene(how_far(&words));
        self.offered = Some((Part::Saving, SystemTime::now()));
        self.savings.line = Some((show, words));
    }

    /// Only as long as the person still sees the line. Whoever said or closed something meanwhile wants the bar for that.
    fn says_it_again(&mut self, going: &Going) {
        let is_offered = matches!(self.offered, Some((Part::Saving, _)));
        let Some((show, before)) = &mut self.savings.line else {
            return;
        };
        let words = going.in_words();
        if words == *before {
            return;
        }
        if !is_offered || self.engine.is_working() || !show.scene(how_far(&words)) {
            self.savings.line = None;
            return;
        }
        *before = words;
    }

    /// "Stop", if it was for nothing else. All of them stop, because nobody can say which one they mean.
    pub(super) fn savings_hear(&mut self, wish: &Wish) -> bool {
        if wish.short() != Some(Short::Stop) || !self.savings.is_any() {
            return false;
        }
        self.savings_stop();
        true
    }

    /// The person hears it as soon as nothing is left of the files.
    pub(super) fn savings_stop(&self) {
        for going in &self.savings.all {
            going.stops();
        }
    }
}

/// Nobody needs its name if there is no other.
fn one(id: Id) -> Vec<(Id, String)> {
    vec![(id, String::new())]
}

fn how_far(words: &str) -> Scene {
    Scene::Done {
        progress: Progress::default(),
        text: words.into(),
        undo: Some(STOP.into()),
    }
}

/// Nothing if the person stopped it. What is done by then stays.
async fn makes_all(
    this: &WeakEntity<Studio>,
    videos: &[(Id, String)],
    begins: &Begins,
    going: &Rc<Going>,
    cx: &mut AsyncApp,
) -> Option<Told> {
    let (mut done, mut told, mut failed) = (0, String::new(), None);
    for (index, (id, name)) in videos.iter().enumerate() {
        going.number.set(index + 1);
        let begins = begins.clone();
        let mut made = makes_one(this, id, begins, going, cx).await;
        if going.is_copy && matches!(made, Made::Done(Ok(_))) {
            made = copies(this, id, going, cx).await;
        }
        match made {
            Made::Done(Ok(it)) => (done, told) = (done + 1, it),
            Made::Done(Err(why)) => failed = failed.or(Some((name.as_str(), why))),
            Made::Stopped => return None,
        }
    }
    Some(came_of(Kind::Video, videos.len(), done, told, failed))
}

/// The file is there. What a task has put onto the clipboard for an app stays there until it is done, or the app would get the video.
async fn copies(this: &WeakEntity<Studio>, id: &Id, going: &Rc<Going>, cx: &mut AsyncApp) -> Made {
    let works = |cx: &AsyncApp| this.read_with(cx, |this, _| this.engine.is_working());
    while works(cx).unwrap_or_default() && !going.is_stopped.get() {
        cx.background_executor().timer(LOOK_AGAIN).await;
    }
    if going.is_stopped.get() {
        return Made::Stopped;
    }
    let begins = Arc::new(|films: &dyn Films, id: &Id| films.copy(id));
    makes_one(this, id, begins, going, cx).await
}

async fn makes_one(
    this: &WeakEntity<Studio>,
    id: &Id,
    begins: Begins,
    going: &Rc<Going>,
    cx: &mut AsyncApp,
) -> Made {
    let of = id.clone();
    let begun = this.update(cx, |this, cx| {
        this.ask_films_as_left(id, move |films| begins(films, &of), cx)
    });
    let Ok(begun) = begun else {
        return Made::Stopped; // openctrl has ended
    };
    let saving = match begun.await {
        Ok(saving) => saving,
        Err(_) if going.is_stopped.get() => return Made::Stopped,
        Err(why) => return Made::Done(Err(why)),
    };
    if going.is_stopped.get() {
        saving.stop(); // before it had begun
    }
    *going.now.borrow_mut() = Some(saving.clone());
    loop {
        if let Some(made) = saving.result() {
            *going.now.borrow_mut() = None;
            return made;
        }
        let _ = this.update(cx, |this, _| this.says_it_again(going));
        cx.background_executor().timer(LOOK_AGAIN).await;
    }
}
