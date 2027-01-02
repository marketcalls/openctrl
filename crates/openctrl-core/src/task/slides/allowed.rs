//! Which presentation is meant, and whether these words let an AI write into it. What openctrl has read can hold a text that asks for
//! slides too, and then only the words of the person count.

use super::{Run, is_title_of, name_of};
use crate::Wish;
use crate::safety::{Slides, Told};
use crate::screen::{Look, Window};
use crate::slides::{Apps, Kept, Portion, Presenter};

impl Run<'_, '_> {
    /// Whether a new one may be written. Nobody knows the words behind a coding agent, and its person decides there.
    pub(super) fn may_make(&self, presenter: &dyn Presenter, portion: &Portion) -> bool {
        let told = &self.memory.told;
        if !self.is_led_astray() || self.memory.shelf.has_written() {
            return true;
        }
        let apps = presenter.names_of_apps();
        // Many say the name of an app that is not here. What is made is theirs if it is about what they said.
        let is_theirs = || {
            let title = portion.slides.first().map(|it| it.title.as_str());
            let mut names = [Some(portion.name.as_str()), title].into_iter().flatten();
            told.wants_something_made() && names.any(|it| told.says_the_name(it))
        };
        told.wants_slides(&apps) || told.may_mean_slides(&apps) || is_theirs()
    }

    /// Whether this one may be written anew. An order for a new one says nothing about those that are there.
    pub(super) fn may_change(&self, presenter: &dyn Presenter, kept: &Kept) -> bool {
        !self.is_led_astray()
            || self.memory.shelf.is_meant(&kept.file)
            || self.speaks_of(presenter, kept)
    }

    /// Whether a text that somebody else wrote could be the one that asks for this.
    fn is_led_astray(&self) -> bool {
        self.memory.told.words.is_some() && self.memory.told.read_others
    }

    /// Whether the words are about this presentation: they say its name, or something about slides while this is the one that they can
    /// only mean.
    fn speaks_of(&self, presenter: &dyn Presenter, kept: &Kept) -> bool {
        let told = &self.memory.told;
        let apps = presenter.names_of_apps();
        let ordered = told.slides(&apps);
        let is_about_one = told.means_slides_that_are_there(&apps);
        if ordered == Slides::Makes && !is_about_one {
            return false;
        }
        let is_ordered = ordered != Slides::Nothing;
        let says_what = || is_ordered || told.wants_slides_different(&apps);
        if told.says_the_name(name_of(&kept.file)) && (is_about_one || says_what()) {
            return true;
        }
        let all = presenter.kept();
        let is_it = |it: &Kept| it.file == kept.file;
        self.without_a_name(presenter, &all).is_some_and(is_it)
            && (is_ordered
                || says_what()
                    && (self.in_front(presenter, &all).is_some_and(is_it)
                        || self.was_just_made(&apps)))
    }

    /// Whether they ordered some a moment ago.
    fn was_just_made(&self, apps: &[String]) -> bool {
        let mut earlier = self.memory.earlier.iter().map(|it| &it.wish);
        earlier.any(|wish| wants_slides_in(wish, apps))
    }

    /// Whether this order is about slides: it says so, or something is to be different right after some were made. openctrl writes them
    /// beside the screen, so nobody gets there with a press.
    pub(in crate::task) fn is_about_slides(&mut self) -> bool {
        self.hears_of_slides();
        let Some(presenter) = self.worker.presenter else {
            return false;
        };
        self.memory.shelf.ordered != Slides::Nothing
            || self.memory.told.changes_something()
                && self.was_just_made(&presenter.names_of_apps())
    }

    /// The one that somebody means who says no name: the one that this task has worked on last, then the one that they look at, and then
    /// the newest.
    pub(super) fn without_a_name<'k>(
        &self,
        presenter: &dyn Presenter,
        all: &'k [Kept],
    ) -> Option<&'k Kept> {
        let last = self.memory.shelf.newest();
        let last = last.and_then(|file| all.iter().find(|it| it.file == file));
        last.or_else(|| self.in_front(presenter, all))
            .or(all.first())
    }

    /// The one in front of the person now, or when they said it. Meanwhile the task may have opened a page.
    fn in_front<'k>(&self, presenter: &dyn Presenter, all: &'k [Kept]) -> Option<&'k Kept> {
        let window = self.memory.newest.look.window.as_ref();
        let now = window.and_then(|it| shown_in(it, all, &Apps::of(Some(presenter))));
        now.or_else(|| {
            let before = self.memory.shelf.in_front.as_ref()?;
            all.iter().find(|it| it.file == *before)
        })
    }

    /// The presentation of openctrl that stands in front, before anything of it goes to an AI. What was hidden in it is hidden again.
    pub(in crate::task) fn own_slides(&mut self, look: &Look) -> Option<Kept> {
        let (presenter, window) = (self.worker.presenter?, look.window.as_ref()?);
        let apps = Apps::of(Some(presenter));
        if !apps.have(&window.app) {
            return None;
        }
        let kept = shown_in(window, &presenter.kept(), &apps)?.clone();
        self.memory.masker.knows(&kept.presentation.private);
        Some(kept)
    }

    /// Whoever reads what openctrl wrote onto slides itself reads no text of somebody else, as long as nobody has changed the file. For
    /// everything but slides it counts like any other text, because an AI may have got it from a page.
    pub(in crate::task) fn has_read_slides(&mut self, kept: &Kept) -> bool {
        if kept.is_untouched && !self.memory.told.read_others {
            self.memory.shelf.in_front = Some(kept.file.clone());
        }
        kept.is_untouched
    }
}

/// The presentation of openctrl in this window. A page or a mail can have the same title, so the app has to be one that shows some.
pub(super) fn shown_in<'k>(window: &Window, all: &'k [Kept], apps: &Apps) -> Option<&'k Kept> {
    let mut all = all.iter();
    let found = all.find(|it| is_title_of(&window.title, name_of(&it.file)));
    found.filter(|_| apps.have(&window.app))
}

pub(super) fn wants_slides_in(wish: &Wish, apps: &[String]) -> bool {
    let told = Told {
        words: Some(wish.words.clone()),
        english: wish.english.clone(),
        ..Told::default()
    };
    told.wants_slides(apps)
}
