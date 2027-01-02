//! What can be done with the chosen pictures, as a menu at the mouse. Everything in it can be said, too.

use super::LibraryWindow;
use crate::studio::library::acts::Act;
use crate::studio::{Card, SaveAs, SaveFilm};
use crate::text_input::{TextEvent, TextInput};
use gpui::{
    AppContext, BoxShadow, Context, Entity, InteractiveElement, IntoElement, ParentElement, Pixels,
    Point, Role, StatefulInteractiveElement, Styled, Subscription, Window, anchored, deferred, div,
    prelude::FluentBuilder, px, rgba,
};
use openctrl_core::album::Kind;
use openctrl_core::film::Format;

/// More own words than that do not fit, and the rest can be taken off by voice.
const MOST_WORDS: usize = 6;

pub struct Menu {
    at: Point<Pixels>,
    items: Vec<Item>,
    /// The one that Return would take.
    marked: Option<usize>,
    /// For a new own word.
    writes: Option<(Entity<TextInput>, Subscription)>,
}

#[derive(Clone, Debug, PartialEq)]
struct Item {
    name: String,
    /// Nothing for a new word, which has to be typed first.
    act: Option<Act>,
}

fn items(cards: &[Card]) -> Vec<Item> {
    let all = |kind| cards.iter().all(|card| card.kind == kind);
    let (are_pictures, are_videos) = (all(Kind::Picture), all(Kind::Video));
    let item = |name: &str, act: Act| {
        let fits = match act {
            Act::Open | Act::Delete | Act::Add(_) | Act::TakeOff(_) => true,
            Act::ShowFile => cards.iter().all(|card| card.is_saved),
            Act::SaveFilm(_) => are_videos,
            Act::Print | Act::ForgetOriginal => are_pictures,
            Act::Copy | Act::CopyWords | Act::Insert | Act::Send(_) | Act::Save(_) => {
                are_pictures || are_videos
            }
        };
        let fits = fits && (cards.len() == 1 || act.takes_several());
        let item = || Item {
            name: name.into(),
            act: Some(act.clone()),
        };
        fits.then(item)
    };
    let mut own: Vec<&String> = cards.iter().flat_map(|card| &card.own_words).collect();
    own.sort();
    own.dedup();
    let own = own.into_iter().take(MOST_WORDS);
    let take_off = own.filter_map(|word| {
        item(
            &format!("Take off “{word}”"),
            Act::TakeOff(vec![word.clone()]),
        )
    });
    let add = Item {
        name: "Add a word".into(),
        act: None,
    };
    let first = [
        item("Open", Act::Open),
        item("Copy", Act::Copy),
        item("Copy its words", Act::CopyWords),
        item("Insert", Act::Insert),
        item("Print", Act::Print),
        item("Save", Act::Save(SaveAs::default())),
        item("Save as a GIF", Act::SaveFilm(as_gif())),
        item("Show in folder", Act::ShowFile),
        Some(add),
    ];
    let first = first.into_iter().flatten();
    first
        .chain(take_off)
        .chain(item("Delete", Act::Delete))
        .collect()
}

fn as_gif() -> SaveFilm {
    SaveFilm {
        format: Format::Gif,
        ..SaveFilm::default()
    }
}

impl LibraryWindow {
    pub(in crate::studio::library) fn open_menu(
        &mut self,
        at: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let cards = self.chosen();
        if !cards.is_empty() {
            self.menu = Some(Menu {
                at,
                items: items(&cards),
                marked: None,
                writes: None,
            });
        }
        cx.notify();
    }

    /// Returns whether the menu had something for this key. It takes all of them, because nothing below it can be meant.
    pub(super) fn menu_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(menu) = &mut self.menu else {
            return false;
        };
        let last = menu.items.len().saturating_sub(1);
        match (key, menu.marked) {
            ("escape", _) => self.close_menu(window, cx),
            _ if menu.writes.is_some() => return false,
            ("down", marked) => menu.marked = Some(marked.map_or(0, |it| (it + 1).min(last))),
            ("up", marked) => menu.marked = Some(marked.map_or(last, |it| it.saturating_sub(1))),
            ("home", _) => menu.marked = Some(0),
            ("end", _) => menu.marked = Some(last),
            ("enter" | "space", Some(marked)) => self.take_from_menu(marked, window, cx),
            ("tab", _) => self.close_menu(window, cx),
            _ => {}
        }
        true
    }

    fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn take_from_menu(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let item = self.menu.as_ref().and_then(|menu| menu.items.get(index));
        match item.map(|item| item.act.clone()) {
            Some(Some(act)) => {
                self.close_menu(window, cx);
                self.do_with_chosen(act, cx);
            }
            Some(None) => self.write_a_word(window, cx),
            None => {}
        }
    }

    fn write_a_word(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let field = cx.new(|cx| TextInput::new("Your word", &theme, cx));
        let focus = field.read(cx).focus().clone();
        window.focus(&focus, cx);
        let listens = cx.subscribe_in(&field, window, |this, _, event, window, cx| {
            if let TextEvent::Submitted(word) = event {
                let word = word.trim().to_string();
                this.close_menu(window, cx);
                this.do_with_chosen(Act::Add(vec![word]), cx);
            }
        });
        if let Some(menu) = &mut self.menu {
            menu.writes = Some((field, listens));
        }
        cx.notify();
    }

    pub(super) fn menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let theme = self.theme;
        let menu = self.menu.as_ref()?;
        let shadow =
            BoxShadow::new(px(0.0), px(8.0), rgba(0x1f112633).into()).blur_radius(px(24.0));
        let inside = match &menu.writes {
            Some((field, _)) => div()
                .w(px(200.0))
                .px(px(8.0))
                .py(px(5.0))
                .child(field.clone())
                .into_any_element(),
            None => {
                let items = menu.items.iter().enumerate();
                let items: Vec<_> = items
                    .map(|(index, item)| self.item(index, item, menu.marked == Some(index), cx))
                    .collect();
                div().flex().flex_col().children(items).into_any_element()
            }
        };
        let card = div()
            .id("menu")
            .role(Role::Menu)
            .aria_label("What to do with it")
            .occlude()
            .min_w(px(150.0))
            .p(px(5.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(theme.line)
            .bg(theme.surface)
            .shadow(vec![shadow])
            .text_size(px(14.0))
            .line_height(px(20.0))
            .text_color(theme.text)
            .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close_menu(window, cx)))
            .child(inside);
        Some(
            deferred(
                anchored()
                    .position(menu.at)
                    .snap_to_window_with_margin(px(8.0))
                    .child(card),
            )
            .with_priority(1),
        )
    }

    fn item(
        &self,
        index: usize,
        item: &Item,
        is_marked: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = self.theme;
        let selector = item.name.clone();
        let is_danger = item.act == Some(Act::Delete);
        div()
            .id(("item", index))
            .role(Role::MenuItem)
            .aria_label(item.name.clone())
            .debug_selector(move || selector)
            .h(px(30.0))
            .flex_none()
            .flex()
            .items_center()
            .pl(px(10.0))
            .pr(px(14.0))
            .rounded(px(6.0))
            .whitespace_nowrap()
            .cursor_default()
            .when(is_danger, |item| item.text_color(theme.danger))
            .when(is_marked, |item| {
                item.bg(theme.quiet).aria_active_descendant()
            })
            .on_mouse_move(cx.listener(move |this, _, _, cx| {
                let menu = this.menu.as_mut().filter(|menu| menu.marked != Some(index));
                if let Some(menu) = menu {
                    menu.marked = Some(index);
                    cx.notify();
                }
            }))
            .on_click(
                cx.listener(move |this, _, window, cx| this.take_from_menu(index, window, cx)),
            )
            .child(item.name.clone())
    }
}
