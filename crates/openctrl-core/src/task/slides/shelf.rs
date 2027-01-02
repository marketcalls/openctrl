//! What a task knows of the presentations that it has written.

use crate::Wish;
use crate::folder::Folder;
use crate::safety::Slides;
use crate::slides::{Kept, Order, Presentation};
use crate::spoken::plain_words;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// So long a question without a word about slides can still be about those that were just written.
const JUST: Duration = Duration::from_secs(10 * 60);

/// One that this task works on.
#[derive(Clone)]
pub(super) struct Work {
    pub(super) file: PathBuf,
    /// As [`Presenter::folder_of`](crate::slides::Presenter::folder_of) says it.
    pub(super) folder: Option<Folder>,
    /// As it stands in the file.
    pub(super) presentation: Presentation,
    /// The AI has announced more slides.
    pub(super) grows: bool,
    /// The app that the person named, in their words.
    pub(super) app: Option<String>,
    /// It was opened since it was last written.
    pub(super) is_shown: bool,
    /// And openctrl has seen it in front.
    pub(super) is_seen: bool,
}

#[derive(Default)]
pub(in crate::task) struct Shelf {
    works: Vec<Work>,
    /// What was carried out last, as the AI sent it.
    last: Option<Order>,
    /// The reply of the AI broke off after that.
    pub(in crate::task) broke_off: bool,
    /// When this task has written slides. So it may go on with that after a page or a mail.
    written: Option<Instant>,
    /// Those that it has read while it was allowed to change them.
    meant: Vec<PathBuf>,
    /// The one that stood in front of the person, before the task read a text of somebody else.
    pub(super) in_front: Option<PathBuf>,
    /// What the person ordered, as far as openctrl writes slides here.
    pub(in crate::task) ordered: Slides,
    /// The words that say so.
    pub(super) heard: String,
    /// They ordered another text after the slides were there.
    is_over: bool,
    /// For the person, in one sentence: where the presentation is that could not be opened.
    pub(in crate::task) not_shown: Option<String>,
}

impl Shelf {
    pub(in crate::task) fn is_what_they_want(&self) -> bool {
        self.ordered != Slides::Nothing && !self.is_over
    }

    /// "Now also write a letter about it"
    pub(in crate::task) fn gives_way(&mut self, added: &Wish) {
        self.is_over = !self.works.is_empty() && !super::wants_slides_in(added, &[]);
    }

    /// Also if they were taken back since.
    pub(super) fn has_written(&self) -> bool {
        self.written.is_some()
    }

    pub(super) fn has_just_written(&self) -> bool {
        self.written.is_some_and(|at| at.elapsed() < JUST)
    }

    pub(super) fn called(&self, name: &str) -> Option<&Work> {
        let name = plain_words(name);
        let names = |it: &Work| {
            [
                plain_words(&it.presentation.name),
                plain_words(name_of(&it.file)),
            ]
        };
        self.works.iter().rev().find(|it| names(it).contains(&name))
    }

    pub(super) fn at(&self, file: &Path) -> Option<&Work> {
        self.works.iter().find(|it| it.file == file)
    }

    /// The file that this task has worked on last
    pub(super) fn newest(&self) -> Option<&Path> {
        self.works.last().map(|it| it.file.as_path())
    }

    pub(super) fn means(&mut self, file: &Path) {
        self.meant.push(file.into());
    }

    /// Whether this task has written it, or could have before it read something of somebody else.
    pub(super) fn is_meant(&self, file: &Path) -> bool {
        self.at(file).is_some() || self.meant.iter().any(|it| it == file)
    }

    /// The person may have taken one back, or put its file away. Then nobody has made it.
    pub(super) fn only_keeps(&mut self, kept: &[Kept]) {
        let known = self.works.len();
        self.works
            .retain(|work| kept.iter().any(|it| it.file == work.file));
        if self.works.len() < known {
            self.last = None;
        }
    }

    /// The newest stands at the end.
    pub(super) fn put(&mut self, work: Work) {
        self.works.retain(|it| it.file != work.file);
        self.works.push(work);
        self.written = Some(Instant::now());
        self.not_shown = None;
    }

    /// openctrl has closed its window to write it anew.
    pub(super) fn was_closed(&mut self, kept: &Kept, folder: Option<Folder>) {
        match self.works.iter_mut().find(|it| it.file == kept.file) {
            Some(work) => (work.is_shown, work.is_seen) = (false, false),
            None => self.works.push(Work {
                file: kept.file.clone(),
                folder,
                presentation: kept.presentation.clone(),
                grows: false,
                app: None,
                is_shown: false,
                is_seen: false,
            }),
        }
    }

    /// Whether the AI sends again what was done, because it does not know that. The same change can be meant twice, and then its reply
    /// did not break off.
    pub(super) fn is_again(&self, order: &Order) -> bool {
        let may_be = self.broke_off || matches!(order, Order::Make(_));
        may_be && self.last.as_ref() == Some(order)
    }

    pub(super) fn has_done(&mut self, order: Order) {
        if !matches!(order, Order::Read { .. }) {
            self.last = Some(order);
            self.broke_off = false;
        }
    }

    /// One that was not opened since it was written. `all` is also one that still grows.
    pub(super) fn next_to_open(&self, all: bool) -> Option<Work> {
        let mut waiting = self.works.iter().filter(|it| !it.is_shown);
        waiting.find(|it| all || !it.grows).cloned()
    }

    /// Whatever came of it, it is not tried a second time.
    pub(super) fn was_opened(&mut self, file: &Path, is_seen: bool) {
        if let Some(work) = self.works.iter_mut().find(|it| it.file == file) {
            (work.is_shown, work.is_seen) = (true, is_seen);
        }
    }

    /// For the person, after Stop and the like: what stands in files, and openctrl has not seen it on the screen.
    pub(in crate::task) fn is_saved(&self) -> Option<String> {
        let waiting = self.works.iter().filter(|it| !it.is_seen);
        let all: Vec<_> = waiting
            .map(|it| {
                let name = name_of(&it.file);
                let slides = super::slides(it.presentation.slides.len());
                let place = is_in(it.folder);
                format!("\u{201c}{name}\u{201d} is {place}, with {slides}.")
            })
            .collect();
        (!all.is_empty()).then(|| all.join(" "))
    }
}

/// For the person and for the AI. The whole path has the name of the person in it.
pub(super) fn is_in(folder: Option<Folder>) -> &'static str {
    match folder {
        Some(Folder::Documents) => "in Documents",
        Some(Folder::Downloads) => "in Downloads",
        Some(Folder::Home) => "in the home folder",
        // They keep their documents somewhere else since it was written.
        _ => "in the folder where it was before",
    }
}

/// Of a file, without its folder and its ending.
pub(super) fn name_of(file: &Path) -> &str {
    let name = file.file_stem().and_then(|it| it.to_str());
    name.unwrap_or("presentation")
}
