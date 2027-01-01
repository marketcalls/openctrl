//! The window of the library. What it is like stands in its parts: the bar at the top, the side, the cards, the menu, and the
//! keyboard. Here is what all of them work with.

mod cards;
mod keys;
mod menu;
mod side;
mod small;
mod top;

use super::Show;
use super::acts::Act;
use super::choice::Choice;
use super::rows::Rows;
use super::said::Turn;
use super::shown::{Found, Group, Shown};
use super::wanted::{Side, Wanted};
use crate::home::{Changed, Preferences};
use crate::studio::{Card, Counts, Pictures, in_background};
use crate::text_input::{TextEvent, TextInput};
use crate::theme::Theme;
use gpui::{
    AppContext, Context, Entity, EventEmitter, ExternalPaths, FocusHandle, InteractiveElement,
    IntoElement, ParentElement, Render, ScrollHandle, Styled, Subscription, Window, div,
    prelude::FluentBuilder,
};
use menu::Menu;
use openctrl_core::album::{Id, Time};
use small::SmallPictures;
use std::path::PathBuf;
use std::sync::Arc;

pub struct LibraryWindow {
    pictures: Arc<dyn Pictures>,
    preferences: Entity<Preferences>,
    theme: Theme,
    /// The cards have it. What nobody else wants for itself arrives there.
    focus: FocusHandle,
    field: Entity<TextInput>,
    /// What stood in the field when it was read last.
    read: String,
    wanted: Wanted,
    looks: Looks,
    shown: Shown,
    /// The same in groups, each with its title.
    groups: Vec<Group>,
    rows: Rows,
    /// For which the rows are made. They are made again if this is 0.
    columns: usize,
    choice: Choice,
    scroll: ScrollHandle,
    small: SmallPictures,
    menu: Option<Menu>,
    can_undo: bool,
    _listens: Vec<Subscription>,
}

/// What the person wants to have done. The studio does it.
#[derive(Clone, Debug, PartialEq)]
pub enum Wants {
    Do(Act, Vec<Card>),
    Undo,
    TakePicture,
    /// This one, or one that they choose now.
    OpenFile(Option<PathBuf>),
}

impl EventEmitter<Wants> for LibraryWindow {}

/// Only one search runs at a time. With every letter another one is wanted, and then only the last of them counts.
#[derive(Default)]
struct Looks {
    runs: bool,
    /// Once more afterwards.
    again: bool,
    /// Also for those below, and for the numbers at the side.
    all: bool,
}

/// What came of a search. Nothing is in there that was not asked for.
struct Seen {
    now: Time,
    cannot_read: Option<String>,
    found: Option<Found>,
    all: Option<(Vec<Card>, Counts)>,
}

impl LibraryWindow {
    pub fn new(
        pictures: Arc<dyn Pictures>,
        preferences: Entity<Preferences>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> LibraryWindow {
        let theme = preferences.read(cx).theme(window);
        let field = cx.new(|cx| TextInput::new("Search your pictures", &theme, cx).in_window());
        let focus = cx.focus_handle().tab_index(0).tab_stop(true);
        window.focus(&focus, cx);
        let listens = vec![
            cx.subscribe(&field, |this, _, event: &TextEvent, cx| {
                if matches!(event, TextEvent::Changed) {
                    this.field_changed(cx);
                }
            }),
            cx.subscribe_in(&preferences, window, |this, _, _: &Changed, window, cx| {
                this.follow(window, cx);
            }),
            cx.observe_window_appearance(window, |this, window, cx| this.follow(window, cx)),
            // Another picture may have been taken in the meantime, or one was changed in the editor.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.look(true, cx);
                    this.small.may_have_changed();
                }
            }),
            cx.on_release(|this, cx| this.small.drop_all(cx)),
        ];
        LibraryWindow {
            pictures,
            preferences,
            theme,
            focus,
            field,
            read: String::new(),
            wanted: Wanted::default(),
            looks: Looks::default(),
            shown: Shown::default(),
            groups: Vec::new(),
            rows: Rows::default(),
            columns: 0,
            choice: Choice::default(),
            scroll: ScrollHandle::new(),
            small: SmallPictures::default(),
            menu: None,
            can_undo: false,
            _listens: listens,
        }
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.preferences.read(cx).theme(window);
        self.theme = theme;
        self.field
            .update(cx, |field, cx| field.set_theme(&theme, cx));
        cx.notify();
    }
}

/// What the studio can have from it.
impl LibraryWindow {
    pub(super) fn shows(&mut self, show: &Show, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = match show {
            Show::These(search) => Wanted::of(search),
            Show::Only(search) => self.wanted.narrowed(search),
        };
        // What was meant stands in the field, and can be changed there.
        self.read = wanted.field.in_words();
        let text = self.read.clone();
        self.field.update(cx, |field, cx| field.set_text(&text, cx));
        self.menu = None;
        window.focus(&self.focus, cx);
        self.want(wanted, cx);
    }

    /// Those with a number, from 1.
    pub(super) fn numbered(&self) -> &[Card] {
        self.shown.numbered()
    }

    /// In the order of their numbers.
    #[cfg(any(test, feature = "test-support"))]
    pub fn names(&self) -> Vec<String> {
        let names = self.numbered().iter().map(|card| card.name.clone());
        names.collect()
    }

    pub(super) fn chosen(&self) -> Vec<Card> {
        self.choice.cards(&self.shown)
    }

    pub(super) fn chooses(&mut self, ids: Vec<Id>, window: &mut Window, cx: &mut Context<Self>) {
        self.choice.these(ids.into_iter(), &self.shown);
        self.show_chosen(window);
        cx.notify();
    }

    pub(super) fn lets_go(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.choice.let_go();
        cx.notify();
    }

    pub(super) fn turns(&mut self, turn: Turn, window: &mut Window, cx: &mut Context<Self>) {
        self.turn(turn, window);
        cx.notify();
    }

    /// Something in the library has changed.
    pub(super) fn looks_again(&mut self, can_undo: bool, cx: &mut Context<Self>) {
        self.can_undo = can_undo;
        self.small.may_have_changed();
        self.look(true, cx);
        cx.notify();
    }
}

/// What is looked for, and what comes of it.
impl LibraryWindow {
    fn field_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.field.read(cx).text().to_string();
        if text != self.read {
            let mut wanted = self.wanted.clone();
            wanted.typed(&text);
            self.read = text;
            self.want(wanted, cx);
        }
    }

    fn choose_side(&mut self, side: Side, cx: &mut Context<Self>) {
        let mut wanted = self.wanted.clone();
        if wanted.side == side {
            // Once more on the same one brings everything back that belongs to it.
            wanted.typed("");
            self.read.clear();
            self.field.update(cx, TextInput::clear);
        }
        wanted.side = side;
        self.want(wanted, cx);
    }

    fn want(&mut self, wanted: Wanted, cx: &mut Context<Self>) {
        if wanted != self.wanted {
            // Nobody may delete what was chosen before and cannot be seen any more.
            self.choice = Choice::default();
            self.scroll.set_offset(gpui::Point::default());
        }
        let has_other_side = wanted.side != self.wanted.side;
        self.wanted = wanted;
        self.look(has_other_side || self.shown.counts.is_none(), cx);
        cx.notify();
    }

    fn look(&mut self, all: bool, cx: &mut Context<Self>) {
        self.looks.all |= all;
        if self.looks.runs {
            self.looks.again = true;
            return;
        }
        self.looks.runs = true;
        let all = std::mem::take(&mut self.looks.all);
        let (side, found) = (self.wanted.side.search(), self.wanted.found());
        let only = self.wanted.only;
        let seen = in_background(
            &self.pictures,
            move |pictures| {
                let look_for = |search| {
                    let cards = pictures.search(&search)?;
                    Ok::<_, String>(Found { search, cards })
                };
                Ok(Seen {
                    now: pictures.now(),
                    cannot_read: pictures.cannot_read(),
                    found: found.map(look_for).transpose()?,
                    all: match all {
                        true => Some((pictures.search(&side)?, pictures.counts()?)),
                        false => None,
                    },
                })
            },
            cx,
        );
        cx.spawn(async move |this, cx| {
            let seen = seen.await;
            let _ = this.update(cx, |this, cx| {
                this.looks.runs = false;
                match seen {
                    Ok(seen) => this.take_in(seen, only),
                    Err(why) => this.shows_nothing(why),
                }
                if std::mem::take(&mut this.looks.again) {
                    this.look(false, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// What was there before would look as if it were what somebody looks for, and have numbers that they could delete.
    fn shows_nothing(&mut self, why: String) {
        self.shown = Shown {
            counts: self.shown.counts.take(),
            problem: Some(why),
            ..Shown::default()
        };
        self.looks.all = true; // the next time everything is needed
        self.columns = 0;
        self.choice.follow(&self.shown);
    }

    fn take_in(&mut self, seen: Seen, only: bool) {
        let shown = &mut self.shown;
        (shown.now, shown.cannot_read) = (seen.now, seen.cannot_read);
        (shown.found, shown.only, shown.problem) = (seen.found, only, None);
        if let Some((all, counts)) = seen.all {
            (shown.all, shown.counts) = (all, Some(counts));
        }
        self.columns = 0;
        self.choice.follow(&self.shown);
    }
}

impl Render for LibraryWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let middle = div()
            .flex_1()
            .min_h_0()
            .flex()
            .child(self.side(cx))
            .child(self.cards(window, cx));
        let menu = self.menu(cx);
        div()
            .id("library")
            .on_key_down(cx.listener(Self::key))
            .capture_key_down(cx.listener(Self::key_before_the_field))
            .on_drop(cx.listener(|_, files: &ExternalPaths, _, cx| {
                let first = files.paths().first().cloned();
                if first.is_some() {
                    cx.emit(Wants::OpenFile(first));
                }
            }))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .text_color(theme.text)
            .child(self.top(window, cx))
            .child(middle)
            .when_some(menu, |library, menu| library.child(menu))
    }
}

/// What a test sees of it.
#[cfg(test)]
impl LibraryWindow {
    pub(super) fn titles(&self) -> Vec<String> {
        self.groups
            .iter()
            .map(|group| group.title.clone())
            .collect()
    }

    pub(super) fn notes(&self) -> Vec<String> {
        let notes = self.groups.iter().filter_map(|group| group.note.clone());
        notes.collect()
    }

    pub(super) fn read_last(&self) -> String {
        self.read.clone()
    }

    pub(super) fn field_of_it(&self) -> Entity<TextInput> {
        self.field.clone()
    }

    pub(super) fn sentence_of_it(&self) -> Option<String> {
        self.instead_of_cards().map(String::from)
    }

    pub(super) fn problems(&self) -> Vec<String> {
        let problem = |card: &Card| Some(format!("{}: {}", card.name, self.problem_of(card)?));
        self.shown.cards().filter_map(problem).collect()
    }

    pub(super) fn small_of_it(&self) -> Vec<Arc<gpui::RenderImage>> {
        self.small.pictures()
    }
}
