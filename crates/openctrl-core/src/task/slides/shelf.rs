//! What a task knows of the presentations that it has written.

use crate::Wish;
use crate::folder::Folder;
use crate::safety::Slides;
use crate::slides::saved::name_of;
use crate::slides::{Kept, Order, Portion, Presentation, Slide, where_it_is};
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
    /// The person does not want it opened.
    pub(super) stays_closed: bool,
    /// Its window was there, and openctrl has closed it to write the file.
    pub(super) was_open: bool,
    /// It was opened since it was last written.
    pub(super) is_shown: bool,
    /// And openctrl has seen it in front.
    pub(super) is_seen: bool,
}

#[derive(Default)]
pub(in crate::task) struct Shelf {
    works: Vec<Work>,
    /// Those that were to get more slides when the person took them back, or put their files away.
    gone: Vec<Presentation>,
    /// What was carried out last, as the AI sent it.
    last: Option<Order>,
    /// The reply of the AI broke off after that.
    pub(in crate::task) broke_off: bool,
    /// When this task has written slides. So it may go on with that after a page or a mail.
    written: Option<Instant>,
    /// Every one that the AI has written or read, with its slides as it saw them last. It names them by their numbers.
    seen: Vec<(PathBuf, Vec<Slide>)>,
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
    /// The AI has given its answer again, because nobody could tell whether it said that a presentation is open.
    pub(super) was_asked_again: bool,
    /// It has heard that the presentation was to be sent as well.
    pub(super) was_told_to_send: bool,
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

    pub(super) fn sees(&mut self, file: &Path, presentation: &Presentation) {
        self.seen.retain(|(known, _)| known != file);
        self.seen.push((file.into(), presentation.slides.clone()));
    }

    /// Whether somebody else has changed it since, such as the person with a command of their own.
    pub(super) fn has_seen_another(&self, kept: &Kept) -> bool {
        let mut seen = self.seen.iter();
        seen.any(|(file, slides)| *file == kept.file && *slides != kept.presentation.slides)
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
        let is_there = |work: &Work| kept.iter().any(|it| it.file == work.file);
        let (there, gone): (Vec<_>, Vec<_>) = self.works.drain(..).partition(is_there);
        self.works = there;
        if !gone.is_empty() {
            self.last = None;
        }
        let unfinished = gone.into_iter().filter(|it| it.grows);
        self.gone.extend(unfinished.map(|it| it.presentation));
    }

    /// Whether these slides are to go behind others that are not there any more. The AI hears it once, and then it begins anew.
    pub(super) fn goes_on_with_nothing(&mut self, portion: &Portion) -> bool {
        let name = plain_words(&portion.name);
        let gone = self
            .gone
            .iter()
            .position(|it| plain_words(&it.name) == name);
        let gone = gone.map(|at| self.gone.remove(at));
        gone.is_some_and(|gone| gone.slides.first() != portion.slides.first())
    }

    /// The newest stands at the end.
    pub(super) fn put(&mut self, work: Work) {
        self.sees(&work.file, &work.presentation);
        self.works.retain(|it| it.file != work.file);
        self.works.push(work);
        self.written = Some(Instant::now());
        self.not_shown = None;
    }

    /// openctrl has closed its window to write it anew.
    pub(super) fn was_closed(&mut self, kept: &Kept, folder: Option<Folder>) {
        match self.works.iter_mut().find(|it| it.file == kept.file) {
            Some(work) => (work.is_shown, work.is_seen, work.was_open) = (false, false, true),
            None => self.works.push(Work {
                file: kept.file.clone(),
                folder,
                presentation: kept.presentation.clone(),
                grows: false,
                app: None,
                stays_closed: false,
                was_open: true,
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

    /// One that was not opened since it was written. `is_over` if no more slides will come, so that one that still grows opens as well.
    pub(super) fn next_to_open(&self, is_over: bool) -> Option<Work> {
        let waits = |(at, it): &(usize, &Work)| {
            let may_open = !it.grows || is_over && !self.was_given_up(*at);
            !it.is_shown && !it.stays_closed && may_open
        };
        let mut waiting = self.works.iter().enumerate().filter(waits);
        waiting.next().map(|(_, work)| work.clone())
    }

    /// Whether another one was made instead, after "no, make it about rivers". It must not open on top of that.
    fn was_given_up(&self, at: usize) -> bool {
        self.works[at].grows && self.works[at + 1..].iter().any(|it| !it.grows)
    }

    /// For the person, at the end: where those are that they do not see, although nothing went wrong.
    pub(in crate::task) fn stays_closed(&self) -> Option<String> {
        let all = self.works.iter().enumerate();
        let closed =
            all.filter(|(at, it)| !it.is_shown && (it.stays_closed || self.was_given_up(*at)));
        in_words(closed.map(|(_, it)| it))
    }

    /// Whether slides were written and nobody sees any. What could not be opened counts as shown, because nobody tries it again.
    pub(super) fn has_none_open(&self) -> bool {
        self.not_shown.is_some()
            || self.stays_closed().is_some() && !self.works.iter().any(|it| it.is_shown)
    }

    /// Whatever came of it, it is not tried a second time.
    pub(super) fn was_opened(&mut self, file: &Path, is_seen: bool) {
        if let Some(work) = self.works.iter_mut().find(|it| it.file == file) {
            (work.is_shown, work.is_seen) = (true, is_seen);
        }
    }

    /// For the person, after Stop and the like: what stands in files, and openctrl has not seen it on the screen.
    pub(in crate::task) fn is_saved(&self) -> Option<String> {
        in_words(self.works.iter().filter(|it| !it.is_seen))
    }
}

/// Where these are, one sentence for each.
fn in_words<'a>(works: impl Iterator<Item = &'a Work>) -> Option<String> {
    let all: Vec<_> = works
        .map(|it| where_it_is(&it.file, it.folder, it.presentation.slides.len()))
        .collect();
    (!all.is_empty()).then(|| all.join(" "))
}
