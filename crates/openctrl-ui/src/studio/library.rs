//! The library: every picture and video that openctrl has taken.
//!
//! - `window.rs` is the window. It only shows, lets the person choose, and tells in [`Wants`] what they want to have done.
//! - `said.rs` understands what they say while it is in front, and here it is carried out, wherever they said it.
//! - `acts.rs` does something with pictures and takes it back. The window need not be there for that.
//! - `wanted.rs`, `shown.rs`, `choice.rs`, `rows.rs` and `words.rs` are only logic: what to look for, what there is to see, what
//!   is chosen, where it stands, and what it is called.
//!
//! Nothing is asked with a yes or no. What changes the library is done at once, and "undo" takes it back. If a sentence fits
//! several pictures, they get numbers, and the person says one.
//!
//! What the others rely on: after [`Studio::finds`] comes either [`InFront`], also if the window was there already, or a line.

mod acts;
mod choice;
mod rows;
mod said;
mod shown;
#[cfg(test)]
mod tests;
mod wanted;
mod window;
mod words;

pub use window::LibraryWindow;

use super::{Card, InFront, Part, SaveAs, Studio};
use crate::panel::Panel;
use crate::window_bar;
use acts::{Act, Step};
use gpui::{
    AnyWindowHandle, AppContext, Context, Entity, PathPromptOptions, Subscription, Window,
    WindowHandle,
};
use openctrl_core::Wish;
use openctrl_core::album::{Does, Find, Search, Which};
use openctrl_core::screen::Signal;
use openctrl_core::short::Short;
use openctrl_core::taking::{Take, What};
use said::Said;
use window::Wants;

const WHICH: &str = "Which one? Say its number";
const ONE_AT_A_TIME: &str = "I can do that with one at a time. Say its number";
const NOTHING_HERE: &str = "There is no picture here";
const NOTHING_TO_UNDO: &str = "There is nothing to take back";
const NOT_OPENED: &str = "I could not open your library";
const ONCE_MORE: &str = "Say “show my pictures” once more.";

/// What the studio remembers of the library.
#[derive(Default)]
pub(super) struct Looking {
    window: Option<WindowHandle<LibraryWindow>>,
    /// What it should show as soon as it is there.
    opens_with: Option<Show>,
    /// What to do with the one that they name next.
    asked: Option<Act>,
    /// What "undo" takes back, the last one at the end.
    steps: Vec<Step>,
    prints: Printing,
    _listens: Vec<Subscription>,
}

/// What goes to the printer now.
#[derive(Default)]
struct Printing {
    /// For all of them.
    signal: Signal,
    count: usize,
}

/// What a sentence wants to see.
#[derive(Clone, Debug, PartialEq)]
enum Show {
    These(Search),
    /// Fewer of those that are there.
    Only(Search),
}

/// Which pictures a sentence is about.
enum Meant {
    These(Vec<Card>),
    /// They have to be looked for first.
    Found(Search),
    /// Nobody knows, and this is what to say. Afterwards a number can be the answer.
    Unclear(&'static str),
    /// There are not so many, or none at all.
    Nothing(String),
}

impl Looking {
    pub fn is_open(&self) -> bool {
        self.window.is_some() || self.opens_with.is_some()
    }

    pub fn has(&self, window: AnyWindowHandle) -> bool {
        self.window
            .is_some_and(|own| own.window_id() == window.window_id())
    }
}

/// For the other parts of the studio.
impl Studio {
    /// Somebody asked for pictures. The library opens if it is not there.
    pub(super) fn finds(&mut self, find: Find, cx: &mut Context<Self>) {
        self.library.asked = None;
        match find.does {
            Does::Show(search) => self.shows(Show::These(search), cx),
            Does::Narrow(search) => self.shows(Show::Only(search), cx),
            Does::Open(which) => self.acts(Act::Open, which, cx),
            Does::Add(words, which) => self.acts(Act::Add(words), which, cx),
            Does::TakeOff(words, which) => self.acts(Act::TakeOff(words), which, cx),
            Does::Delete(which) => self.acts(Act::Delete, which, cx),
            Does::ShowFile(which) => self.acts(Act::ShowFile, which, cx),
            Does::Use(used, which) => match Act::of(used) {
                Some(act) => self.acts(act, which, cx),
                None => self.library_closes(cx),
            },
        }
    }

    /// Whether it was about the pictures in the library, which is in front.
    pub(super) fn library_hears(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        // It is only an answer if it comes right after the question.
        if let Some(act) = self.library.asked.take()
            && let Some(which) = said::which(wish)
        {
            self.acts(act, which, cx);
            return true;
        }
        if wish.short() == Some(Short::Stop) {
            return self.library.stops();
        }
        let Some(said) = said::read(wish) else {
            return false;
        };
        match said {
            Said::Does(does) => {
                let only_here = true;
                self.finds(Find { does, only_here }, cx);
            }
            Said::Choose(which) => self.chooses(which, cx),
            Said::LetGo => self.in_library(cx, LibraryWindow::lets_go),
            Said::Turn(turn) => {
                self.in_library(cx, |library, window, cx| library.turns(turn, window, cx));
            }
            Said::Save(which) => self.acts(Act::Save(SaveAs::default()), which, cx),
            // That button belongs to another part, and the bar presses it.
            Said::Undo if self.offered.is_some_and(|part| part != Part::Library) => return false,
            Said::Undo => {
                if !self.undoes(cx) {
                    self.says(NOTHING_TO_UNDO);
                }
            }
            Said::OpenFile => self.asks_for_a_file(cx),
            Said::Close => self.library_closes(cx),
        }
        true
    }

    /// The button below the last line of this part.
    pub(super) fn library_takes_back(&mut self, cx: &mut Context<Self>) {
        self.undoes(cx);
    }
}

/// The window.
impl Studio {
    /// Opens it, or brings it to the front.
    fn shows(&mut self, show: Show, cx: &mut Context<Self>) {
        cx.activate(true);
        let again = show.clone();
        let is_there = self.library.window.is_some_and(|open| {
            open.update(cx, |library, window, cx| {
                window.activate_window();
                library.shows(&again, window, cx);
            })
            .is_ok()
        });
        if is_there {
            self.restores(cx);
            cx.emit(InFront);
            return;
        }
        let is_on_its_way = self.library.opens_with.replace(show).is_some();
        if !is_on_its_way {
            self.opens_library(cx);
        }
    }

    /// A Mac keeps a minimized window in the Dock, also if it is brought to the front.
    fn restores(&self, cx: &mut Context<Self>) {
        let window = self.library.window;
        cx.spawn(async move |_, cx| {
            let panel = window?.update(cx, |_, window, _| Panel::of(window)).ok()?;
            panel?.restore();
            Some(())
        })
        .detach();
    }

    fn opens_library(&mut self, cx: &mut Context<Self>) {
        let (pictures, preferences) = (self.pictures.clone(), self.preferences.clone());
        let options = window_bar::options("openctrl library", cx);
        let opened = cx.open_window(options, move |window, cx| {
            cx.new(|cx| LibraryWindow::new(pictures, preferences, window, cx))
        });
        cx.spawn(async move |this, cx| {
            let opened = opened.await;
            let _ = this.update(cx, |this, cx| {
                let show = this.library.opens_with.take();
                match opened {
                    Ok(window) => this.library_is_there(window, show, cx),
                    Err(_) => this.regrets(NOT_OPENED, ONCE_MORE.into(), cx),
                }
            });
        })
        .detach();
    }

    fn library_is_there(
        &mut self,
        window: WindowHandle<LibraryWindow>,
        show: Option<Show>,
        cx: &mut Context<Self>,
    ) {
        let Ok(library) = window.entity(cx) else {
            return self.regrets(NOT_OPENED, ONCE_MORE.into(), cx);
        };
        self.library.window = Some(window);
        self.library._listens = vec![
            cx.subscribe(&library, |this, _, wants: &Wants, cx| {
                this.library_wants(wants.clone(), cx);
            }),
            cx.observe_release(&library, |this, _, cx| {
                (this.library.window, this.library.asked) = (None, None);
                this.window_left(cx);
            }),
        ];
        let show = show.unwrap_or_else(|| Show::These(Search::default()));
        let can_undo = !self.library.steps.is_empty(); // they may have deleted one without the window
        self.in_library(cx, |library, window, cx| {
            library.looks_again(can_undo, cx);
            library.shows(&show, window, cx);
        });
        cx.emit(InFront);
    }

    fn library_closes(&mut self, cx: &mut Context<Self>) {
        self.in_library(cx, |_, window, _| window.remove_window());
        cx.emit(InFront); // whoever closes it is done with the bar as well
    }

    /// The window itself asks for something with [`Wants`], so nobody calls this while it does something.
    fn in_library(
        &self,
        cx: &mut Context<Self>,
        does: impl FnOnce(&mut LibraryWindow, &mut Window, &mut Context<LibraryWindow>),
    ) {
        if let Some(open) = self.library.window {
            let _ = open.update(cx, does); // it may have been closed in this moment
        }
    }

    /// Something has changed, or a file may be gone.
    fn library_looks_again(&mut self, cx: &mut Context<Self>) {
        if self.library.window.is_none() {
            return self.window_left(cx);
        }
        let can_undo = !self.library.steps.is_empty();
        self.in_library(cx, |library, _, cx| library.looks_again(can_undo, cx));
    }

    /// What was done with the mouse or the keyboard.
    fn library_wants(&mut self, wants: Wants, cx: &mut Context<Self>) {
        self.library.asked = None;
        match wants {
            Wants::Do(act, cards) => self.does(act, cards, cx),
            Wants::Undo => {
                self.undoes(cx);
            }
            Wants::OpenFile(Some(file)) => self.opens_file(file, cx),
            Wants::OpenFile(None) => self.asks_for_a_file(cx),
            Wants::TakePicture => self.takes(&Take::of(What::AreaByHand), ""),
        }
    }

    /// In the window of the system for that.
    fn asks_for_a_file(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open".into()),
        });
        cx.spawn(async move |this, cx| {
            // Whoever closes it wants nothing.
            let file = chosen.await.ok()?.ok()??.into_iter().next()?;
            this.update(cx, |this, cx| this.opens_file(file, cx)).ok()
        })
        .detach();
    }
}

/// From a sentence to the pictures that it is about.
impl Studio {
    fn acts(&mut self, act: Act, which: Which, cx: &mut Context<Self>) {
        match self.meant(which, cx) {
            Meant::These(cards) if cards.len() > 1 && !act.takes_several() => {
                self.library.asked = Some(act);
                self.says(ONE_AT_A_TIME);
            }
            Meant::These(cards) => self.does_as_said(act, cards, cx),
            Meant::Found(search) => self.looks_for(act, search, cx),
            Meant::Unclear(question) => {
                self.library.asked = Some(act);
                self.says(question);
            }
            Meant::Nothing(line) => self.says(line),
        }
    }

    /// The person sees what it was about, and "it" means that from now on.
    fn does_as_said(&mut self, act: Act, cards: Vec<Card>, cx: &mut Context<Self>) {
        if act != Act::Delete {
            let ids: Vec<_> = cards.iter().map(|card| card.id.clone()).collect();
            self.in_library(cx, |library, window, cx| library.chooses(ids, window, cx));
        }
        self.does(act, cards, cx);
    }

    fn chooses(&mut self, which: Which, cx: &mut Context<Self>) {
        match self.meant(which, cx) {
            Meant::These(cards) => {
                let ids: Vec<_> = cards.into_iter().map(|card| card.id).collect();
                self.in_library(cx, |library, window, cx| library.chooses(ids, window, cx));
            }
            Meant::Found(search) => self.shows(Show::These(search), cx),
            Meant::Unclear(line) => self.says(line),
            Meant::Nothing(line) => self.says(line),
        }
    }

    /// Numbers are those that the person sees now.
    fn meant(&self, which: Which, cx: &Context<Self>) -> Meant {
        let library: Option<Entity<LibraryWindow>> =
            self.library.window.and_then(|open| open.entity(cx).ok());
        let Some(library) = library else {
            return match which {
                Which::Found(search) => Meant::Found(search),
                _ => Meant::Nothing(NOTHING_HERE.into()),
            };
        };
        let library = library.read(cx);
        let there = library.numbered();
        match which {
            Which::Found(search) => Meant::Found(search),
            _ if there.is_empty() => Meant::Nothing(NOTHING_HERE.into()),
            Which::Shown => Meant::These(there.to_vec()),
            Which::Numbers(numbers) => {
                let card = |number: &usize| there.get(number.checked_sub(1)?).cloned();
                match numbers.iter().map(card).collect() {
                    Some(cards) => Meant::These(cards),
                    None => Meant::Nothing(only_so_many(there.len())),
                }
            }
            Which::It => match library.chosen() {
                chosen if !chosen.is_empty() => Meant::These(chosen),
                _ if there.len() == 1 => Meant::These(there.to_vec()),
                _ => Meant::Unclear(WHICH),
            },
        }
    }

    /// "Delete the picture with the invoice" can be said anywhere. One that fits is meant, and several are shown with numbers.
    fn looks_for(&mut self, act: Act, search: Search, cx: &mut Context<Self>) {
        let looked_for = search.clone();
        let found = self.ask(move |pictures| pictures.search(&looked_for), cx);
        cx.spawn(async move |this, cx| {
            let found = found.await;
            let _ = this.update(cx, |this, cx| match found {
                Ok(cards) if cards.is_empty() => {
                    this.says(format!("I found nothing for “{}”", search.in_words()));
                    this.library_looks_again(cx);
                }
                // "My last two pictures" says exactly which ones.
                Ok(cards) if cards.len() == 1 || search.most.is_some() && act.takes_several() => {
                    this.does_as_said(act, cards, cx);
                }
                Ok(_) => {
                    this.shows(Show::These(search), cx);
                    this.library.asked = Some(act);
                    this.says(WHICH);
                }
                Err(why) => this.regrets("I could not look for it", why, cx),
            });
        })
        .detach();
    }
}

fn only_so_many(count: usize) -> String {
    match count {
        1 => "There is only 1".into(),
        _ => format!("There are only {count}"),
    }
}
