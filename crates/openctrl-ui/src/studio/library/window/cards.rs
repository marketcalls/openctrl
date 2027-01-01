//! The pictures themselves. Only the rows that can be seen are drawn, each at the place that `rows.rs` has for it.

use super::small::Has;
use super::{LibraryWindow, Wants};
use crate::parts::SEMIBOLD;
use crate::photo::main_key;
use crate::studio::Card;
use crate::studio::library::acts::Act;
use crate::studio::library::rows::{self, Part, Row, Rows};
use crate::studio::library::said::Turn;
use crate::studio::library::words;
use crate::thumb::Thumb;
use crate::window_bar::BAR;
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Role, SharedString, StatefulInteractiveElement, Styled, Window,
    div, point, prelude::FluentBuilder, px, rgb,
};

/// Left and right of the cards.
const BESIDE: f32 = 30.0;
/// From one row of cards to the next. The next page begins with the last row of this one, so nobody loses the place.
const ROW: f32 = 168.0;
/// A title stands above a row, and should be seen with it.
const ABOVE: f32 = 50.0;

const EMPTY: &str = "Say “take a picture”, and your first one stands here.";
const NONE_OF_THEM: &str = "There are none of these yet.";
const FILE_IS_GONE: &str = "Its file is gone";
const NOT_SHOWN: &str = "It can’t be shown";

impl LibraryWindow {
    pub(super) fn cards(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        self.arrange(window);
        let (top, room) = (self.top_of_room(window), room_for(window).1);
        let soon = self.rows.between(top - room / 2.0, top + room * 1.5);
        let seen = self.rows.between(top, top + room).to_vec();
        let places = |rows: &[Row]| {
            let all = rows.iter().filter_map(|row| match &row.part {
                Part::Cards(places) => Some(places.clone()),
                _ => None,
            });
            all.flatten().collect::<Vec<_>>()
        };
        let mut wanted = places(&seen);
        wanted.extend(places(soon));
        let ids = wanted.iter().filter_map(|place| self.shown.card(*place));
        let mut ids: Vec<_> = ids.map(|card| card.id.clone()).collect();
        let mut known = std::collections::HashSet::new();
        ids.retain(|id| known.insert(id.clone()));
        self.want_small(ids, cx);
        let rows: Vec<_> = seen.iter().map(|row| self.row_of_cards(row, cx)).collect();
        div()
            .id("pictures")
            .role(Role::ListBox)
            .aria_label("Your pictures")
            .aria_size_of_set(self.shown.len())
            .track_focus(&self.focus)
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                // Return and Space are for the chosen one, see `keys.rs`.
                if !event.is_keyboard() {
                    this.lets_go(window, cx);
                }
            }))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(self.rows.height()))
                    .children(rows),
            )
            .children(self.sentence())
    }

    /// Finds the place of every row again, if something has changed.
    pub(super) fn arrange(&mut self, window: &Window) {
        let columns = rows::columns(room_for(window).0);
        if self.columns != columns {
            self.columns = columns;
            self.groups = self.shown.groups();
            let sections: Vec<_> = self.groups.iter().map(|group| group.section).collect();
            self.rows = Rows::new(&sections, columns);
        }
    }

    /// What to read if there are none.
    pub(super) fn instead_of_cards(&self) -> Option<SharedString> {
        let problem = self.shown.problem.clone().map(SharedString::from);
        Some(match () {
            () if problem.is_some() && self.shown.len() == 0 => problem?,
            () if self.shown.is_nothing() => EMPTY.into(),
            () if self.shown.counts.is_some() && self.groups.is_empty() => NONE_OF_THEM.into(),
            () => return None,
        })
    }

    fn sentence(&self) -> Option<Div> {
        let text = self.instead_of_cards()?;
        let middle = div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .px(px(BESIDE))
            .text_size(px(15.0))
            .line_height(px(22.0))
            .text_color(self.theme.muted);
        Some(middle.child(text))
    }

    fn row_of_cards(&self, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let place = div()
            .absolute()
            .top(px(row.top))
            .left(px(BESIDE))
            .right(px(BESIDE))
            .h(px(row.height));
        let group = |number: usize| self.groups.get(number);
        match &row.part {
            Part::Title(number) => {
                let title = group(*number).map(|group| group.title.clone());
                let title = title.unwrap_or_default();
                place
                    .id(("title", *number))
                    .role(Role::Heading)
                    .aria_level(2)
                    .aria_label(title.clone())
                    .pl(px(4.0))
                    .truncate()
                    .text_size(px(17.0))
                    .line_height(px(rows::TITLE))
                    .font_weight(SEMIBOLD)
                    .child(title)
                    .into_any_element()
            }
            Part::Note(number) => place
                .pl(px(4.0))
                .truncate()
                .text_size(px(14.0))
                .line_height(px(rows::NOTE))
                .text_color(theme.muted)
                .children(group(*number).and_then(|group| group.note.clone()))
                .into_any_element(),
            Part::Line => place.bg(theme.line).into_any_element(),
            Part::Cards(places) => place
                .flex()
                .gap(px(rows::BETWEEN))
                .children(places.clone().filter_map(|place| self.card(place, cx)))
                .into_any_element(),
        }
    }

    fn card(&self, place: usize, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let theme = self.theme;
        let card = self.shown.card(place)?;
        let is_chosen = self.choice.has(&card.id);
        let number = self.shown.number(place);
        let detail = self.detail(place, card);
        let length = words::length(card);
        let problem = self.problem_of(card);
        let picture = match self.small.of(&card.id) {
            Has::Picture(picture) => Some(picture),
            Has::NotYet | Has::None => None,
        };
        let thumb = Thumb {
            width: rows::WIDTH,
            height: rows::HEIGHT,
            name: &card.name,
            detail: &detail,
            length: length.as_deref(),
            chosen: is_chosen,
            picture,
        };
        let (of_click, of_menu) = (card.clone(), card.clone());
        let card = div()
            .id(("card", place))
            .role(Role::ListBoxOption)
            .aria_label(self.in_words(place)?)
            .aria_selected(is_chosen)
            .aria_position_in_set(place + 1)
            .debug_selector(move || format!("card {place}"))
            .when(self.choice.at() == Some(place) && is_chosen, |card| {
                card.aria_active_descendant()
            })
            .relative()
            .flex_none()
            .cursor_default()
            .rounded(px(8.0))
            .when(!is_chosen, |card| card.hover(|card| card.opacity(0.85)))
            .on_click(cx.listener(move |this, event: &ClickEvent, _, cx| {
                cx.stop_propagation(); // beside the cards it means something else
                this.click(place, &of_click, event, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.focus(&this.focus, cx);
                    if !this.choice.has(&of_menu.id) {
                        this.choice.only(place, &this.shown);
                    }
                    this.open_menu(event.position, cx);
                }),
            )
            .child(thumb.draw(&theme))
            .children(number.map(badge))
            .children(problem.map(|problem| {
                let middle = div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(rows::HEIGHT))
                    .flex()
                    .items_center()
                    .justify_center();
                middle
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .text_color(theme.muted)
                    .child(problem)
            }));
        Some(card)
    }

    /// For a screen reader: its number, its name, when it was taken, and what is wrong with it.
    pub(in crate::studio::library) fn in_words(&self, place: usize) -> Option<String> {
        let card = self.shown.card(place)?;
        let number = self.shown.number(place);
        let length = words::length(card).map(|length| format!("{length} long"));
        let all = [
            number.map(|number| format!("Number {number}")),
            Some(card.name.clone()),
            Some(self.detail(place, card)),
            length,
            self.problem_of(card).map(String::from),
        ];
        Some(all.into_iter().flatten().collect::<Vec<_>>().join(", "))
    }

    /// Where a day stands above it, only the time.
    fn detail(&self, place: usize, card: &Card) -> String {
        words::detail(card, &self.shown.now, !self.shown.is_found(place))
    }

    /// Why it cannot be seen.
    pub(super) fn problem_of(&self, card: &Card) -> Option<&'static str> {
        match self.small.of(&card.id) {
            Has::Picture(_) | Has::NotYet => None,
            Has::None if card.is_saved && !card.has_marks => Some(FILE_IS_GONE),
            Has::None => Some(NOT_SHOWN),
        }
    }

    /// `card` is the one that stood there when it was drawn.
    fn click(&mut self, place: usize, card: &Card, event: &ClickEvent, cx: &mut Context<Self>) {
        let keys = event.modifiers();
        let is_there = self.shown.card(place).is_some_and(|now| now.id == card.id);
        match () {
            () if !is_there => return,
            () if main_key(&keys) => self.choice.change(place, &self.shown),
            () if keys.shift => self.choice.up_to(place, &self.shown),
            () => self.choice.only(place, &self.shown),
        }
        if event.click_count() == 2 && !keys.modified() {
            cx.emit(Wants::Do(Act::Open, vec![card.clone()]));
        }
        cx.notify();
    }
}

/// Where the person looks.
impl LibraryWindow {
    /// How far down the first thing is that can be seen.
    fn top_of_room(&self, window: &Window) -> f32 {
        let last = (self.rows.height() - room_for(window).1).max(0.0);
        (-f32::from(self.scroll.offset().y)).clamp(0.0, last)
    }

    fn look_at(&mut self, top: f32) {
        self.scroll
            .set_offset(point(px(0.0), px(-top.clamp(0.0, self.rows.height()))));
    }

    pub(super) fn turn(&mut self, turn: Turn, window: &Window) {
        self.arrange(window);
        let (top, room) = (self.top_of_room(window), room_for(window).1);
        let page = (room - ROW).max(ROW);
        self.look_at(match turn {
            Turn::Back => top - page,
            Turn::On => (top + page).min((self.rows.height() - room).max(0.0)),
            Turn::First => 0.0,
            Turn::Last => (self.rows.height() - room).max(0.0),
        });
    }

    /// Brings the chosen one into view, if it is not there.
    pub(super) fn show_chosen(&mut self, window: &Window) {
        self.arrange(window);
        let (top, room) = (self.top_of_room(window), room_for(window).1);
        let Some(row) = self.choice.at().and_then(|place| self.rows.of(place)) else {
            return;
        };
        if row.top < top {
            self.look_at(row.top - ABOVE);
        } else if row.top + ROW > top + room {
            self.look_at(row.top + ROW - room);
        }
    }

    /// Where the menu for this card opens, in the window.
    pub(super) fn corner_of(&self, place: usize, window: &Window) -> (f32, f32) {
        let Some(row) = self.rows.of(place) else {
            return (0.0, 0.0);
        };
        let column = match &row.part {
            Part::Cards(places) => place - places.start,
            _ => 0,
        };
        let step = rows::WIDTH + 2.0 * crate::thumb::AROUND + rows::BETWEEN;
        let left = super::side::WIDTH + BESIDE + column as f32 * step;
        let top = BAR + row.top - self.top_of_room(window);
        (left + ABOVE / 2.0, top + ABOVE)
    }

    /// The first card of which all can be seen.
    pub(super) fn first_in_view(&self, window: &Window) -> usize {
        let top = self.top_of_room(window);
        let rows = self.rows.between(top, top + room_for(window).1);
        let first = rows.iter().find_map(|row| match &row.part {
            Part::Cards(places) if row.top >= top => Some(places.start),
            _ => None,
        });
        first.unwrap_or_default()
    }
}

/// How wide and how high the place for the cards is.
fn room_for(window: &Window) -> (f32, f32) {
    let all = window.viewport_size();
    let width = f32::from(all.width) - super::side::WIDTH - 2.0 * BESIDE;
    (width.max(0.0), (f32::from(all.height) - BAR).max(0.0))
}

/// The number that a person says. It looks the same in light and dark, because it lies on a picture.
fn badge(number: usize) -> Div {
    div()
        .absolute()
        .left(px(12.0))
        .top(px(12.0))
        .h(px(26.0))
        .min_w(px(26.0))
        .px(px(7.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.0))
        .bg(rgb(0x1f1126))
        .text_size(px(14.0))
        .line_height(px(18.0))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(0xffffff))
        .child(number.to_string())
}
